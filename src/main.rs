#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Verkauf: Inserate für eBay und Kleinanzeigen aus dem Bestand von PC-Check, so schnell wie möglich.
//! Teil wählen, Angaben prüfen, Felder kopieren, als inseriert markieren.

// Unveränderte Kopie aus dem Plugin rust-app-umgebung, Datei references/umgebung.rs
mod umgebung;

mod daten;
mod gpu;
mod inserat;
mod suche;
mod vorlage;

use daten::{Einstellungen, Entwuerfe};
use eframe::egui::{self, Color32, RichText};
use inserat::{Entwurf, Zustand};
use pc_check::bestand::{Bestand, Kanal, Status};
use pc_check::model::Category;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use umgebung::theme;

const APP_NAME: &str = "Verkauf";

#[derive(PartialEq, Clone, Copy)]
enum Seite {
    Inserieren,
    Einstellungen,
}

#[derive(PartialEq, Clone, Copy)]
enum Reiter {
    Angaben,
    Ebay,
    Kleinanzeigen,
}

/// Eintrag der Liste links: ein Teil aus dem Bestand oder ein freier Entwurf
struct Eintrag {
    schluessel: String,
    name: String,
    status: Option<Status>,
    teil_id: u64,
    marktwert: Option<f64>,
    preis: Option<f64>,
    kategorie: Option<Category>,
    zustand: String,
}

/// Ergebnisse aus Hintergrund-Threads
enum Nachricht {
    /// Suche im Internet zu einem Entwurf
    Fund(String, Result<inserat::Fund, String>),
    /// Foto hochgeladen: Entwurf, Datei, Adresse oder Fehler
    Foto(String, String, Result<String, String>),
    FotosFertig(String),
}

/// Was ein Knopf unter Angaben auslöst, nach dem Zeichnen ausgeführt
enum Aktion {
    Suchen,
    FotosWaehlen,
    Hochladen,
    FotoWeg(usize),
    FotoOrdner,
}

struct App {
    seite: Seite,
    reiter: Reiter,
    akzent: Color32,
    dir: PathBuf,
    pc_dir: PathBuf,
    bestand: Bestand,
    bestand_stand: Option<SystemTime>,
    bestand_geprueft: Instant,
    einst: Einstellungen,
    entwuerfe: Entwuerfe,
    geaendert: Option<Instant>,
    auswahl: Option<String>,
    suche: String,
    status: String,
    titel: String,
    /// Breite der Wertspalte in den Kopierzeilen, je Frame aus der Seitenbreite
    wertbreite: f32,
    ctx: egui::Context,
    tx: Sender<Nachricht>,
    rx: Receiver<Nachricht>,
    /// eBay-API mit dem Schlüssel aus PC-Check
    ebay: Option<Arc<suche::Ebay>>,
    /// Entwürfe, für die gerade gesucht oder hochgeladen wird
    sucht: HashSet<String>,
    laedt: HashSet<String>,
}

fn euro(v: f64) -> String {
    let s = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{out} €", if v < 0.0 { "-" } else { "" })
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        // Vorschaubilder der Fotos aus Dateien
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let dir = daten::ordner();
        let pc_dir = daten::pc_check_ordner();
        let (bestand, bestand_stand) = daten::bestand_laden(&pc_dir);
        let (tx, rx) = channel();
        App {
            ctx: cc.egui_ctx.clone(),
            tx,
            rx,
            ebay: suche::Ebay::aus_pc_check(&pc_dir).map(Arc::new),
            sucht: HashSet::new(),
            laedt: HashSet::new(),
            seite: Seite::Inserieren,
            reiter: Reiter::Angaben,
            akzent: theme::accent(None),
            einst: Einstellungen::laden(&dir),
            entwuerfe: Entwuerfe::laden(&dir),
            dir,
            pc_dir,
            bestand,
            bestand_stand,
            bestand_geprueft: Instant::now(),
            geaendert: None,
            auswahl: None,
            suche: String::new(),
            status: "Bereit".into(),
            titel: String::new(),
            wertbreite: 420.0,
        }
    }

    /// Teile im Lager und inserierte aus dem Bestand, dazu freie Entwürfe
    fn eintraege(&self) -> Vec<Eintrag> {
        let mut v: Vec<(i64, Eintrag)> = Vec::new();
        for k in &self.bestand.kaeufe {
            for t in k.teile.iter().filter(|t| matches!(t.status, Status::Lager | Status::Inseriert)) {
                v.push((
                    k.datum,
                    Eintrag {
                        schluessel: daten::schluessel(t.id),
                        name: t.name.clone(),
                        status: Some(t.status),
                        teil_id: t.id,
                        marktwert: t.schaetzung,
                        preis: t.angebot,
                        kategorie: t.kategorie,
                        zustand: t.zustand.clone(),
                    },
                ));
            }
        }
        // Erst das Lager, darin die neuesten Käufe zuerst, dann die inserierten
        v.sort_by_key(|(datum, e)| (e.status == Some(Status::Inseriert), std::cmp::Reverse(*datum)));
        let mut frei: Vec<Eintrag> = self
            .entwuerfe
            .alle
            .iter()
            .filter(|(k, _)| k.starts_with("frei-"))
            .map(|(k, e)| Eintrag {
                schluessel: k.clone(),
                name: if e.bezeichnung.trim().is_empty() { "Neues Inserat".into() } else { e.bezeichnung.clone() },
                status: None,
                teil_id: 0,
                marktwert: None,
                preis: Some(e.preis),
                kategorie: e.kategorie,
                zustand: String::new(),
            })
            .collect();
        frei.sort_by(|a, b| b.schluessel.cmp(&a.schluessel));
        frei.into_iter().chain(v.into_iter().map(|(_, e)| e)).collect()
    }

    /// Entwurf zum Eintrag, beim ersten Öffnen aus dem Bestand vorgeschlagen
    fn entwurf_fuer(&mut self, e: &Eintrag) {
        if !self.entwuerfe.alle.contains_key(&e.schluessel) {
            let preis = e.preis.or(e.marktwert.map(pc_check::bestand::glatter_preis)).unwrap_or(0.0);
            let neu = inserat::vorschlag(e.teil_id, &e.name, e.kategorie, &e.zustand, preis, &self.einst.vorgaben());
            self.entwuerfe.alle.insert(e.schluessel.clone(), neu);
            self.geaendert = Some(Instant::now());
            // EAN, Herstellernummer, Hersteller und Merkmale gleich im Internet suchen
            if self.ebay.is_some() {
                self.suchen(&e.schluessel);
            }
        }
    }

    /// Im Internet nach EAN, Herstellernummer, Hersteller und Merkmalen suchen, im Hintergrund
    fn suchen(&mut self, key: &str) {
        let Some(ebay) = self.ebay.clone() else {
            self.status = "Für die Suche den eBay-Schlüssel in PC-Check eintragen".into();
            return;
        };
        let Some(bez) = self.entwuerfe.alle.get(key).map(|e| e.bezeichnung.trim().to_string()).filter(|b| !b.is_empty()) else { return };
        if !self.sucht.insert(key.to_string()) {
            return;
        }
        self.status = format!("Suche {bez} im Internet");
        let (tx, ctx, key) = (self.tx.clone(), self.ctx.clone(), key.to_string());
        std::thread::spawn(move || {
            let f = pc_check::net::Fetcher::new((0.3, 0.8));
            let _ = tx.send(Nachricht::Fund(key, ebay.suchen(&f, &bez)));
            ctx.request_repaint();
        });
    }

    fn foto_ordner(&self, key: &str) -> PathBuf {
        self.dir.join("fotos").join(key.replace(['/', '\\', ':'], "-"))
    }

    /// Fotos in den Ordner der App kopieren und, mit imgbb-Schlüssel, gleich hochladen
    fn fotos_hinzufuegen(&mut self, key: &str, dateien: Vec<PathBuf>) {
        let ordner = self.foto_ordner(key);
        let _ = std::fs::create_dir_all(&ordner);
        let Some(e) = self.entwuerfe.alle.get_mut(key) else { return };
        let mut neu = 0;
        for quelle in dateien {
            let ext = quelle.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                continue;
            }
            let name = quelle.file_name().and_then(|n| n.to_str()).unwrap_or("foto.jpg");
            let ziel = ordner.join(format!("{:02}-{name}", e.fotos.len() + 1));
            if std::fs::copy(&quelle, &ziel).is_ok() {
                e.fotos.push(inserat::Foto { datei: ziel.display().to_string(), url: String::new() });
                neu += 1;
            }
        }
        self.geaendert = Some(Instant::now());
        self.status = if neu == 0 { "Keine Fotos: nur JPG, PNG oder WebP".into() } else { format!("{neu} Fotos hinzugefügt") };
        if neu > 0 && !self.einst.imgbb.trim().is_empty() {
            self.hochladen(key);
        }
    }

    /// Fotos ohne Adresse zu imgbb hochladen, im Hintergrund, eins nach dem anderen
    fn hochladen(&mut self, key: &str) {
        let schluessel = self.einst.imgbb.trim().to_string();
        if schluessel.is_empty() {
            self.status = "Für das Hochladen den imgbb-Schlüssel unter Einstellungen eintragen".into();
            return;
        }
        let Some(e) = self.entwuerfe.alle.get(key) else { return };
        let offen: Vec<String> = e.fotos.iter().filter(|f| f.url.trim().is_empty()).map(|f| f.datei.clone()).collect();
        if offen.is_empty() || !self.laedt.insert(key.to_string()) {
            return;
        }
        self.status = format!("Lade {} Fotos hoch", offen.len());
        let (tx, ctx, key) = (self.tx.clone(), self.ctx.clone(), key.to_string());
        std::thread::spawn(move || {
            let f = pc_check::net::Fetcher::new((0.2, 0.5));
            for datei in offen {
                let r = suche::hochladen(&f, &schluessel, Path::new(&datei));
                let _ = tx.send(Nachricht::Foto(key.clone(), datei, r));
                ctx.request_repaint();
            }
            let _ = tx.send(Nachricht::FotosFertig(key));
            ctx.request_repaint();
        });
    }

    /// Ergebnisse der Hintergrund-Threads übernehmen
    fn nachrichten(&mut self) {
        while let Ok(n) = self.rx.try_recv() {
            match n {
                Nachricht::Fund(key, r) => {
                    self.sucht.remove(&key);
                    let Some(e) = self.entwuerfe.alle.get_mut(&key) else { continue };
                    match r {
                        Ok(f) => {
                            let n = e.uebernehmen(&f);
                            let marke = if e.merkmal("Marke").is_empty() { f.marke.clone() } else { e.merkmal("Marke").to_string() };
                            let gelernt = self.einst.hersteller_lernen(&marke, &f.hersteller);
                            if gelernt {
                                self.einst.speichern(&self.dir);
                            }
                            let fehlt: Vec<&str> = [("EAN", f.ean.is_empty()), ("Herstellernummer", f.herstellernummer.is_empty()), ("Hersteller", f.hersteller.is_empty())]
                                .iter()
                                .filter(|(_, leer)| *leer)
                                .map(|(n, _)| *n)
                                .collect();
                            self.status = format!(
                                "{n} Angaben ergänzt · {}{}",
                                f.quelle,
                                if fehlt.is_empty() { String::new() } else { format!(" · nicht gefunden: {}", fehlt.join(", ")) }
                            );
                        }
                        Err(f) => {
                            e.gesucht = true;
                            self.status = f;
                        }
                    }
                    self.geaendert = Some(Instant::now());
                }
                Nachricht::Foto(key, datei, r) => match r {
                    Ok(url) => {
                        if let Some(foto) = self.entwuerfe.alle.get_mut(&key).and_then(|e| e.fotos.iter_mut().find(|f| f.datei == datei)) {
                            foto.url = url;
                            self.geaendert = Some(Instant::now());
                        }
                    }
                    Err(f) => self.status = f,
                },
                Nachricht::FotosFertig(key) => {
                    self.laedt.remove(&key);
                    let offen = self.entwuerfe.alle.get(&key).map(|e| e.nicht_hochgeladen()).unwrap_or(0);
                    if offen == 0 {
                        self.status = "Fotos hochgeladen, sie stehen in der eBay-Beschreibung".into();
                    }
                }
            }
        }
    }

    fn neu_vorschlagen(&mut self, e: &Eintrag) {
        self.entwuerfe.alle.remove(&e.schluessel);
        self.entwurf_fuer(e);
        self.status = format!("{} neu vorgeschlagen", e.name);
    }

    fn freies_inserat(&mut self) {
        self.entwuerfe.naechste_frei += 1;
        let k = format!("frei-{:06}", self.entwuerfe.naechste_frei);
        let v = self.einst.vorgaben();
        let e = Entwurf { vb: v.vb, versand: v.versand, fragen: v.fragen, gewaehrleistung: v.gewerblich, ..Default::default() };
        self.entwuerfe.alle.insert(k.clone(), e);
        self.auswahl = Some(k);
        self.reiter = Reiter::Angaben;
        self.seite = Seite::Inserieren;
        self.geaendert = Some(Instant::now());
    }

    /// Bestand neu lesen, wenn PC-Check ihn geändert hat
    fn bestand_pruefen(&mut self, sofort: bool) {
        if !sofort && self.bestand_geprueft.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.bestand_geprueft = Instant::now();
        let stand = daten::bestand_stand(&self.pc_dir);
        if sofort || stand != self.bestand_stand {
            (self.bestand, self.bestand_stand) = daten::bestand_laden(&self.pc_dir);
        }
    }

    fn speichern_wenn_noetig(&mut self, sofort: bool) {
        if let Some(t) = self.geaendert {
            if sofort || t.elapsed() > Duration::from_secs(1) {
                self.entwuerfe.speichern(&self.dir);
                self.geaendert = None;
            }
        }
    }

    fn kopfleiste(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if theme::action_button(ui, "Freies Inserat", self.akzent).on_hover_text("Inserat ohne Teil aus dem Bestand").clicked() {
                self.freies_inserat();
            }
            if ui.button("Bestand neu laden").clicked() {
                self.bestand_pruefen(true);
                self.status = "Bestand neu geladen".into();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let suche = ui.add(egui::TextEdit::singleline(&mut self.suche).hint_text("Teile suchen · Strg+F").desired_width(260.0));
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                    suche.request_focus();
                }
                if (suche.has_focus() || suche.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.suche.clear();
                    suche.surrender_focus();
                }
            });
        });
    }

    fn seitenleiste(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(APP_NAME).size(17.0).strong().color(self.akzent));
        });
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Bestand aus PC-Check").small().color(theme::TEXT_MUTED));
        });
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        for (s, name) in [(Seite::Inserieren, "Inserieren"), (Seite::Einstellungen, "Einstellungen")] {
            if theme::nav_item(ui, self.seite == s, name, self.akzent).clicked() {
                self.seite = s;
            }
        }
        ui.add_space(18.0);
        let teile = || self.bestand.kaeufe.iter().flat_map(|k| k.teile.iter());
        let lager = teile().filter(|t| t.status == Status::Lager).count();
        let inseriert = teile().filter(|t| t.status == Status::Inseriert).count();
        for (n, text, farbe) in [(lager, "im Lager", theme::PRESENT), (inseriert, "inseriert", theme::BLUE)] {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(n.to_string()).strong().color(farbe));
                ui.label(RichText::new(text).color(theme::TEXT_MUTED));
            });
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(&self.status).small().color(theme::TEXT_MUTED)).wrap());
            });
        });
    }

    fn liste(&mut self, ui: &mut egui::Ui) {
        let eintraege = self.eintraege();
        let q = self.suche.to_lowercase();
        let mut gewaehlt: Option<usize> = None;
        let mut neu: Option<usize> = None;
        let mut loeschen: Option<String> = None;
        ui.add_space(14.0);
        if eintraege.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Keine Teile im Bestand. PC-Check-Ordner: {}", self.pc_dir.display())).small().color(theme::TEXT_MUTED),
                )
                .wrap(),
            );
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut gruppe = "";
            for (i, e) in eintraege.iter().enumerate() {
                if !q.is_empty() && !e.name.to_lowercase().contains(&q) {
                    continue;
                }
                let g = match e.status {
                    None => "Freie Inserate",
                    Some(Status::Lager) => "Im Lager",
                    _ => "Inseriert",
                };
                if g != gruppe {
                    gruppe = g;
                    ui.add_space(6.0);
                    ui.label(RichText::new(g).small().color(theme::TEXT_MUTED));
                }
                let preis = e.preis.or(e.marktwert).map(|p| format!(" · {}", euro(p))).unwrap_or_default();
                let farbe = if e.status == Some(Status::Inseriert) { theme::TEXT_SOFT } else { theme::PRESENT };
                let kante = (e.status == Some(Status::Inseriert)).then_some(theme::BLUE);
                let r = theme::list_row(ui, &format!("{}{preis}", e.name), farbe, self.auswahl.as_deref() == Some(e.schluessel.as_str()), kante, self.akzent);
                if r.clicked() {
                    gewaehlt = Some(i);
                }
                r.context_menu(|ui| {
                    if ui.button("Öffnen").clicked() {
                        gewaehlt = Some(i);
                        ui.close();
                    }
                    if e.teil_id != 0 && ui.button("Neu vorschlagen").on_hover_text("Angaben verwerfen und aus dem Bestand neu vorschlagen").clicked() {
                        neu = Some(i);
                        ui.close();
                    }
                    if e.teil_id == 0 && ui.button("Entwurf löschen").clicked() {
                        loeschen = Some(e.schluessel.clone());
                        ui.close();
                    }
                });
            }
        });
        if let Some(i) = gewaehlt {
            self.entwurf_fuer(&eintraege[i]);
            self.auswahl = Some(eintraege[i].schluessel.clone());
        }
        if let Some(i) = neu {
            self.neu_vorschlagen(&eintraege[i]);
            self.auswahl = Some(eintraege[i].schluessel.clone());
        }
        if let Some(k) = loeschen {
            self.entwuerfe.alle.remove(&k);
            if self.auswahl.as_deref() == Some(k.as_str()) {
                self.auswahl = None;
            }
            self.geaendert = Some(Instant::now());
        }
    }

    fn reiter_knopf(&mut self, ui: &mut egui::Ui, r: Reiter, text: &str) {
        let aktiv = self.reiter == r;
        let knopf = egui::Button::new(RichText::new(text).color(if aktiv { self.akzent } else { theme::TEXT_SOFT }))
            .fill(if aktiv { theme::BAR } else { theme::BG })
            .stroke(egui::Stroke::new(1.0, if aktiv { self.akzent } else { theme::BORDER }));
        if ui.add(knopf).clicked() {
            self.reiter = r;
        }
    }

    fn inserieren(&mut self, ui: &mut egui::Ui) {
        let Some(k) = self.auswahl.clone().filter(|k| self.entwuerfe.alle.contains_key(k)) else {
            theme::page_title(ui, "Inserieren", self.akzent);
            ui.add_space(8.0);
            ui.label(RichText::new("Links ein Teil aus dem Bestand wählen oder oben ein freies Inserat anlegen.").color(theme::TEXT_MUTED));
            return;
        };
        let mut e = self.entwuerfe.alle[&k].clone();
        let vorher = e.clone();
        let titel = if e.bezeichnung.trim().is_empty() { "Neues Inserat".to_string() } else { e.bezeichnung.clone() };
        theme::page_title(ui, &titel, self.akzent);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            self.reiter_knopf(ui, Reiter::Angaben, "Angaben");
            self.reiter_knopf(ui, Reiter::Ebay, "eBay");
            self.reiter_knopf(ui, Reiter::Kleinanzeigen, "Kleinanzeigen");
        });
        ui.add_space(10.0);
        self.wertbreite = (ui.available_width() - 300.0).clamp(220.0, 520.0);
        let mut aktion: Option<Kanal> = None;
        let mut knopf: Option<Aktion> = None;
        if e.bezeichnung.trim().is_empty() && self.reiter != Reiter::Angaben {
            ui.label(RichText::new("Erst unter Angaben eine Bezeichnung eintragen.").color(theme::YELLOW));
            self.reiter = Reiter::Angaben;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.reiter {
            Reiter::Angaben => knopf = self.angaben(ui, &mut e, &k),
            Reiter::Ebay => aktion = self.ebay(ui, &e),
            Reiter::Kleinanzeigen => aktion = self.kleinanzeigen(ui, &e),
        });
        if e != vorher {
            self.entwuerfe.alle.insert(k.clone(), e.clone());
            self.geaendert = Some(Instant::now());
        }
        match knopf {
            Some(Aktion::Suchen) => self.suchen(&k),
            Some(Aktion::Hochladen) => self.hochladen(&k),
            Some(Aktion::FotosWaehlen) => {
                if let Some(dateien) = rfd::FileDialog::new().add_filter("Fotos", &["jpg", "jpeg", "png", "webp"]).set_title("Fotos hinzufügen").pick_files() {
                    self.fotos_hinzufuegen(&k, dateien);
                }
            }
            Some(Aktion::FotoWeg(i)) => {
                if let Some(e) = self.entwuerfe.alle.get_mut(&k) {
                    if i < e.fotos.len() {
                        let foto = e.fotos.remove(i);
                        let _ = std::fs::remove_file(&foto.datei);
                        self.geaendert = Some(Instant::now());
                    }
                }
            }
            Some(Aktion::FotoOrdner) => {
                let ordner = self.foto_ordner(&k);
                let _ = std::fs::create_dir_all(&ordner);
                let _ = open::that(&ordner);
            }
            None => {}
        }
        if let Some(kanal) = aktion {
            match daten::als_inseriert(&self.pc_dir, e.teil_id, e.preis, kanal, chrono::Utc::now().timestamp()) {
                Ok(name) => {
                    self.status = format!("{name} als inseriert markiert · {} · {}", kanal.name(), euro(e.preis));
                    self.bestand_pruefen(true);
                }
                Err(f) => self.status = f,
            }
        }
    }

    fn angaben(&mut self, ui: &mut egui::Ui, e: &mut Entwurf, key: &str) -> Option<Aktion> {
        let mut aktion = None;
        let breit = (ui.available_width() - 200.0).clamp(280.0, 640.0);
        egui::Grid::new("angaben").num_columns(2).spacing([24.0, 8.0]).min_col_width(150.0).show(ui, |ui| {
            ui.label("Bezeichnung");
            ui.horizontal(|ui| {
                let feld = ui.add(egui::TextEdit::singleline(&mut e.bezeichnung).hint_text("etwa ASUS ROG Strix GTX 1080 Ti 11GB").desired_width(breit - 170.0));
                // Freies Inserat ohne Merkmale: nach dem Eintippen gleich erkennen
                let von_selbst = feld.lost_focus() && e.merkmale.is_empty() && !e.bezeichnung.trim().is_empty();
                if ui.button("Merkmale erkennen").on_hover_text("Kategorie und Artikelmerkmale aus der Bezeichnung neu ableiten").clicked() || von_selbst {
                    if let Some(p) = inserat::erkennen(&e.bezeichnung, None) {
                        e.kategorie = Some(p.category);
                    }
                    e.merkmale = inserat::merkmale_vorschlag(&e.bezeichnung, e.kategorie);
                    self.status = "Merkmale neu erkannt".into();
                }
            });
            ui.end_row();
            ui.label("Kategorie");
            egui::ComboBox::from_id_salt("kategorie").selected_text(e.kategorie.map(|c| c.name()).unwrap_or("Sonstiges")).show_ui(ui, |ui| {
                for c in Category::ALL {
                    ui.selectable_value(&mut e.kategorie, Some(c), c.name());
                }
                ui.selectable_value(&mut e.kategorie, None, "Sonstiges");
            });
            ui.end_row();
            ui.label("Zustand");
            egui::ComboBox::from_id_salt("zustand").selected_text(e.zustand.name()).show_ui(ui, |ui| {
                for z in Zustand::ALLE {
                    ui.selectable_value(&mut e.zustand, z, z.name());
                }
            });
            ui.end_row();
            ui.label("Preis");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut e.preis).range(0.0..=20_000.0).speed(1.0).suffix(" €"));
                ui.checkbox(&mut e.vb, "Verhandelbar");
                ui.checkbox(&mut e.versand, "Versand möglich");
                if let Some(w) = self.marktwert(e.teil_id) {
                    ui.label(RichText::new(format!("Marktwert {}", euro(w))).small().color(theme::TEXT_MUTED));
                }
            });
            ui.end_row();
            if e.kategorie == Some(Category::Case) {
                ui.label("Farbe");
                ui.add(egui::TextEdit::singleline(&mut e.farbe).hint_text("etwa schwarz").desired_width(160.0));
                ui.end_row();
            }
            ui.label("Nutzung");
            ui.add(egui::TextEdit::multiline(&mut e.nutzung).desired_rows(2).desired_width(breit).hint_text("Wie das Teil benutzt wurde"));
            ui.end_row();
            ui.label("Weitere Infos");
            ui.add(egui::TextEdit::multiline(&mut e.infos).desired_rows(3).desired_width(breit).hint_text("Was das Teil bietet, vor dem Zustand"));
            ui.end_row();
            ui.label("Zustandshinweise");
            ui.add(egui::TextEdit::multiline(&mut e.hinweise).desired_rows(2).desired_width(breit).hint_text("Mängel oder Gebrauchsspuren, nach dem Zustand"));
            ui.end_row();
            ui.label("Stichpunkte");
            ui.add(egui::TextEdit::multiline(&mut e.punkte).desired_rows(4).desired_width(breit).hint_text("Einer je Zeile, etwa 1x USB-C 3.1"));
            ui.end_row();
            ui.label("Sätze");
            ui.vertical(|ui| {
                ui.checkbox(&mut e.fragen, "Bei Fragen gerne melden");
                ui.checkbox(&mut e.gewaehrleistung, "Gewährleistung, gewerblicher Verkauf");
            });
            ui.end_row();
            ui.label("Im Internet");
            ui.horizontal(|ui| {
                let laeuft = self.sucht.contains(key);
                let text = if e.gesucht { "Erneut suchen" } else { "EAN, Herstellernummer und Merkmale suchen" };
                if ui
                    .add_enabled(!laeuft && self.ebay.is_some(), egui::Button::new(text))
                    .on_hover_text("Über die eBay-API: passende Angebote, neue zuerst. Füllt nur leere Felder, auch Hersteller mit Adresse und Kontakt")
                    .clicked()
                {
                    aktion = Some(Aktion::Suchen);
                }
                if laeuft {
                    ui.spinner();
                } else if self.ebay.is_none() {
                    ui.label(RichText::new("eBay-Schlüssel in PC-Check eintragen").small().color(theme::YELLOW))
                        .on_hover_text("PC-Check: Einstellungen → Preise → eBay-API. Danach unter Einstellungen hier neu einlesen");
                }
            });
            ui.end_row();
            ui.label("EAN");
            ui.add(egui::TextEdit::singleline(&mut e.ean).desired_width(240.0).hint_text("wird gesucht"));
            ui.end_row();
            ui.label("Weitere Bild-Adressen");
            ui.add(egui::TextEdit::multiline(&mut e.bilder).desired_rows(2).desired_width(breit).hint_text("Optional, eine je Zeile, nach den eigenen Fotos"));
            ui.end_row();
        });
        ui.add_space(14.0);
        theme::section_title(ui, "Fotos", self.akzent);
        ui.horizontal(|ui| {
            if ui.button("Fotos hinzufügen").clicked() {
                aktion = Some(Aktion::FotosWaehlen);
            }
            let offen = e.nicht_hochgeladen();
            if offen > 0 {
                let laeuft = self.laedt.contains(key);
                if ui.add_enabled(!laeuft, egui::Button::new(format!("{offen} hochladen"))).on_hover_text("Zu imgbb, damit die eBay-Beschreibung sie zeigt").clicked() {
                    aktion = Some(Aktion::Hochladen);
                }
                if laeuft {
                    ui.spinner();
                }
            }
            if ui.button("Ordner öffnen").on_hover_text("Von dort lassen sich die Fotos ins Formular von Kleinanzeigen oder eBay ziehen").clicked() {
                aktion = Some(Aktion::FotoOrdner);
            }
            ui.label(RichText::new("oder Fotos ins Fenster ziehen").small().color(theme::TEXT_MUTED));
        });
        if !e.fotos.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (i, f) in e.fotos.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.add(egui::Image::new(format!("file://{}", f.datei)).fit_to_exact_size(egui::vec2(120.0, 90.0)).corner_radius(5));
                        ui.horizontal(|ui| {
                            let (text, farbe) = if f.url.is_empty() { ("lokal", theme::TEXT_MUTED) } else { ("online", theme::PROGRESS) };
                            ui.label(RichText::new(text).small().color(farbe));
                            if ui.small_button("Entfernen").clicked() {
                                aktion = Some(Aktion::FotoWeg(i));
                            }
                        });
                    });
                }
            });
        }
        ui.add_space(14.0);
        theme::section_title(ui, "Artikelmerkmale", self.akzent);
        let mut weg: Option<usize> = None;
        egui::Grid::new("merkmale").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
            for (i, m) in e.merkmale.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // Im Grid begrenzt die Spaltenbreite des letzten Frames die Felder: Mindestgröße setzen
                    ui.add(egui::TextEdit::singleline(&mut m.name).min_size(egui::vec2(250.0, 0.0)).desired_width(250.0));
                    if m.pflicht {
                        ui.label(RichText::new("Pflicht").small().color(if m.wert.trim().is_empty() { theme::YELLOW } else { theme::TEXT_MUTED }));
                    }
                });
                let hinweis = if m.name == "EAN" { "oder Nicht zutreffend" } else { "" };
                ui.add(egui::TextEdit::singleline(&mut m.wert).min_size(egui::vec2(300.0, 0.0)).desired_width(300.0).hint_text(hinweis));
                if ui.small_button("Entfernen").clicked() {
                    weg = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = weg {
            e.merkmale.remove(i);
        }
        if ui.button("Merkmal hinzufügen").clicked() {
            e.merkmale.push(Default::default());
        }
        aktion
    }

    fn marktwert(&self, teil_id: u64) -> Option<f64> {
        self.bestand.kaeufe.iter().flat_map(|k| k.teile.iter()).find(|t| t.id == teil_id && teil_id != 0)?.schaetzung
    }

    /// Zeile mit Name, Wert und Kopieren-Knopf
    fn kopierzeile(&mut self, ui: &mut egui::Ui, name: &str, wert: &str, zusatz: &str) {
        ui.label(RichText::new(name).color(theme::TEXT_MUTED));
        // Feste Breite: Im Grid würde die Spalte sonst auf die Breite des letzten Frames schrumpfen
        let breite = self.wertbreite;
        if wert.trim().is_empty() {
            ui.horizontal(|ui| {
                ui.set_min_width(breite);
                ui.label(RichText::new("–").color(theme::TEXT_MUTED));
                if zusatz == "Pflicht" {
                    ui.label(RichText::new("Pflicht, fehlt").small().color(theme::YELLOW));
                }
            });
            ui.label("");
        } else {
            ui.horizontal(|ui| {
                ui.set_min_width(breite);
                ui.set_max_width(breite);
                ui.add(egui::Label::new(RichText::new(wert).color(theme::TEXT)).wrap());
                if !zusatz.is_empty() {
                    ui.label(RichText::new(zusatz).small().color(theme::TEXT_MUTED));
                }
            });
            if ui.small_button("Kopieren").clicked() {
                ui.ctx().copy_text(wert.to_string());
                self.status = format!("{name} kopiert");
            }
        }
        ui.end_row();
    }

    fn markier_knopf(&mut self, ui: &mut egui::Ui, e: &Entwurf, kanal: Kanal) -> bool {
        ui.add_space(16.0);
        if e.teil_id == 0 {
            ui.label(RichText::new("Freies Inserat: nicht im Bestand von PC-Check").small().color(theme::TEXT_MUTED));
            return false;
        }
        theme::action_button(ui, &format!("Als inseriert markieren · {}", kanal.name()), self.akzent)
            .on_hover_text("Im Bestand von PC-Check: Status inseriert, Preis als Angebot, Kanal und Datum")
            .clicked()
    }

    fn ebay(&mut self, ui: &mut egui::Ui, e: &Entwurf) -> Option<Kanal> {
        let titel = e.titel_ebay();
        theme::section_title(ui, "Angebot", self.akzent);
        egui::Grid::new("ebay").num_columns(3).spacing([18.0, 8.0]).show(ui, |ui| {
            self.kopierzeile(ui, "Titel", &titel, &format!("{}/80", titel.chars().count()));
            ui.label(RichText::new("Kategorie").color(theme::TEXT_MUTED));
            ui.label(inserat::ebay_kategorie(e.kategorie));
            ui.label("");
            ui.end_row();
            self.kopierzeile(ui, "Zustand", e.zustand.ebay(), "");
            self.kopierzeile(ui, "Preis", &e.preis_text(), "€");
        });
        ui.add_space(12.0);
        theme::section_title(ui, "Artikelmerkmale", self.akzent);
        egui::Grid::new("ebay_merkmale").num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
            for m in e.merkmale.iter().filter(|m| !m.name.trim().is_empty()) {
                let fehlt = m.pflicht && m.wert.trim().is_empty();
                self.kopierzeile(ui, &m.name, &m.wert, if fehlt { "Pflicht" } else { "" });
            }
        });
        ui.add_space(12.0);
        theme::section_title(ui, "Beschreibung", self.akzent);
        let html = vorlage::html(&titel, &e.html_beschreibung(), &e.bild_liste(), &self.einst.shop, &self.einst.logo);
        ui.horizontal(|ui| {
            if ui.button("HTML kopieren").on_hover_text("In das HTML-Feld der eBay-Beschreibung einfügen").clicked() {
                ui.ctx().copy_text(html.clone());
                self.status = "HTML-Beschreibung kopiert".into();
            }
            if ui.button("Vorschau im Browser").clicked() {
                let pfad = self.dir.join("vorschau.html");
                let seite = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body>{html}</body></html>", vorlage::escape(&titel));
                match std::fs::write(&pfad, seite) {
                    Ok(()) => {
                        let _ = open::that(&pfad);
                    }
                    Err(f) => self.status = format!("Vorschau nicht gespeichert: {f}"),
                }
            }
            let n = e.bild_liste().len();
            ui.label(RichText::new(if n == 0 { "ohne Bilder".to_string() } else { format!("{n} Bilder in der Galerie") }).small().color(theme::TEXT_MUTED));
            let offen = e.nicht_hochgeladen();
            if offen > 0 {
                ui.label(RichText::new(format!("{offen} Fotos noch nicht hochgeladen · unter Angaben")).small().color(theme::YELLOW));
            }
        });
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(e.text()).color(theme::TEXT)).wrap());
        self.markier_knopf(ui, e, Kanal::Ebay).then_some(Kanal::Ebay)
    }

    fn kleinanzeigen(&mut self, ui: &mut egui::Ui, e: &Entwurf) -> Option<Kanal> {
        let titel = e.titel_kleinanzeigen();
        let text = e.text();
        theme::section_title(ui, "Anzeige", self.akzent);
        egui::Grid::new("ka").num_columns(3).spacing([18.0, 8.0]).show(ui, |ui| {
            self.kopierzeile(ui, "Titel", &titel, &format!("{} Zeichen", titel.chars().count()));
            ui.label(RichText::new("Kategorie").color(theme::TEXT_MUTED));
            ui.label("Elektronik > PC-Zubehör & Software");
            ui.label("");
            ui.end_row();
            self.kopierzeile(ui, "Art", inserat::kleinanzeigen_art(e.kategorie), "");
            self.kopierzeile(ui, "Zustand", e.zustand.kleinanzeigen(), "");
            self.kopierzeile(ui, "Versand", if e.versand { "Versand möglich" } else { "Nur Abholung" }, "");
            self.kopierzeile(ui, "Preis", &e.preis_text(), if e.vb { "VB" } else { "Festpreis" });
        });
        ui.add_space(12.0);
        theme::section_title(ui, "Beschreibung", self.akzent);
        ui.horizontal(|ui| {
            if ui.button("Beschreibung kopieren").clicked() {
                ui.ctx().copy_text(text.clone());
                self.status = "Beschreibung kopiert".into();
            }
            let n = text.chars().count();
            ui.label(RichText::new(format!("{n}/4000")).small().color(if n > 4000 { theme::RED } else { theme::TEXT_MUTED }));
        });
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(&text).color(theme::TEXT)).wrap());
        ui.add_space(12.0);
        theme::section_title(ui, "Produktsicherheit und Gewährleistung", self.akzent);
        let marke = e.merkmal("Marke").to_string();
        let angaben = self.einst.hersteller_angaben(&marke).map(str::to_string);
        egui::Grid::new("ka_gpsr").num_columns(3).spacing([18.0, 8.0]).show(ui, |ui| {
            self.kopierzeile(ui, "EAN", &e.ean, "Pflicht");
            self.kopierzeile(ui, "Herstellernummer", e.herstellernummer(), "Pflicht");
            self.kopierzeile(ui, "Produkthersteller", &marke, "");
            match &angaben {
                Some(a) => self.kopierzeile(ui, "Adresse und Kontakt", a, ""),
                None => {
                    ui.label(RichText::new("Adresse und Kontakt").color(theme::TEXT_MUTED));
                    ui.label(RichText::new("Nicht gefunden · unter Angaben im Internet suchen oder unter Einstellungen eintragen").small().color(theme::YELLOW));
                    ui.label("");
                    ui.end_row();
                }
            }
            let gewaehr = if e.gewaehrleistung { "Gewerblich: ein Jahr" } else { "Privatverkauf" };
            self.kopierzeile(ui, "Gewährleistung", gewaehr, "");
            self.kopierzeile(ui, "Zustandshinweise", e.hinweise.trim(), "");
        });
        self.markier_knopf(ui, e, Kanal::Kleinanzeigen).then_some(Kanal::Kleinanzeigen)
    }

    fn einstellungen(&mut self, ui: &mut egui::Ui) {
        let vorher = self.einst.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::section_title(ui, "eBay-Vorlage", self.akzent);
            egui::Grid::new("einst").num_columns(2).spacing([24.0, 10.0]).min_col_width(180.0).show(ui, |ui| {
                ui.label("Shop-Name bei eBay");
                ui.add(egui::TextEdit::singleline(&mut self.einst.shop).desired_width(260.0)).on_hover_text("Für die Links Shop, Bewertungen und Kontakt in der Vorlage");
                ui.end_row();
                ui.label("Logo");
                ui.add(egui::TextEdit::singleline(&mut self.einst.logo).desired_width(460.0)).on_hover_text("Bild-Adresse des Logos oben in der Vorlage");
                ui.end_row();
            });
            ui.add_space(14.0);
            theme::section_title(ui, "Neue Inserate", self.akzent);
            egui::Grid::new("vorgaben").num_columns(2).spacing([24.0, 10.0]).min_col_width(180.0).show(ui, |ui| {
                ui.label("Verkauf");
                ui.checkbox(&mut self.einst.gewerblich, "Gewerblich, mit Gewährleistung in der Beschreibung");
                ui.end_row();
                ui.label("Vorbelegt");
                ui.vertical(|ui| {
                    ui.checkbox(&mut self.einst.versand, "Versand möglich");
                    ui.checkbox(&mut self.einst.vb, "Preis verhandelbar");
                    ui.checkbox(&mut self.einst.fragen, "Bei Fragen gerne melden");
                });
                ui.end_row();
            });
            ui.add_space(14.0);
            theme::section_title(ui, "Hersteller für die Produktsicherheit", self.akzent);
            ui.label(RichText::new("Name wie die Marke im Inserat, dazu Adresse und Kontakt. Kleinanzeigen fragt danach.").small().color(theme::TEXT_MUTED));
            ui.add_space(4.0);
            let mut weg = None;
            egui::Grid::new("hersteller").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                for (i, (name, angaben)) in self.einst.hersteller.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(name).hint_text("etwa ASUS").min_size(egui::vec2(140.0, 0.0)).desired_width(140.0));
                    ui.add(egui::TextEdit::singleline(angaben).hint_text("Firma, Straße, Ort, E-Mail").min_size(egui::vec2(460.0, 0.0)).desired_width(460.0));
                    if ui.small_button("Entfernen").clicked() {
                        weg = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = weg {
                self.einst.hersteller.remove(i);
            }
            if ui.button("Hersteller hinzufügen").clicked() {
                self.einst.hersteller.push((String::new(), String::new()));
            }
            ui.add_space(14.0);
            theme::section_title(ui, "Fotos und Suche", self.akzent);
            egui::Grid::new("fotos_suche").num_columns(2).spacing([24.0, 10.0]).min_col_width(180.0).show(ui, |ui| {
                ui.label("imgbb-Schlüssel");
                ui.add(egui::TextEdit::singleline(&mut self.einst.imgbb).password(true).desired_width(320.0)).on_hover_text(
                    "Kostenlos: auf imgbb.com ein Konto anlegen, auf api.imgbb.com den API-Schlüssel kopieren. Die Fotos landen dort, damit die eBay-Beschreibung sie zeigen kann. Wird unter Windows verschlüsselt gespeichert",
                );
                ui.end_row();
                ui.label("Suche im Internet");
                ui.horizontal(|ui| {
                    if self.ebay.is_some() {
                        ui.label(RichText::new("eBay-Schlüssel aus PC-Check gefunden").color(theme::PROGRESS));
                    } else {
                        ui.label(RichText::new("eBay-Schlüssel fehlt · PC-Check: Einstellungen → Preise → eBay-API").color(theme::YELLOW));
                    }
                    if ui.button("Neu einlesen").clicked() {
                        self.ebay = suche::Ebay::aus_pc_check(&self.pc_dir).map(Arc::new);
                    }
                });
                ui.end_row();
            });
            ui.add_space(14.0);
            theme::section_title(ui, "PC-Check", self.akzent);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.pc_dir.display().to_string()).color(theme::TEXT_MUTED));
                if ui.button("Ordner öffnen").clicked() {
                    let _ = open::that(&self.pc_dir);
                }
            });
        });
        if self.einst != vorher {
            self.einst.speichern(&self.dir);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.nachrichten();
        self.bestand_pruefen(false);
        self.speichern_wenn_noetig(false);
        // Fotos ins Fenster gezogen: zum geöffneten Inserat
        let gezogen: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !gezogen.is_empty() {
            match self.auswahl.clone().filter(|k| self.entwuerfe.alle.contains_key(k)) {
                Some(k) => self.fotos_hinzufuegen(&k, gezogen),
                None => self.status = "Erst links ein Teil wählen, dann Fotos hineinziehen".into(),
            }
        }
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        // Teile im Lager im Fenstertitel, nur bei Änderung senden
        let lager = self.bestand.kaeufe.iter().flat_map(|k| k.teile.iter()).filter(|t| t.status == Status::Lager).count();
        let titel = if lager > 0 { format!("{APP_NAME} · {lager} im Lager") } else { APP_NAME.to_string() };
        if titel != self.titel {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(titel.clone()));
            self.titel = titel;
        }
        let bar = egui::Frame::new().fill(theme::BAR).inner_margin(egui::Margin::symmetric(10, 6));
        egui::Panel::top("top").frame(bar).show(ui, |ui| self.kopfleiste(ui));
        let side = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 0));
        egui::Panel::left("nav").frame(side).resizable(false).exact_size(200.0).show(ui, |ui| self.seitenleiste(ui));
        if self.seite == Seite::Inserieren {
            let liste = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(10, 0));
            egui::Panel::left("liste").frame(liste).resizable(true).default_size(300.0).min_size(220.0).show(ui, |ui| self.liste(ui));
        }
        let central = egui::Frame::central_panel(&ui.ctx().global_style()).inner_margin(egui::Margin { left: 20, right: 16, top: 14, bottom: 10 });
        egui::CentralPanel::default().frame(central).show(ui, |ui| match self.seite {
            Seite::Inserieren => self.inserieren(ui),
            Seite::Einstellungen => {
                theme::page_title(ui, "Einstellungen", self.akzent);
                ui.add_space(8.0);
                self.einstellungen(ui);
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.speichern_wenn_noetig(true);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(APP_NAME).with_inner_size([1280.0, 820.0]).with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    // Statt eframe::run_native: allein gleich, in der Umgebung als Tab
    umgebung::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
