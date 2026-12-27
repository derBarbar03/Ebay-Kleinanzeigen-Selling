//! Ein Inserat: Angaben zum Teil und daraus Titel, Artikelmerkmale und Beschreibung für eBay und Kleinanzeigen.
//!
//! Die Beschreibung folgt immer demselben Schema: Einleitung "Ich verkaufe hier …", Nutzung, weitere Infos, Zustand,
//! dann je nach Wahl "Preis ist verhandelbar.", "Bei Fragen gerne melden.", bei Grafikkarten das Benchmark-Angebot,
//! bei gewerblichem Verkauf die Gewährleistung und zuletzt die Stichpunkte.

use crate::gpu;
use pc_check::model::{Category, Part, RamKind, StorageKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Zustand {
    Neu,
    #[default]
    WieNeu,
    Gut,
    InOrdnung,
    Defekt,
}

impl Zustand {
    pub const ALLE: [Zustand; 5] = [Zustand::Neu, Zustand::WieNeu, Zustand::Gut, Zustand::InOrdnung, Zustand::Defekt];

    pub fn name(self) -> &'static str {
        match self {
            Zustand::Neu => "Neu",
            Zustand::WieNeu => "Wie neu",
            Zustand::Gut => "Gut",
            Zustand::InOrdnung => "In Ordnung",
            Zustand::Defekt => "Defekt",
        }
    }

    /// Auswahl "Zustand" bei Kleinanzeigen
    pub fn kleinanzeigen(self) -> &'static str {
        match self {
            Zustand::Neu => "Neu",
            Zustand::WieNeu => "Sehr Gut",
            Zustand::Gut => "Gut",
            Zustand::InOrdnung => "In Ordnung",
            Zustand::Defekt => "Defekt",
        }
    }

    /// Artikelzustand bei eBay
    pub fn ebay(self) -> &'static str {
        match self {
            Zustand::Neu => "Neu",
            Zustand::Defekt => "Als Ersatzteil / defekt",
            _ => "Gebraucht",
        }
    }

    /// Aus dem Zustandstext im Bestand, etwa "sehr gut, mit OVP"
    pub fn aus_text(t: &str) -> Zustand {
        let t = t.to_lowercase();
        if t.contains("defekt") {
            Zustand::Defekt
        } else if t.contains("wie neu") || t.contains("sehr gut") || t.contains("einwandfrei") {
            Zustand::WieNeu
        } else if t.contains("in ordnung") || t.contains("gebrauchsspuren") {
            Zustand::InOrdnung
        } else if t.starts_with("neu") || t.contains("ungeöffnet") {
            Zustand::Neu
        } else if t.contains("gut") {
            Zustand::Gut
        } else {
            Zustand::WieNeu
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Merkmal {
    pub name: String,
    pub wert: String,
    /// Bei eBay erforderlich
    pub pflicht: bool,
}

impl Merkmal {
    fn neu(name: &str, wert: impl Into<String>, pflicht: bool) -> Merkmal {
        Merkmal { name: name.into(), wert: wert.into(), pflicht }
    }
}

/// Alle Angaben zu einem Inserat
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entwurf {
    /// ID des Teils im PC-Check-Bestand, 0 bei freien Entwürfen
    pub teil_id: u64,
    pub bezeichnung: String,
    pub kategorie: Option<Category>,
    pub zustand: Zustand,
    pub preis: f64,
    /// Verhandlungsbasis: "Preis ist verhandelbar."
    pub vb: bool,
    pub versand: bool,
    /// "Bei Fragen gerne melden."
    pub fragen: bool,
    /// Gewerblicher Verkauf: ein Jahr Gewährleistung
    pub gewaehrleistung: bool,
    /// Gehäuse: Farbe, etwa "schwarz"
    pub farbe: String,
    /// Wie das Teil benutzt wurde
    pub nutzung: String,
    /// Weitere Sätze vor dem Zustand, etwa was ein Gehäuse bietet
    pub infos: String,
    /// Mängel oder Gebrauchsspuren, kommen nach dem Zustand
    pub hinweise: String,
    /// Stichpunkte, einer je Zeile
    pub punkte: String,
    pub merkmale: Vec<Merkmal>,
    /// Weitere Bild-Adressen für die eBay-Vorlage, eine je Zeile
    pub bilder: String,
    /// Eigene Fotos: Datei im Ordner der App und, nach dem Hochladen, ihre Adresse im Netz
    pub fotos: Vec<Foto>,
    /// EAN für Produktsicherheit und eBay
    pub ean: String,
    /// Wurde schon im Internet nach EAN, Herstellernummer und Merkmalen gesucht?
    pub gesucht: bool,
}

/// Ein eigenes Foto des Teils
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Foto {
    pub datei: String,
    /// Adresse beim Bild-Hoster, leer bis zum Hochladen
    pub url: String,
}

/// Was die Suche im Internet zu einem Teil gefunden hat
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fund {
    pub ean: String,
    pub herstellernummer: String,
    pub marke: String,
    /// Hersteller mit Adresse und Kontakt, für die Produktsicherheit
    pub hersteller: String,
    /// Artikelmerkmale wie bei eBay: Name und Wert
    pub merkmale: Vec<(String, String)>,
    /// Woher, etwa "eBay · 3 Angebote"
    pub quelle: String,
}

/// Standardwerte für neue Entwürfe aus den Einstellungen
#[derive(Clone, Copy, Debug)]
pub struct Vorgaben {
    pub gewerblich: bool,
    pub versand: bool,
    pub vb: bool,
    pub fragen: bool,
}

impl Default for Vorgaben {
    fn default() -> Self {
        Vorgaben { gewerblich: true, versand: true, vb: false, fragen: true }
    }
}

pub const GEWAEHRLEISTUNG: &str = "Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt.";

/// Bekannte Marken, Boardpartner vor den Chipherstellern
const MARKEN: [(&str, &str); 52] = [
    ("asus", "ASUS"),
    ("rog strix", "ASUS"),
    ("tuf gaming", "ASUS"),
    ("msi", "MSI"),
    ("gigabyte", "Gigabyte"),
    ("aorus", "Gigabyte"),
    ("zotac", "Zotac"),
    ("palit", "Palit"),
    ("gainward", "Gainward"),
    ("evga", "EVGA"),
    ("pny", "PNY"),
    ("kfa2", "KFA2"),
    ("galax", "Galax"),
    ("inno3d", "Inno3D"),
    ("sapphire", "Sapphire"),
    ("powercolor", "PowerColor"),
    ("xfx", "XFX"),
    ("asrock", "ASRock"),
    ("biostar", "Biostar"),
    ("founders edition", "NVIDIA"),
    ("samsung", "Samsung"),
    ("western digital", "Western Digital"),
    ("wd", "Western Digital"),
    ("crucial", "Crucial"),
    ("kingston", "Kingston"),
    ("corsair", "Corsair"),
    ("g.skill", "G.Skill"),
    ("gskill", "G.Skill"),
    ("seagate", "Seagate"),
    ("toshiba", "Toshiba"),
    ("sandisk", "SanDisk"),
    ("lexar", "Lexar"),
    ("teamgroup", "TeamGroup"),
    ("patriot", "Patriot"),
    ("adata", "ADATA"),
    ("be quiet", "be quiet!"),
    ("seasonic", "Seasonic"),
    ("cooler master", "Cooler Master"),
    ("thermaltake", "Thermaltake"),
    ("nzxt", "NZXT"),
    ("lian li", "Lian Li"),
    ("fractal", "Fractal Design"),
    ("phanteks", "Phanteks"),
    ("noctua", "Noctua"),
    ("arctic", "Arctic"),
    ("deepcool", "DeepCool"),
    ("intel", "Intel"),
    ("amd", "AMD"),
    ("ryzen", "AMD"),
    ("radeon", "AMD"),
    ("nvidia", "NVIDIA"),
    ("geforce", "NVIDIA"),
];

/// Marke aus der Bezeichnung, an Wortanfängen gesucht
pub fn marke(bez: &str) -> Option<&'static str> {
    let t = bez.to_lowercase();
    MARKEN.iter().find(|(w, _)| wort_in(&t, w)).map(|(_, m)| *m)
}

/// Steht `w` in `t` am Anfang eines Worts und endet es dort?
fn wort_in(t: &str, w: &str) -> bool {
    t.match_indices(w).any(|(i, _)| {
        let davor = t[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let danach = t[i + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        davor && danach
    })
}

/// Teil aus der Bezeichnung erkennen, mit der Teileerkennung von PC-Check
pub fn erkennen(bez: &str, kategorie: Option<Category>) -> Option<Part> {
    let teile = pc_check::extract::extract(bez, "").parts;
    match kategorie {
        Some(k) => teile.into_iter().find(|p| p.category == k),
        None => teile.into_iter().next(),
    }
}

/// Bezeichnung ohne Marke am Anfang, für das Merkmal "Modell"
fn ohne_marke(bez: &str) -> String {
    let t = bez.trim();
    match marke(t) {
        Some(m) if t.to_lowercase().starts_with(&m.to_lowercase()) => t[m.len()..].trim().to_string(),
        _ => t.to_string(),
    }
}

/// Neuer Entwurf mit allem, was sich aus Name, Kategorie und Zustand des Bestandsteils ableiten lässt
pub fn vorschlag(teil_id: u64, name: &str, kategorie: Option<Category>, zustand_text: &str, preis: f64, v: &Vorgaben) -> Entwurf {
    let teil = erkennen(name, kategorie);
    let kategorie = kategorie.or(teil.as_ref().map(|p| p.category));
    let mut punkte = Vec::new();
    let z = zustand_text.to_lowercase();
    if z.contains("ovp") {
        punkte.push("Originalverpackung vorhanden".to_string());
    }
    if z.contains("rechnung") {
        punkte.push("Rechnung vorhanden".to_string());
    }
    Entwurf {
        teil_id,
        bezeichnung: name.trim().to_string(),
        kategorie,
        zustand: Zustand::aus_text(zustand_text),
        preis,
        vb: v.vb,
        versand: v.versand,
        fragen: v.fragen,
        gewaehrleistung: v.gewerblich,
        farbe: farbe(name).unwrap_or_default().to_string(),
        punkte: punkte.join("\n"),
        merkmale: merkmale_vorschlag(name, kategorie),
        ..Default::default()
    }
}

/// Farbe aus der Bezeichnung, etwa bei Gehäusen
fn farbe(bez: &str) -> Option<&'static str> {
    let t = bez.to_lowercase();
    [("schwarz", "schwarz"), ("black", "schwarz"), ("weiß", "weiß"), ("weiss", "weiß"), ("white", "weiß"), ("grau", "grau"), ("silber", "silber")]
        .iter()
        .find(|(w, _)| wort_in(&t, w))
        .map(|(_, f)| *f)
}

/// Artikelmerkmale für eBay je Kategorie, so weit ableitbar vorbelegt
pub fn merkmale_vorschlag(bez: &str, kategorie: Option<Category>) -> Vec<Merkmal> {
    let teil = erkennen(bez, kategorie);
    let a = teil.as_ref().map(|p| p.attrs.clone()).unwrap_or_default();
    let key = teil.as_ref().map(|p| p.key.clone()).unwrap_or_default();
    let label = teil.as_ref().map(|p| p.label.clone()).unwrap_or_default();
    let m = |n: &str, w: String, p: bool| Merkmal::neu(n, w, p);
    let marke_oder = |sonst: &str| marke(bez).map(str::to_string).unwrap_or_else(|| sonst.to_string());
    match kategorie {
        Some(Category::Gpu) => {
            let hersteller = gpu::hersteller(&key).unwrap_or("");
            let daten = gpu::daten(&key);
            let vram = a.vram.or(daten.map(|d| d.vram[0]));
            vec![
                m("Marke", marke_oder(hersteller), true),
                m("Chipsatz/GPU-Hersteller", hersteller.to_string(), true),
                m("Chipsatz/GPU-Modell", label, true),
                m("EAN", String::new(), true),
                m("Speichergröße", vram.map(|g| format!("{g} GB")).unwrap_or_default(), false),
                m("Speichertyp", daten.map(|d| d.speichertyp.to_string()).unwrap_or_default(), false),
                m("Kompatibler Anschluss/Steckplatz", daten.map(|d| d.anschluss.to_string()).unwrap_or_default(), false),
                m("Anschlüsse", String::new(), false),
                m("Enthaltene Kühlkomponente", "Lüfter".into(), false),
                m("Herstellernummer", String::new(), false),
                m("Modell", ohne_marke(bez), false),
            ]
        }
        Some(Category::Cpu) => {
            let ohne = label.split_once(' ').map(|(_, r)| r.to_string()).unwrap_or_default();
            let (linie, modell) = match ohne.rsplit_once(' ') {
                // "Core i5-12400F": Linie "Core i5", Modell "i5-12400F"
                Some((l, mo)) if mo.contains('-') => (format!("{l} {}", mo.split('-').next().unwrap_or("")), mo.to_string()),
                Some((l, mo)) => (l.to_string(), mo.to_string()),
                None => (String::new(), ohne.clone()),
            };
            let sockel = pc_check::extract::cpu::socket_for(&a).map(str::to_uppercase).unwrap_or_default();
            vec![
                m("Marke", marke_oder(""), true),
                m("Produktlinie", linie, false),
                m("Prozessormodell", modell, true),
                m("Sockeltyp", sockel, false),
                m("Anzahl der Kerne", String::new(), false),
                m("Taktfrequenz", String::new(), false),
            ]
        }
        Some(Category::Ram) => {
            let art = match a.ram_kind {
                Some(RamKind::Ddr3) => "DDR3",
                Some(RamKind::Ddr4) => "DDR4",
                Some(RamKind::Ddr5) => "DDR5",
                _ => "",
            };
            vec![
                m("Marke", marke_oder(""), true),
                m("Gesamtkapazität", a.gb.map(|g| format!("{g} GB")).unwrap_or_default(), true),
                m("Speichertyp", art.into(), true),
                m("Bustakt", a.mhz.map(|x| format!("{x} MHz")).unwrap_or_default(), false),
                m("Anzahl der Module", a.modules.map(|(n, _)| n.to_string()).unwrap_or_default(), false),
                m("Formfaktor", if a.sodimm { "SO-DIMM" } else { "DIMM" }.into(), false),
            ]
        }
        Some(Category::Storage) => {
            let (schnittstelle, formfaktor) = match a.storage_kind {
                Some(StorageKind::Nvme) => ("PCIe NVMe", "M.2 2280"),
                Some(StorageKind::Hdd) => ("SATA III", "3,5 Zoll"),
                _ => ("SATA III", "2,5 Zoll"),
            };
            let kapazitaet = a.gb.map(|g| if g >= 1000 && g % 1000 == 0 { format!("{} TB", g / 1000) } else { format!("{g} GB") });
            vec![
                m("Marke", marke_oder(""), true),
                m("Speicherkapazität", kapazitaet.unwrap_or_default(), true),
                m("Schnittstelle", schnittstelle.into(), false),
                m("Formfaktor", formfaktor.into(), false),
                m("Lesegeschwindigkeit", String::new(), false),
                m("Schreibgeschwindigkeit", String::new(), false),
                m("Modell", ohne_marke(bez), false),
            ]
        }
        Some(Category::Mainboard) => {
            let sockel = a.socket.clone().map(|s| s.to_uppercase()).unwrap_or_default();
            let chip = a.chipset.clone().map(|c| c.to_uppercase()).unwrap_or_default();
            let vendor = if sockel.starts_with("AM") { "AMD " } else if sockel.starts_with("LGA") { "Intel " } else { "" };
            vec![
                m("Marke", marke_oder(""), true),
                m("Chipsatz", if chip.is_empty() { String::new() } else { format!("{vendor}{chip}") }, false),
                m("Sockeltyp", sockel, true),
                m("Formfaktor", String::new(), false),
                m("Speichertyp", String::new(), false),
            ]
        }
        Some(Category::Psu) => vec![
            m("Marke", marke_oder(""), true),
            m("Leistung", a.watt.map(|w| format!("{w} W")).unwrap_or_default(), true),
            m("Formfaktor", "ATX".into(), false),
            m("Zertifizierung", a.rating.clone().unwrap_or_default(), false),
            m("Modular", String::new(), false),
        ],
        Some(Category::Case) => vec![
            m("Marke", marke_oder(""), true),
            m("Formfaktor", String::new(), false),
            m("Farbe", farbe(bez).unwrap_or("").into(), false),
            m("Maße", String::new(), false),
        ],
        Some(Category::Cooler) => {
            let aio = label.to_lowercase().contains("wasser") || bez.to_lowercase().contains("aio");
            vec![
                m("Marke", marke_oder(""), true),
                m("Typ", if aio { "Wasserkühlung" } else { "Luftkühler" }.into(), false),
                m("Kompatibler Sockel", String::new(), false),
                m("Modell", ohne_marke(bez), false),
            ]
        }
        None => vec![m("Marke", marke_oder(""), true), m("Modell", ohne_marke(bez), false)],
    }
}

impl Entwurf {
    pub fn merkmal(&self, name: &str) -> &str {
        self.merkmale.iter().find(|m| m.name == name).map(|m| m.wert.trim()).unwrap_or("")
    }

    fn enthaelt(&self, wort: &str) -> bool {
        self.bezeichnung.to_lowercase().contains(&wort.to_lowercase())
    }

    /// Titel für eBay, höchstens 80 Zeichen
    pub fn titel_ebay(&self) -> String {
        kuerzen(&self.titel(true), 80)
    }

    /// Titel für Kleinanzeigen, ohne Speichertyp
    pub fn titel_kleinanzeigen(&self) -> String {
        kuerzen(&self.titel(false), 80)
    }

    fn titel(&self, lang: bool) -> String {
        let mut t = self.bezeichnung.trim().to_string();
        let dazu = |t: &mut String, wort: &str| {
            if !wort.is_empty() && !t.to_lowercase().contains(&wort.to_lowercase()) {
                t.push(' ');
                t.push_str(wort);
            }
        };
        match self.kategorie {
            Some(Category::Gpu) => {
                // Speichergröße ohne Leerzeichen, wie in Suchen üblich: "11GB"
                let gb = self.merkmal("Speichergröße").replace(' ', "");
                let schon = self.bezeichnung.to_lowercase().replace(' ', "").contains(&gb.to_lowercase());
                if !gb.is_empty() && !schon {
                    dazu(&mut t, &gb);
                }
                if lang {
                    dazu(&mut t, self.merkmal("Speichertyp"));
                }
                dazu(&mut t, "Grafikkarte");
            }
            Some(Category::Cpu) => {
                dazu(&mut t, self.merkmal("Sockeltyp"));
                if !self.enthaelt("cpu") {
                    dazu(&mut t, "Prozessor");
                }
            }
            Some(Category::Ram) => dazu(&mut t, "Arbeitsspeicher"),
            Some(Category::Storage) => {
                if !self.enthaelt("ssd") && !self.enthaelt("festplatte") && !self.enthaelt("hdd") {
                    dazu(&mut t, if self.merkmal("Formfaktor") == "3,5 Zoll" { "Festplatte" } else { "SSD" });
                }
            }
            Some(Category::Mainboard) => {
                dazu(&mut t, self.merkmal("Sockeltyp"));
                dazu(&mut t, "Mainboard");
            }
            Some(Category::Psu) => dazu(&mut t, "Netzteil"),
            Some(Category::Case) => {
                if !self.enthaelt("case") {
                    dazu(&mut t, "Gehäuse");
                }
                dazu(&mut t, &self.farbe);
            }
            Some(Category::Cooler) if !self.enthaelt("kühler") && !self.enthaelt("aio") && !self.enthaelt("wasserkühlung") => {
                dazu(&mut t, "CPU-Kühler");
            }
            Some(Category::Cooler) | None => {}
        }
        t
    }

    /// Starke Grafikkarte laut Tabelle?
    fn stark(&self) -> bool {
        erkennen(&self.bezeichnung, Some(Category::Gpu)).is_some_and(|p| gpu::stark(&p.key))
    }

    /// Fürwort für das Teil im Zustandssatz
    fn fuerwort(&self) -> &'static str {
        match self.kategorie {
            Some(Category::Gpu | Category::Storage) => "Sie",
            Some(Category::Mainboard | Category::Psu | Category::Case) => "Es",
            _ => "Er",
        }
    }

    /// Einleitung: "Ich verkaufe hier eine leistungsstarke ASUS ROG Strix GTX 1080 Ti 11GB Grafikkarte."
    fn einleitung(&self) -> String {
        let b = self.bezeichnung.trim();
        let mit = |vor: &str, nach: &str| {
            let nach = if nach.is_empty() || self.enthaelt(nach) { String::new() } else { format!(" {nach}") };
            format!("Ich verkaufe hier {vor}{b}{nach}.")
        };
        match self.kategorie {
            // "leistungsstark" nur bei starken Karten, nicht bei alter oder schwacher Hardware
            Some(Category::Gpu) if self.stark() => mit("eine leistungsstarke ", "Grafikkarte"),
            Some(Category::Gpu) => mit("eine ", "Grafikkarte"),
            Some(Category::Storage) => mit("eine ", ""),
            Some(Category::Cpu) => mit("einen ", if self.enthaelt("cpu") { "" } else { "Prozessor" }),
            Some(Category::Ram) => mit("", "Arbeitsspeicher"),
            Some(Category::Mainboard) => mit("ein ", "Mainboard"),
            Some(Category::Psu) => mit("ein ", "Netzteil"),
            Some(Category::Cooler) => mit("einen ", if self.enthaelt("aio") || self.enthaelt("kühl") { "" } else { "CPU-Kühler" }),
            Some(Category::Case) if !self.farbe.trim().is_empty() => format!("Ich verkaufe hier {b} in {}.", self.farbe.trim()),
            _ => mit("", ""),
        }
    }

    /// Zustandssatz, abhängig davon, ob vorher etwas zur Nutzung oder zum Teil steht
    fn zustandssatz(&self) -> String {
        let p = self.fuerwort();
        let begruendet = !self.nutzung.trim().is_empty();
        match self.zustand {
            Zustand::Neu => format!("{p} ist neu und unbenutzt."),
            Zustand::WieNeu if self.kategorie == Some(Category::Case) => "Es wurde sorgfältig behandelt und ist daher in einwandfreiem Zustand.".into(),
            Zustand::WieNeu if begruendet => format!("{p} ist daher in einwandfreiem Zustand."),
            Zustand::WieNeu => format!("{p} ist noch in einwandfreiem Zustand."),
            Zustand::Gut => format!("{p} ist in gutem Zustand, mit leichten Gebrauchsspuren."),
            Zustand::InOrdnung => format!("{p} ist in ordentlichem Zustand, mit sichtbaren Gebrauchsspuren."),
            Zustand::Defekt => format!("{p} ist defekt und wird als Ersatzteil verkauft."),
        }
    }

    /// SSD: Anschluss und Geschwindigkeit, wenn beides angegeben ist
    fn technik(&self) -> Option<String> {
        if self.kategorie != Some(Category::Storage) {
            return None;
        }
        let zahl = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
        let (l, s) = (zahl(self.merkmal("Lesegeschwindigkeit")), zahl(self.merkmal("Schreibgeschwindigkeit")));
        if l.is_empty() || s.is_empty() {
            return None;
        }
        let anschluss = self.merkmal("Schnittstelle");
        let art = if self.merkmal("Formfaktor") == "3,5 Zoll" { "Festplatte" } else { "SSD" };
        Some(if anschluss.is_empty() {
            format!("Die {art} schafft eine sequenzielle Lese-/Schreibgeschwindigkeit von bis zu {l} / {s} MB/s.")
        } else {
            format!("Die {art} hat einen {anschluss} Anschluss für eine sequenzielle Lese-/Schreibgeschwindigkeit von bis zu {l} / {s} MB/s.")
        })
    }

    /// Absätze und Stichpunkte der Beschreibung, leer ohne Bezeichnung
    pub fn bloecke(&self) -> (Vec<String>, Vec<String>) {
        if self.bezeichnung.trim().is_empty() {
            return (Vec::new(), Vec::new());
        }
        let satz = |s: &str| {
            let s = s.trim();
            if s.is_empty() || s.ends_with(['.', '!', '?']) {
                s.to_string()
            } else {
                format!("{s}.")
            }
        };
        let mut erster: Vec<String> = vec![self.einleitung()];
        for teil in [satz(&self.nutzung), satz(&self.infos)] {
            if !teil.is_empty() {
                erster.push(teil);
            }
        }
        erster.push(self.zustandssatz());
        if let Some(t) = self.technik() {
            erster.push(t);
        }
        let hinweise = satz(&self.hinweise);
        if !hinweise.is_empty() {
            erster.push(hinweise);
        }
        let mut absaetze = vec![erster.join(" ")];
        if self.vb {
            absaetze.push("Preis ist verhandelbar.".into());
        }
        if self.fragen {
            absaetze.push("Bei Fragen gerne melden.".into());
        }
        if self.gewaehrleistung {
            absaetze.push(GEWAEHRLEISTUNG.into());
        }
        let punkte = self.punkte.lines().map(|l| l.trim().trim_start_matches(['*', '-', '•']).trim().to_string()).filter(|l| !l.is_empty()).collect();
        (absaetze, punkte)
    }

    /// Beschreibung als Text für Kleinanzeigen
    pub fn text(&self) -> String {
        let (absaetze, punkte) = self.bloecke();
        let mut t = absaetze.join("\n\n");
        if !punkte.is_empty() {
            t.push_str("\n\n");
            t.push_str(&punkte.iter().map(|p| format!("* {p}")).collect::<Vec<_>>().join("\n"));
        }
        t
    }

    /// Beschreibung als HTML für die eBay-Vorlage
    pub fn html_beschreibung(&self) -> String {
        let (absaetze, punkte) = self.bloecke();
        let mut h = absaetze.iter().map(|a| format!("<p>{}</p>", crate::vorlage::escape(a))).collect::<Vec<_>>().join("<p><br></p>");
        if !punkte.is_empty() {
            h.push_str("<ul>");
            for p in &punkte {
                h.push_str(&format!("<li> {}</li>", crate::vorlage::escape(p)));
            }
            h.push_str("</ul>");
        }
        h
    }

    /// Bild-Adressen für eBay: hochgeladene Fotos, dann weitere Adressen
    pub fn bild_liste(&self) -> Vec<String> {
        let fotos = self.fotos.iter().map(|f| f.url.trim()).filter(|u| u.starts_with("http")).map(str::to_string);
        fotos.chain(self.bilder.lines().map(str::trim).filter(|l| l.starts_with("http")).map(str::to_string)).collect()
    }

    /// Fotos, die noch nicht hochgeladen sind
    pub fn nicht_hochgeladen(&self) -> usize {
        self.fotos.iter().filter(|f| f.url.trim().is_empty()).count()
    }

    fn merkmal_mut(&mut self, name: &str) -> Option<&mut Merkmal> {
        self.merkmale.iter_mut().find(|m| m.name.eq_ignore_ascii_case(name))
    }

    /// Gefundenes übernehmen: Leere Felder füllen, nichts überschreiben, was schon dasteht. Merkmale, die es noch nicht
    /// gibt, kommen hinten dazu. Gibt die Zahl der gefüllten Angaben zurück.
    pub fn uebernehmen(&mut self, f: &Fund) -> usize {
        let mut n = 0;
        if self.ean.trim().is_empty() && !f.ean.is_empty() {
            self.ean = f.ean.clone();
            n += 1;
        }
        let mut setzen = |e: &mut Entwurf, name: &str, wert: &str| {
            if wert.trim().is_empty() {
                return;
            }
            match e.merkmal_mut(name) {
                Some(m) if m.wert.trim().is_empty() => {
                    m.wert = wert.trim().to_string();
                    n += 1;
                }
                Some(_) => {}
                None => {
                    e.merkmale.push(Merkmal::neu(name, wert.trim(), false));
                    n += 1;
                }
            }
        };
        let ean = self.ean.clone();
        setzen(self, "EAN", &ean);
        setzen(self, "Herstellernummer", &f.herstellernummer);
        setzen(self, "Marke", &f.marke);
        for (name, wert) in &f.merkmale {
            // EAN und Herstellernummer stehen schon oben, Zustand gehört nicht zu den Merkmalen
            let k = name.to_lowercase();
            if matches!(k.as_str(), "ean" | "herstellernummer" | "zustand" | "upc" | "isbn") {
                continue;
            }
            setzen(self, name, wert);
        }
        self.gesucht = true;
        n
    }

    /// Herstellernummer aus den Merkmalen
    pub fn herstellernummer(&self) -> &str {
        self.merkmal("Herstellernummer")
    }

    /// Preis glatt in Euro, wie Kleinanzeigen ihn erwartet
    pub fn preis_text(&self) -> String {
        format!("{:.0}", self.preis.max(0.0))
    }
}

/// Auswahl "Art" bei Kleinanzeigen in "Elektronik > PC-Zubehör & Software"
pub fn kleinanzeigen_art(k: Option<Category>) -> &'static str {
    match k {
        Some(Category::Gpu) => "Grafikkarten",
        Some(Category::Cpu) => "Prozessoren / CPUs",
        Some(Category::Mainboard) => "Mainboards",
        Some(Category::Ram) => "Speicher",
        Some(Category::Storage) => "Festplatten & Laufwerke",
        Some(Category::Case) => "Gehäuse",
        _ => "Weiteres PC-Zubehör",
    }
}

/// Kategorie bei eBay: für Grafikkarten bekannt, sonst schlägt eBay sie nach dem Titel vor
pub fn ebay_kategorie(k: Option<Category>) -> &'static str {
    match k {
        Some(Category::Gpu) => "Grafik-/Videokarten in Computer, Tablets & Netzwerk > Computer-Komponenten & -Teile",
        _ => "eBay schlägt sie nach dem Titel vor",
    }
}

/// Text auf höchstens `max` Zeichen kürzen, an einer Wortgrenze
pub fn kuerzen(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut out = String::new();
    for w in t.split_whitespace() {
        let laenge = out.chars().count() + usize::from(!out.is_empty()) + w.chars().count();
        if laenge > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu() -> Entwurf {
        let v = Vorgaben { gewerblich: true, versand: true, vb: false, fragen: false };
        vorschlag(7, "ASUS ROG Strix GTX 1080 Ti 11GB", Some(Category::Gpu), "sehr gut", 280.0, &v)
    }

    #[test]
    fn schlicht_wie_im_beispiel() {
        let v = Vorgaben::default();
        // Arbeitsspeicher genau wie das Beispiel
        let ram = vorschlag(1, "32 GB DDR4", None, "", 60.0, &v);
        assert_eq!(
            ram.text(),
            "Ich verkaufe hier 32 GB DDR4 Arbeitsspeicher. Er ist noch in einwandfreiem Zustand.\n\nBei Fragen gerne melden.\n\n\
             Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt."
        );
        // Alte, schwache Karte: nicht "leistungsstark", kein Gaming-Satz, kein Benchmark
        let gt = vorschlag(2, "GT 710 2GB", None, "", 20.0, &v);
        assert_eq!(
            gt.text(),
            "Ich verkaufe hier eine GT 710 2GB Grafikkarte. Sie ist noch in einwandfreiem Zustand.\n\nBei Fragen gerne melden.\n\n\
             Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt."
        );
    }

    #[test]
    fn grafikkarte_stark() {
        let e = gpu();
        assert_eq!(
            e.text(),
            "Ich verkaufe hier eine leistungsstarke ASUS ROG Strix GTX 1080 Ti 11GB Grafikkarte. Sie ist noch in einwandfreiem Zustand.\n\n\
             Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt."
        );
        assert_eq!(e.titel_ebay(), "ASUS ROG Strix GTX 1080 Ti 11GB GDDR5X Grafikkarte");
        assert_eq!(e.titel_kleinanzeigen(), "ASUS ROG Strix GTX 1080 Ti 11GB Grafikkarte");
        let m = |n: &str| e.merkmal(n).to_string();
        assert_eq!(
            (m("Marke"), m("Chipsatz/GPU-Hersteller"), m("Chipsatz/GPU-Modell"), m("Speichergröße"), m("Speichertyp"), m("Kompatibler Anschluss/Steckplatz"), m("Modell")),
            (
                "ASUS".into(),
                "NVIDIA".into(),
                "NVIDIA GeForce GTX 1080 Ti".into(),
                "11 GB".into(),
                "GDDR5X".into(),
                "PCI Express 3.0 x16".into(),
                "ROG Strix GTX 1080 Ti 11GB".into()
            )
        );
        assert_eq!((e.zustand.kleinanzeigen(), e.zustand.ebay()), ("Sehr Gut", "Gebraucht"));
        assert_eq!(kleinanzeigen_art(e.kategorie), "Grafikkarten");
    }

    #[test]
    fn ssd_wie_im_beispiel() {
        let v = Vorgaben { gewerblich: true, versand: true, vb: false, fragen: false };
        let mut e = vorschlag(8, "1TB Samsung 990 Pro NVMe", None, "", 90.0, &v);
        assert_eq!(e.kategorie, Some(Category::Storage));
        assert_eq!((e.merkmal("Marke"), e.merkmal("Speicherkapazität")), ("Samsung", "1 TB"));
        for (n, w) in [("Schnittstelle", "PCIe 4.0"), ("Lesegeschwindigkeit", "7450"), ("Schreibgeschwindigkeit", "6900")] {
            e.merkmale.iter_mut().find(|m| m.name == n).unwrap().wert = w.into();
        }
        assert_eq!(
            e.text(),
            "Ich verkaufe hier eine 1TB Samsung 990 Pro NVMe. Sie ist noch in einwandfreiem Zustand. Die SSD hat einen PCIe 4.0 Anschluss für eine sequenzielle Lese-/Schreibgeschwindigkeit von bis zu 7450 / 6900 MB/s.\n\n\
             Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt."
        );
        assert_eq!(e.titel_ebay(), "1TB Samsung 990 Pro NVMe SSD");
    }

    #[test]
    fn gehaeuse_wie_im_beispiel() {
        let v = Vorgaben { gewerblich: true, versand: true, vb: true, fragen: true };
        let mut e = vorschlag(9, "Lian Li PC-011 Dynamic", Some(Category::Case), "", 120.0, &v);
        e.farbe = "schwarz".into();
        e.infos = "Das Case bietet viel Platz für eine Grafikkarte und CPU Luftkühler, oder alternativ einer 360mm AIO. Das Case ist von 2 Seiten verglast und bietet gut Platz für Kabel auf der Rückseite.".into();
        e.punkte = "272mm x 446mm x 445mm\n1x USB-C 3.1\n* 2x USB-A 3.0".into();
        assert_eq!(
            e.text(),
            "Ich verkaufe hier Lian Li PC-011 Dynamic in schwarz. Das Case bietet viel Platz für eine Grafikkarte und CPU Luftkühler, oder alternativ einer 360mm AIO. Das Case ist von 2 Seiten verglast und bietet gut Platz für Kabel auf der Rückseite. Es wurde sorgfältig behandelt und ist daher in einwandfreiem Zustand.\n\n\
             Preis ist verhandelbar.\n\nBei Fragen gerne melden.\n\n\
             Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt.\n\n\
             * 272mm x 446mm x 445mm\n* 1x USB-C 3.1\n* 2x USB-A 3.0"
        );
        let h = e.html_beschreibung();
        assert!(h.starts_with("<p>Ich verkaufe hier Lian Li PC-011 Dynamic in schwarz."), "{h}");
        assert!(h.contains("<p><br></p><p>Preis ist verhandelbar.</p>"));
        assert!(h.ends_with("<ul><li> 272mm x 446mm x 445mm</li><li> 1x USB-C 3.1</li><li> 2x USB-A 3.0</li></ul>"));
        assert_eq!(e.titel_ebay(), "Lian Li PC-011 Dynamic Gehäuse schwarz");
    }

    #[test]
    fn andere_teile() {
        let v = Vorgaben::default();
        let cpu = vorschlag(1, "AMD Ryzen 7 5800X3D", None, "", 220.0, &v);
        assert_eq!((cpu.merkmal("Produktlinie"), cpu.merkmal("Prozessormodell"), cpu.merkmal("Sockeltyp")), ("Ryzen 7", "5800X3D", "AM4"));
        assert_eq!(cpu.titel_ebay(), "AMD Ryzen 7 5800X3D AM4 Prozessor");
        assert!(cpu.text().starts_with("Ich verkaufe hier einen AMD Ryzen 7 5800X3D Prozessor. Er ist noch in einwandfreiem Zustand."));
        let intel = vorschlag(2, "Intel Core i5-12400F", None, "", 90.0, &v);
        assert_eq!((intel.merkmal("Produktlinie"), intel.merkmal("Prozessormodell")), ("Core i5", "i5-12400F"));
        let ram = vorschlag(3, "Corsair Vengeance 32GB DDR4 3600 2x16GB", None, "gut", 60.0, &v);
        assert_eq!((ram.merkmal("Marke"), ram.merkmal("Speichertyp"), ram.merkmal("Bustakt"), ram.merkmal("Anzahl der Module")), ("Corsair", "DDR4", "3600 MHz", "2"));
        assert!(ram.text().contains("Er ist in gutem Zustand, mit leichten Gebrauchsspuren."));
        let nt = vorschlag(4, "be quiet Pure Power 11 600W", None, "", 40.0, &v);
        assert_eq!((nt.merkmal("Marke"), nt.merkmal("Leistung")), ("be quiet!", "600 W"));
        assert_eq!(nt.titel_kleinanzeigen(), "be quiet Pure Power 11 600W Netzteil");
        assert_eq!(kleinanzeigen_art(nt.kategorie), "Weiteres PC-Zubehör");
        let ovp = vorschlag(5, "RTX 3070", None, "sehr gut, mit OVP und Rechnung", 300.0, &v);
        assert_eq!(ovp.punkte, "Originalverpackung vorhanden\nRechnung vorhanden");
        assert_eq!(ovp.merkmal("Marke"), "NVIDIA");
    }

    #[test]
    fn ohne_bezeichnung_keine_beschreibung() {
        let e = Entwurf { gewaehrleistung: true, fragen: true, ..Default::default() };
        assert_eq!(e.text(), "");
        assert_eq!(e.html_beschreibung(), "");
        assert_eq!(e.titel_ebay(), "");
    }

    #[test]
    fn hilfen() {
        assert_eq!(marke("WD Black SN850X 2TB"), Some("Western Digital"));
        assert_eq!(marke("Palit RTX 4070"), Some("Palit"));
        assert_eq!(marke("Swordfish"), None, "kein Treffer mitten im Wort");
        assert_eq!(kuerzen("eins zwei drei", 9), "eins zwei");
        assert_eq!(Zustand::aus_text("Sehr gut, mit OVP"), Zustand::WieNeu);
        assert_eq!(Zustand::aus_text("neu"), Zustand::Neu);
        assert_eq!(Zustand::aus_text("leichte Gebrauchsspuren"), Zustand::InOrdnung);
        assert_eq!(Zustand::aus_text(""), Zustand::WieNeu);
    }
}
