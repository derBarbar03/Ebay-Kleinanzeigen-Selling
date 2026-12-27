# Verkauf

Windows-Programm (Rust, egui) für Inserate bei **eBay** und **Kleinanzeigen**, so schnell wie möglich aus dem Bestand von
**PC-Check**. Läuft allein und als Tab in der App-Umgebung, im Design Minimal Dark.

## So geht es

1. Links ein Teil aus dem Bestand wählen. Gezeigt werden Teile im Lager und inserierte.
2. Unter **Angaben** ist alles vorbelegt: Bezeichnung, Kategorie, Zustand, Preis aus dem Angebot oder dem Marktwert, Artikelmerkmale.
   Prüfen, ergänzen, etwa Stichpunkte oder die Lese- und Schreibgeschwindigkeit einer SSD.
3. Unter **eBay** oder **Kleinanzeigen** stehen alle Felder des jeweiligen Formulars, jedes mit „Kopieren“.
4. **Als inseriert markieren** setzt das Teil im Bestand von PC-Check auf „Inseriert“, mit Preis als Angebot, Kanal und Datum.
   PC-Check liest den Bestand innerhalb von zwei Sekunden neu ein, auch während es läuft.

Ein **freies Inserat** in der Kopfleiste geht ohne Teil aus dem Bestand. Rechtsklick auf ein Teil: öffnen, neu vorschlagen.
Alle Angaben werden je Teil gespeichert und bleiben auch nach einem Neustart.

## Beschreibung

Immer nach demselben Schema:

> Ich verkaufe hier eine leistungsstarke ASUS ROG Strix GTX 1080 Ti 11GB Grafikkarte. Die Karte wurde nur zum Gaming verwendet und
> es wurde nicht mit den Einstellungen gespielt. Sie ist daher in einwandfreiem Zustand.
>
> Auf Wunsch kann ich die Karte benchmarken, müsste dafür aber die Treiber meiner Karte deinstallieren, daher nur auf Nachfrage.
>
> Da es sich um einen gewerblichen Verkauf handelt gibt es eine einjährige Gewährleistung auf das Produkt.

Aufbau: Einleitung je Kategorie, Nutzung, weitere Infos, Zustand, bei SSDs Anschluss und Geschwindigkeit, Zustandshinweise. Danach
nach Wahl „Preis ist verhandelbar.“, „Bei Fragen gerne melden.“, bei Grafikkarten das Benchmark-Angebot, bei gewerblichem
Verkauf die Gewährleistung, zuletzt die Stichpunkte. Für Kleinanzeigen als Text mit `*`-Stichpunkten, für eBay als HTML.

## eBay

- **Titel** bis 80 Zeichen, mit Speichergröße, Speichertyp und „Grafikkarte“, wenn sie fehlen.
- **Artikelmerkmale** wie im eBay-Formular. Bei Grafikkarten aus der Bezeichnung abgeleitet: Marke, Chipsatz/GPU-Hersteller,
  Chipsatz/GPU-Modell, Speichergröße, Speichertyp, Anschluss. Die Tabelle in `src/gpu.rs` kennt GTX 10 bis RTX 50, RX 400 bis
  RX 9070 und Intel Arc; die Werte sind Vorschläge und lassen sich ändern. Auch CPUs, RAM, SSDs, Mainboards, Netzteile, Gehäuse
  und Kühler bekommen passende Merkmale.
- **Beschreibung** in der eigenen Shop-Vorlage (`assets/ebay-vorlage.html`): Titel, Galerie aus Bild-Adressen, Beschreibung.
  „HTML kopieren“ für das HTML-Feld bei eBay, „Vorschau im Browser“ zeigt sie vorher. Shop-Name und Logo unter Einstellungen.

## Kleinanzeigen

Titel, Kategorie „Elektronik > PC-Zubehör & Software“, Art, Zustand, Versand, Preis mit Festpreis oder VB, Beschreibung mit
Zeichenzähler, dazu die Angaben zur Produktsicherheit: Produktnummer, Hersteller mit Adresse und Kontakt, Gewährleistung,
Zustandshinweise. Adressen der Hersteller einmal unter Einstellungen hinterlegen, sie gelten dann für jede Marke.

## Daten

- Bestand: `bestand.json` im Ordner von PC-Check, wie PC-Check ihn wählt (`PC_CHECK_DIR` oder `%APPDATA%\PC-Check`).
  Beim Markieren ändert die App dort nur Status, Angebot, Kanal und Datum des Teils, alles andere bleibt unverändert.
- Eigene Daten: `einstellungen.json` und `entwuerfe.json` unter `%APPDATA%\Verkauf`, für Tests über `VERKAUF_DIR`.

## In die App-Umgebung

Auf der Startseite der Umgebung „Von GitHub hinzufügen“ und `derBarbar03/Ebay-Kleinanzeigen-Selling` eingeben. Die Umgebung lädt die
exe aus dem neuesten Release und hält sie ab dann aktuell.

## Entwickeln

```bash
cargo test
cargo run
```

Die Teileerkennung und der Bestand kommen als Bibliothek aus dem Repo von PC-Check.
