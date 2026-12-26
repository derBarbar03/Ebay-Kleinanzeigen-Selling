//! eBay-Beschreibung in der Vorlage des eigenen Shops: Titel, Bildergalerie, Beschreibung, Shop-Links und Logo.
//!
//! Die Vorlage liegt unverändert unter `assets/ebay-vorlage.html`, nur die veränderlichen Stellen sind Platzhalter.

const VORLAGE: &str = include_str!("../assets/ebay-vorlage.html");

/// Text für HTML maskieren
pub fn escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Bildergalerie der Vorlage: Vorschaubilder unten, ein Klick zeigt das Bild groß. Ohne Bilder leer.
pub fn galerie(bilder: &[String]) -> String {
    if bilder.is_empty() {
        return String::new();
    }
    let mut stile = String::new();
    let mut vorschau = String::new();
    let mut gross = String::new();
    for (i, url) in bilder.iter().enumerate() {
        let n = i + 1;
        let x = i * 100;
        stile.push_str(&format!(
            "<style> .thumb{n}:active ~ .slider__wrapper > .slider {{ -webkit-transition: all 0s; -ms-transition: all 0s; transition: all 0s; transform: translateX(-{x}%); -webkit-transform: translateX(-{x}%); -ms-transform: translateX(-{x}%); }} </style>"
        ));
        let u = escape(url);
        vorschau.push_str(&format!(
            "<div class=\"thumb__float thumb{n}\"><div class=\"thumb__wrapper vertical-align-middle\"><span class=\"vertical-align-helper\"></span><img src=\"{u}\"></div></div>"
        ));
        gross.push_str(&format!("<div style=\"background-image: url(&quot;{u}&quot;);\"></div>"));
    }
    format!(
        "<div id=\"layout__gallery\" style=\"margin-bottom: 0px;\"><div><div>{stile}<div class=\"content__gallery content__gallery--bottom\">{vorschau}<div class=\"slider__wrapper\"><div class=\"slider\">{gross}</div></div></div></div></div></div>"
    )
}

/// Vollständige Beschreibung für das HTML-Feld bei eBay
pub fn html(titel: &str, beschreibung_html: &str, bilder: &[String], shop: &str, logo: &str) -> String {
    VORLAGE
        .trim_end()
        .replace("{{TITEL}}", &escape(titel))
        .replace("{{GALERIE}}", &galerie(bilder))
        .replace("{{BESCHREIBUNG}}", beschreibung_html)
        .replace("{{SHOP}}", &escape(shop.trim()))
        .replace("{{LOGO}}", &escape(logo.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorlage_fuellen() {
        let bilder = vec!["https://example.com/a.jpg".to_string(), "https://example.com/b.jpg".to_string()];
        let h = html("RTX 3070 <8GB>", "<p>Text</p>", &bilder, "barbaren-pc-shop", "https://example.com/logo.png");
        assert!(!h.contains("{{"), "alle Platzhalter ersetzt");
        assert!(h.starts_with("<div id=\"template-6\">") && h.ends_with("</div>"));
        assert!(h.contains("<h1 class=\"content__title\">RTX 3070 &lt;8GB&gt;</h1>"));
        assert!(h.contains("<div class=\"content__description\"><p>Text</p></div>"));
        assert_eq!(h.matches("https://www.ebay.de/usr/barbaren-pc-shop").count(), 4);
        assert!(h.contains("<img src=\"https://example.com/logo.png\""));
        // Zwei Bilder: zwei Vorschauen, das zweite verschiebt die Galerie um 100 %
        assert_eq!(h.matches("class=\"thumb__float thumb").count(), 2);
        assert!(h.contains(".thumb2:active ~ .slider__wrapper > .slider { -webkit-transition: all 0s; -ms-transition: all 0s; transition: all 0s; transform: translateX(-100%);"));
        // Ohne Bilder keine Galerie
        let ohne = html("X", "", &[], "shop", "logo");
        assert!(!ohne.contains("layout__gallery\"") && ohne.contains("<div id=\"layout__content\""));
    }
}
