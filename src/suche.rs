//! Im Internet nachschlagen: EAN, Herstellernummer, Hersteller mit Adresse und Kontakt und weitere Artikelmerkmale über
//! die offizielle eBay-API, mit dem eBay-Schlüssel aus PC-Check. Dazu eigene Fotos zu imgbb hochladen, damit die Galerie
//! der eBay-Vorlage sie zeigt.
//!
//! Gesucht wird nach der Bezeichnung. Aus den passenden Angeboten, neue zuerst, liest die App die Artikeldetails:
//! Händler mit neuer Ware geben EAN, Herstellernummer und seit der EU-Produktsicherheitsverordnung den Hersteller an.

use crate::inserat::Fund;
use pc_check::kleinanzeigen::urlencode;
use pc_check::net::{FetchError, Fetcher};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TOKEN_URL: &str = "https://api.ebay.com/identity/v1/oauth2/token";
const SCOPE: &str = "https://api.ebay.com/oauth/api_scope";

/// Zugang zur eBay-API mit App ID und Cert ID
pub struct Ebay {
    app_id: String,
    cert_id: String,
    token: Mutex<Option<(String, Instant)>>,
}

impl Ebay {
    /// Schlüssel aus den Einstellungen von PC-Check, `None`, wenn dort keiner eingetragen ist
    pub fn aus_pc_check(dir: &Path) -> Option<Ebay> {
        let s = pc_check::store::Settings::load(dir).market;
        let (a, c) = (s.ebay_app_id.trim().to_string(), s.ebay_cert_id.trim().to_string());
        (!a.is_empty() && !c.is_empty()).then(|| Ebay { app_id: a, cert_id: c, token: Mutex::new(None) })
    }

    fn token(&self, f: &Fetcher) -> Result<String, String> {
        if let Some((t, bis)) = self.token.lock().unwrap().as_ref() {
            if Instant::now() < *bis {
                return Ok(t.clone());
            }
        }
        let basic = format!("Basic {}", pc_check::ebay_api::base64(format!("{}:{}", self.app_id, self.cert_id).as_bytes()));
        let body = f
            .post_form(TOKEN_URL, &[("Authorization", &basic)], &[("grant_type", "client_credentials"), ("scope", SCOPE)])
            .map_err(|e| if e.to_string().contains("invalid_client") { "eBay-Schlüssel falsch".to_string() } else { format!("eBay: {e}") })?;
        let (t, sek) = pc_check::ebay_api::parse_token(&body).ok_or("eBay: Antwort unverständlich")?;
        *self.token.lock().unwrap() = Some((t.clone(), Instant::now() + Duration::from_secs(sek.saturating_sub(60))));
        Ok(t)
    }

    /// GET mit Zugangsschlüssel, für den deutschen Marktplatz; bei abgelaufenem Zugang einmal neu anmelden
    fn get(&self, f: &Fetcher, url: &str) -> Result<String, String> {
        for versuch in 0..2 {
            let auth = format!("Bearer {}", self.token(f)?);
            match f.get_with(url, &[("Authorization", &auth), ("X-EBAY-C-MARKETPLACE-ID", "EBAY_DE"), ("Accept", "application/json"), ("Accept-Language", "de-DE")]) {
                Ok(b) => return Ok(b),
                Err(FetchError::Blocked(_)) if versuch == 0 => *self.token.lock().unwrap() = None,
                Err(FetchError::NotFound) => return Err("nicht gefunden".into()),
                Err(e) => return Err(format!("eBay: {e}")),
            }
        }
        Err("eBay verweigert den Zugriff".into())
    }

    /// EAN, Herstellernummer, Hersteller und Merkmale zur Bezeichnung. Liest höchstens 4 passende Angebote.
    pub fn suchen(&self, f: &Fetcher, bezeichnung: &str) -> Result<Fund, String> {
        let liste = self.get(f, &such_url(bezeichnung))?;
        let mut treffer: Vec<(String, String, bool)> = treffer(&liste).into_iter().filter(|(_, t, _)| passt(bezeichnung, t)).collect();
        // Neue Ware zuerst: Händler geben dort am ehesten EAN, Herstellernummer und Hersteller an
        treffer.sort_by_key(|(_, _, neu)| !*neu);
        if treffer.is_empty() {
            return Err("Kein passendes Angebot bei eBay".into());
        }
        let mut fund = Fund::default();
        let mut gelesen = 0;
        for (id, _, _) in treffer.iter().take(4) {
            if let Ok(json) = self.get(f, &artikel_url(id)) {
                zusammenfuehren(&mut fund, artikel_lesen(&json));
                gelesen += 1;
            }
            if !fund.ean.is_empty() && !fund.herstellernummer.is_empty() && !fund.hersteller.is_empty() && fund.merkmale.len() >= 6 {
                break;
            }
        }
        fund.quelle = format!("eBay · {gelesen} {}", if gelesen == 1 { "Angebot" } else { "Angebote" });
        Ok(fund)
    }
}

pub fn such_url(q: &str) -> String {
    format!("https://api.ebay.com/buy/browse/v1/item_summary/search?q={}&limit=20", urlencode(q.trim()))
}

pub fn artikel_url(id: &str) -> String {
    format!("https://api.ebay.com/buy/browse/v1/item/{}?fieldgroups=PRODUCT", urlencode(id))
}

/// Angebote der Suche: ID, Titel und ob es neue Ware ist
pub fn treffer(json: &str) -> Vec<(String, String, bool)> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    v["itemSummaries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let neu = it["conditionId"].as_str() == Some("1000") || it["condition"].as_str().is_some_and(|c| c.eq_ignore_ascii_case("neu") || c.eq_ignore_ascii_case("new"));
            Some((it["itemId"].as_str()?.to_string(), it["title"].as_str()?.to_string(), neu))
        })
        .collect()
}

/// Passt der Titel zur Bezeichnung? Alle Wörter mit Ziffern müssen drin sein, und Zusätze wie Ti, Super oder XT
/// müssen auf beiden Seiten gleich sein: eine GTX 1080 ist keine GTX 1080 Ti.
pub fn passt(bezeichnung: &str, titel: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
    let t = norm(titel);
    let woerter = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(str::to_string).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    let b = woerter(bezeichnung);
    let tw = woerter(titel);
    let zahlen: Vec<&String> = b.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit())).collect();
    if zahlen.is_empty() || !zahlen.iter().all(|w| t.contains(w.as_str())) {
        return false;
    }
    ["ti", "super", "xt", "xtx"].iter().all(|z| b.iter().any(|w| w == z) == tw.iter().any(|w| w == z))
}

/// Wert ohne Platzhalter wie "Nicht zutreffend"
fn wert(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(str::trim).find(|x| !x.is_empty()).unwrap_or("").to_string(),
        _ => String::new(),
    };
    let l = s.to_lowercase();
    if ["nicht zutreffend", "does not apply", "n/a", "nicht angegeben", "keine angabe", "-"].contains(&l.as_str()) {
        String::new()
    } else {
        s
    }
}

/// Artikeldetails eines Angebots auswerten
pub fn artikel_lesen(json: &str) -> Fund {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Fund::default() };
    let mut merkmale: Vec<(String, String)> = Vec::new();
    for a in v["localizedAspects"].as_array().into_iter().flatten() {
        let (n, w) = (a["name"].as_str().unwrap_or("").trim(), wert(&a["value"]));
        if !n.is_empty() && !w.is_empty() && !merkmale.iter().any(|(x, _)| x.eq_ignore_ascii_case(n)) {
            merkmale.push((n.to_string(), w));
        }
    }
    let aus_merkmalen = |namen: &[&str]| merkmale.iter().find(|(n, _)| namen.iter().any(|x| n.eq_ignore_ascii_case(x))).map(|(_, w)| w.clone()).unwrap_or_default();
    let erst = |werte: Vec<String>| werte.into_iter().find(|w| !w.is_empty()).unwrap_or_default();
    let ean = erst(vec![wert(&v["gtin"]), wert(&v["product"]["gtins"]), aus_merkmalen(&["EAN", "GTIN"])]);
    let mpn = erst(vec![wert(&v["mpn"]), wert(&v["product"]["mpns"]), aus_merkmalen(&["Herstellernummer", "MPN"])]);
    let marke = erst(vec![wert(&v["brand"]), wert(&v["product"]["brand"]), aus_merkmalen(&["Marke"])]);
    let mut hersteller = hersteller_text(&v["manufacturer"]);
    if hersteller.is_empty() {
        hersteller = hersteller_text(&v["productSafety"]["manufacturer"]);
    }
    if hersteller.is_empty() {
        hersteller = v["responsiblePersons"].as_array().and_then(|a| a.first()).map(hersteller_text).unwrap_or_default();
    }
    // Nur Ziffern als EAN
    let ean = if ean.chars().all(|c| c.is_ascii_digit()) && (8..=14).contains(&ean.len()) { ean } else { String::new() };
    Fund { ean, herstellernummer: mpn, marke, hersteller, merkmale, quelle: String::new() }
}

/// Hersteller oder verantwortliche Person als eine Zeile: Firma, Straße, PLZ Ort, Land, E-Mail, Telefon
pub fn hersteller_text(v: &Value) -> String {
    let Some(o) = v.as_object() else { return String::new() };
    let feld = |namen: &[&str]| namen.iter().find_map(|n| o.get(*n).map(wert).filter(|w| !w.is_empty())).unwrap_or_default();
    let firma = feld(&["companyName", "name", "company"]);
    let strasse = [feld(&["addressLine1", "street1", "street"]), feld(&["addressLine2", "street2"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let ort = [feld(&["postalCode", "zip"]), feld(&["city", "cityName"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let land = feld(&["countryName", "country"]);
    let kontakt = [feld(&["email"]), feld(&["phone", "telephone"]), feld(&["contactUrl", "url"])];
    let teile: Vec<String> = [firma, strasse, ort, land].into_iter().chain(kontakt).filter(|s| !s.is_empty()).collect();
    // Ohne Firma ist es keine brauchbare Angabe
    if teile.len() < 2 {
        return String::new();
    }
    teile.join(", ")
}

/// Leere Angaben von `a` mit denen aus `b` füllen, Merkmale ergänzen
pub fn zusammenfuehren(a: &mut Fund, b: Fund) {
    for (ziel, neu) in [(&mut a.ean, b.ean), (&mut a.herstellernummer, b.herstellernummer), (&mut a.marke, b.marke), (&mut a.hersteller, b.hersteller)] {
        if ziel.is_empty() {
            *ziel = neu;
        }
    }
    for (n, w) in b.merkmale {
        if !a.merkmale.iter().any(|(x, _)| x.eq_ignore_ascii_case(&n)) {
            a.merkmale.push((n, w));
        }
    }
}

/// Foto verkleinern, wenn es breiter oder höher als 1600 px ist: lädt schneller hoch und lädt bei eBay schneller
pub fn verkleinern(bytes: &[u8]) -> Vec<u8> {
    let Ok(bild) = image::load_from_memory(bytes) else { return bytes.to_vec() };
    if bild.width() <= 1600 && bild.height() <= 1600 {
        return bytes.to_vec();
    }
    let klein = bild.resize(1600, 1600, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
    match enc.encode_image(&klein) {
        Ok(()) => out,
        Err(_) => bytes.to_vec(),
    }
}

/// Foto zu imgbb hochladen und die Adresse zurückgeben
pub fn hochladen(f: &Fetcher, schluessel: &str, datei: &Path) -> Result<String, String> {
    let bytes = std::fs::read(datei).map_err(|e| format!("Foto nicht lesbar: {e}"))?;
    let b64 = pc_check::ebay_api::base64(&verkleinern(&bytes));
    let name = datei.file_stem().and_then(|s| s.to_str()).unwrap_or("foto").to_string();
    let url = format!("https://api.imgbb.com/1/upload?key={}", urlencode(schluessel.trim()));
    let body = f.post_form(&url, &[], &[("image", &b64), ("name", &name)]).map_err(|e| format!("imgbb: {e}"))?;
    imgbb_url(&body)
}

/// Direkte Bildadresse aus der Antwort von imgbb
pub fn imgbb_url(json: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(json).map_err(|_| "imgbb: Antwort unverständlich".to_string())?;
    for u in [&v["data"]["url"], &v["data"]["image"]["url"], &v["data"]["display_url"]] {
        if let Some(s) = u.as_str().filter(|s| s.starts_with("http")) {
            return Ok(s.to_string());
        }
    }
    Err(v["error"]["message"].as_str().map(|m| format!("imgbb: {m}")).unwrap_or_else(|| "imgbb: keine Adresse".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angebote_und_passend() {
        let json = r#"{"total":3,"itemSummaries":[
            {"itemId":"v1|111|0","title":"ASUS ROG Strix GeForce GTX 1080 Ti OC 11GB GDDR5X","condition":"Gebraucht","conditionId":"3000"},
            {"itemId":"v1|222|0","title":"ASUS ROG STRIX GTX1080TI O11G Gaming NEU","conditionId":"1000"},
            {"itemId":"v1|333|0","title":"ASUS GTX 1080 8GB"}]}"#;
        let t = treffer(json);
        assert_eq!(t.len(), 3);
        assert!(t[1].2 && !t[0].2);
        let b = "ASUS ROG Strix GTX 1080 Ti 11GB";
        assert!(passt(b, &t[0].1));
        assert!(!passt(b, &t[2].1), "1080 ohne Ti passt nicht");
        assert!(!passt("RTX 3060", "RTX 3060 Ti 8GB"));
        assert!(passt("Samsung 990 Pro 1TB", "Samsung 990 PRO NVMe M.2 SSD 1 TB"));
        assert!(!passt("Lian Li Gehäuse", "irgendwas"), "ohne Zahlen keine Sicherheit");
    }

    #[test]
    fn artikel_auswerten() {
        let json = r#"{"itemId":"v1|222|0","brand":"ASUS","mpn":"90YV0AM0-M0NM00","gtin":"4712900775943",
            "localizedAspects":[{"type":"STRING","name":"Marke","value":"ASUS"},{"type":"STRING","name":"Speichergröße","value":"11 GB"},
              {"type":"STRING","name":"Anschlüsse","value":"DisplayPort, DVI, HDMI"},{"type":"STRING","name":"EAN","value":"Nicht zutreffend"}],
            "manufacturer":{"companyName":"ASUS Computer GmbH","addressLine1":"Harkortstraße 21-23","city":"Ratingen","postalCode":"40880","country":"DE","email":"info@example.com"}}"#;
        let f = artikel_lesen(json);
        assert_eq!((f.ean.as_str(), f.herstellernummer.as_str(), f.marke.as_str()), ("4712900775943", "90YV0AM0-M0NM00", "ASUS"));
        assert_eq!(f.hersteller, "ASUS Computer GmbH, Harkortstraße 21-23, 40880 Ratingen, DE, info@example.com");
        assert!(f.merkmale.contains(&("Anschlüsse".into(), "DisplayPort, DVI, HDMI".into())));
        assert!(!f.merkmale.iter().any(|(n, _)| n == "EAN"), "Platzhalter fallen weg");
        // Werte aus product und den Merkmalen, verantwortliche Person als Ersatz
        let json2 = r#"{"product":{"gtins":["0840006609551"],"mpns":["CMK32GX4M2B3200C16"]},
            "responsiblePersons":[{"companyName":"Corsair Memory B.V.","addressLine1":"Wattbaan 47","city":"Nieuwegein","postalCode":"3439 ML","country":"NL"}]}"#;
        let f2 = artikel_lesen(json2);
        assert_eq!((f2.ean.as_str(), f2.herstellernummer.as_str()), ("0840006609551", "CMK32GX4M2B3200C16"));
        assert_eq!(f2.hersteller, "Corsair Memory B.V., Wattbaan 47, 3439 ML Nieuwegein, NL");
        let mut a = Fund { ean: "1".into(), ..Default::default() };
        zusammenfuehren(&mut a, f);
        assert_eq!((a.ean.as_str(), a.herstellernummer.as_str()), ("1", "90YV0AM0-M0NM00"));
    }

    #[test]
    fn imgbb_antwort() {
        let ok = r#"{"data":{"id":"2ndCYJK","url":"https://i.ibb.co/w04Prt6/c1f64245afb2.jpg","display_url":"https://i.ibb.co/98W13PY/c1f64245afb2.jpg"},"success":true,"status":200}"#;
        assert_eq!(imgbb_url(ok).unwrap(), "https://i.ibb.co/w04Prt6/c1f64245afb2.jpg");
        let fehler = r#"{"status_code":400,"error":{"message":"Invalid API v1 key.","code":100},"status_txt":"Bad Request"}"#;
        assert_eq!(imgbb_url(fehler).unwrap_err(), "imgbb: Invalid API v1 key.");
    }

    #[test]
    fn grosse_fotos_verkleinern() {
        let gross = image::RgbImage::from_pixel(3200, 2400, image::Rgb([40, 60, 90]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(gross).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let klein = image::load_from_memory(&verkleinern(&png)).unwrap();
        assert_eq!((klein.width(), klein.height()), (1600, 1200));
        let mini = image::RgbImage::from_pixel(10, 10, image::Rgb([0, 0, 0]));
        let mut p2 = Vec::new();
        image::DynamicImage::ImageRgb8(mini).write_to(&mut std::io::Cursor::new(&mut p2), image::ImageFormat::Png).unwrap();
        assert_eq!(verkleinern(&p2), p2, "kleine Fotos bleiben, wie sie sind");
    }
}
