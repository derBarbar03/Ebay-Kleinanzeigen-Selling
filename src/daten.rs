//! Einstellungen und Entwürfe der App, dazu der Bestand von PC-Check: lesen und gezielt zurückschreiben.

use crate::inserat::{Entwurf, Vorgaben};
use pc_check::bestand::{Bestand, Kanal};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Ordner der App: `VERKAUF_DIR`, sonst der Einstellungsordner des Nutzers
pub fn ordner() -> PathBuf {
    let d = std::env::var("VERKAUF_DIR").map(PathBuf::from).unwrap_or_else(|_| dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("Verkauf"));
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Ordner von PC-Check mit `bestand.json`, wie PC-Check selbst ihn wählt
pub fn pc_check_ordner() -> PathBuf {
    pc_check::store::data_dir()
}

/// Erst in eine Hilfsdatei, dann umbenennen
fn schreiben(pfad: &Path, inhalt: &str) -> std::io::Result<()> {
    let tmp = pfad.with_extension("tmp");
    std::fs::write(&tmp, inhalt)?;
    std::fs::rename(tmp, pfad)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    /// eBay-Name des Shops für die Links in der Vorlage
    pub shop: String,
    /// Logo oben in der Vorlage
    pub logo: String,
    /// Gewerblicher Verkauf: Gewährleistung in der Beschreibung
    pub gewerblich: bool,
    pub versand: bool,
    pub vb: bool,
    pub fragen: bool,
    /// Hersteller-Angaben für die Produktsicherheit: Name, Adresse und Kontakt
    pub hersteller: Vec<(String, String)>,
    /// API-Schlüssel von imgbb für die Fotos, nur im Speicher; gespeichert wird er verschlüsselt
    #[serde(skip)]
    pub imgbb: String,
    pub imgbb_gespeichert: String,
}

impl Default for Einstellungen {
    fn default() -> Self {
        Einstellungen {
            shop: "barbaren-pc-shop".into(),
            logo: "https://img.eselt.de/img/20200829_jJB9yxTdX0DQXTsG/logo.png".into(),
            gewerblich: true,
            versand: true,
            vb: false,
            fragen: true,
            hersteller: Vec::new(),
            imgbb: String::new(),
            imgbb_gespeichert: String::new(),
        }
    }
}

impl Einstellungen {
    pub fn laden(dir: &Path) -> Einstellungen {
        let mut e: Einstellungen = std::fs::read_to_string(dir.join("einstellungen.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        e.imgbb = pc_check::schutz::auspacken(&e.imgbb_gespeichert);
        e
    }

    /// Speichert die Einstellungen; den imgbb-Schlüssel unter Windows nur verschlüsselt
    pub fn speichern(&self, dir: &Path) {
        let mut s = self.clone();
        s.imgbb_gespeichert = pc_check::schutz::verpacken(&self.imgbb);
        if let Ok(t) = serde_json::to_string_pretty(&s) {
            let _ = schreiben(&dir.join("einstellungen.json"), &t);
        }
    }

    /// Hersteller-Angaben aus der Suche merken, wenn es zur Marke noch keine gibt. `true`, wenn neu.
    pub fn hersteller_lernen(&mut self, marke: &str, angaben: &str) -> bool {
        if marke.trim().is_empty() || angaben.trim().is_empty() || self.hersteller_angaben(marke).is_some() {
            return false;
        }
        self.hersteller.push((marke.trim().to_string(), angaben.trim().to_string()));
        true
    }

    pub fn vorgaben(&self) -> Vorgaben {
        Vorgaben { gewerblich: self.gewerblich, versand: self.versand, vb: self.vb, fragen: self.fragen }
    }

    /// Adresse und Kontakt zur Marke, ohne Groß- und Kleinschreibung verglichen
    pub fn hersteller_angaben(&self, marke: &str) -> Option<&str> {
        let m = marke.trim().to_lowercase();
        self.hersteller.iter().find(|(n, _)| !m.is_empty() && n.trim().to_lowercase() == m).map(|(_, a)| a.as_str())
    }
}

/// Entwürfe je Teil ("teil-7") oder frei ("frei-1"), mit Datum der letzten Änderung
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entwuerfe {
    pub alle: HashMap<String, Entwurf>,
    pub naechste_frei: u64,
}

impl Entwuerfe {
    pub fn laden(dir: &Path) -> Entwuerfe {
        std::fs::read_to_string(dir.join("entwuerfe.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn speichern(&self, dir: &Path) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = schreiben(&dir.join("entwuerfe.json"), &t);
        }
    }
}

pub fn schluessel(teil_id: u64) -> String {
    format!("teil-{teil_id}")
}

/// Bestand von PC-Check und der Zeitstempel der Datei, um Änderungen zu bemerken
pub fn bestand_laden(dir: &Path) -> (Bestand, Option<std::time::SystemTime>) {
    (Bestand::laden(dir), bestand_stand(dir))
}

pub fn bestand_stand(dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(dir.join("bestand.json")).and_then(|m| m.modified()).ok()
}

/// Teil im Bestand als inseriert markieren: Status, Angebot, Kanal und Datum. Geändert wird nur genau das im JSON,
/// alles andere bleibt, wie es ist, auch Felder, die diese App noch nicht kennt.
pub fn als_inseriert(dir: &Path, teil_id: u64, preis: f64, kanal: Kanal, jetzt: i64) -> Result<String, String> {
    let pfad = dir.join("bestand.json");
    let text = std::fs::read_to_string(&pfad).map_err(|_| "Bestand nicht gefunden".to_string())?;
    let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|_| "Bestand nicht lesbar".to_string())?;
    let kanal = serde_json::to_value(kanal).map_err(|e| e.to_string())?;
    let mut name = None;
    for kauf in v["kaeufe"].as_array_mut().into_iter().flatten() {
        for t in kauf["teile"].as_array_mut().into_iter().flatten() {
            if t["id"].as_u64() == Some(teil_id) {
                t["status"] = "Inseriert".into();
                t["angebot"] = preis.into();
                t["kanal"] = kanal.clone();
                if t["inseriert_am"].is_null() {
                    t["inseriert_am"] = jetzt.into();
                }
                name = t["name"].as_str().map(str::to_string);
            }
        }
    }
    let name = name.ok_or("Teil nicht mehr im Bestand")?;
    let neu = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    schreiben(&pfad, &neu).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_check::bestand::{Kauf, Status, Teil};

    #[test]
    fn inseriert_zurueckschreiben() {
        let dir = std::env::temp_dir().join(format!("verkauf-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let b = Bestand { naechste_id: 3, kaeufe: vec![Kauf { id: 1, titel: "Kauf".into(), teile: vec![Teil { id: 2, name: "RTX 3070".into(), ..Default::default() }], ..Default::default() }] };
        b.speichern(&dir).unwrap();
        // Ein Feld, das diese App nicht kennt, muss erhalten bleiben
        let mut j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("bestand.json")).unwrap()).unwrap();
        j["kaeufe"][0]["teile"][0]["kuenftiges_feld"] = "bleibt".into();
        std::fs::write(dir.join("bestand.json"), j.to_string()).unwrap();

        assert_eq!(als_inseriert(&dir, 2, 299.0, Kanal::Ebay, 1_800_000_000).unwrap(), "RTX 3070");
        let t = &Bestand::laden(&dir).kaeufe[0].teile[0];
        assert_eq!((t.status, t.angebot, t.kanal, t.inseriert_am), (Status::Inseriert, Some(299.0), Kanal::Ebay, Some(1_800_000_000)));
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("bestand.json")).unwrap()).unwrap();
        assert_eq!(j["kaeufe"][0]["teile"][0]["kuenftiges_feld"], "bleibt");
        assert!(als_inseriert(&dir, 99, 1.0, Kanal::Ebay, 0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hersteller_finden() {
        let e = Einstellungen { hersteller: vec![("ASUS".into(), "ASUS Computer GmbH, Adresse".into())], ..Default::default() };
        assert_eq!(e.hersteller_angaben("asus"), Some("ASUS Computer GmbH, Adresse"));
        assert_eq!(e.hersteller_angaben("MSI"), None);
        let mut e = e;
        assert!(e.hersteller_lernen("MSI", "MSI Technology GmbH, Adresse"));
        assert!(!e.hersteller_lernen("asus", "andere Adresse"), "vorhandene bleiben");
        assert_eq!(e.hersteller_angaben("ASUS"), Some("ASUS Computer GmbH, Adresse"));
    }
}
