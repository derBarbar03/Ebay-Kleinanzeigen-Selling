//! Technische Daten gängiger Grafikkarten: Speichergrößen, Speichertyp und Anschluss.
//!
//! Schlüssel wie in PC-Check, etwa "nvidia:rtx-3070-ti". Die Werte sind Vorschläge für die Artikelmerkmale,
//! in der App lassen sie sich ändern. Gibt es ein Modell mit mehreren Speichergrößen, steht die häufigste vorn.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuDaten {
    /// Speichergrößen in GB, die häufigste zuerst
    pub vram: &'static [u32],
    pub speichertyp: &'static str,
    /// Wert für "Kompatibler Anschluss/Steckplatz"
    pub anschluss: &'static str,
}

const P3: &str = "PCI Express 3.0 x16";
const P4: &str = "PCI Express 4.0 x16";
const P4X8: &str = "PCI Express 4.0 x8";
const P4X4: &str = "PCI Express 4.0 x4";
const P5: &str = "PCI Express 5.0 x16";
const P5X8: &str = "PCI Express 5.0 x8";

const fn d(vram: &'static [u32], speichertyp: &'static str, anschluss: &'static str) -> GpuDaten {
    GpuDaten { vram, speichertyp, anschluss }
}

/// Daten zum Schlüssel aus PC-Check, `None` für unbekannte Modelle
pub fn daten(key: &str) -> Option<GpuDaten> {
    // Speichergröße im Schlüssel ("nvidia:rtx-3060@12gb") spielt hier keine Rolle
    let key = key.split('@').next().unwrap_or(key);
    Some(match key {
        "nvidia:gtx-1050" => d(&[2, 3], "GDDR5", P3),
        "nvidia:gtx-1050-ti" => d(&[4], "GDDR5", P3),
        "nvidia:gtx-1060" => d(&[6, 3], "GDDR5", P3),
        "nvidia:gtx-1070" => d(&[8], "GDDR5", P3),
        "nvidia:gtx-1070-ti" => d(&[8], "GDDR5", P3),
        "nvidia:gtx-1080" => d(&[8], "GDDR5X", P3),
        "nvidia:gtx-1080-ti" => d(&[11], "GDDR5X", P3),
        "nvidia:gtx-1650" => d(&[4], "GDDR5", P3),
        "nvidia:gtx-1650-super" => d(&[4], "GDDR6", P3),
        "nvidia:gtx-1660" => d(&[6], "GDDR5", P3),
        "nvidia:gtx-1660-super" => d(&[6], "GDDR6", P3),
        "nvidia:gtx-1660-ti" => d(&[6], "GDDR6", P3),
        "nvidia:rtx-2060" => d(&[6, 12], "GDDR6", P3),
        "nvidia:rtx-2060-super" => d(&[8], "GDDR6", P3),
        "nvidia:rtx-2070" => d(&[8], "GDDR6", P3),
        "nvidia:rtx-2070-super" => d(&[8], "GDDR6", P3),
        "nvidia:rtx-2080" => d(&[8], "GDDR6", P3),
        "nvidia:rtx-2080-super" => d(&[8], "GDDR6", P3),
        "nvidia:rtx-2080-ti" => d(&[11], "GDDR6", P3),
        "nvidia:rtx-3050" => d(&[8, 6], "GDDR6", P4X8),
        "nvidia:rtx-3060" => d(&[12, 8], "GDDR6", P4),
        "nvidia:rtx-3060-ti" => d(&[8], "GDDR6", P4),
        "nvidia:rtx-3070" => d(&[8], "GDDR6", P4),
        "nvidia:rtx-3070-ti" => d(&[8], "GDDR6X", P4),
        "nvidia:rtx-3080" => d(&[10, 12], "GDDR6X", P4),
        "nvidia:rtx-3080-ti" => d(&[12], "GDDR6X", P4),
        "nvidia:rtx-3090" => d(&[24], "GDDR6X", P4),
        "nvidia:rtx-3090-ti" => d(&[24], "GDDR6X", P4),
        "nvidia:rtx-4060" => d(&[8], "GDDR6", P4X8),
        "nvidia:rtx-4060-ti" => d(&[8, 16], "GDDR6", P4X8),
        "nvidia:rtx-4070" => d(&[12], "GDDR6X", P4),
        "nvidia:rtx-4070-super" => d(&[12], "GDDR6X", P4),
        "nvidia:rtx-4070-ti" => d(&[12], "GDDR6X", P4),
        "nvidia:rtx-4070-ti-super" => d(&[16], "GDDR6X", P4),
        "nvidia:rtx-4080" => d(&[16], "GDDR6X", P4),
        "nvidia:rtx-4080-super" => d(&[16], "GDDR6X", P4),
        "nvidia:rtx-4090" => d(&[24], "GDDR6X", P4),
        "nvidia:rtx-5060" => d(&[8], "GDDR7", P5X8),
        "nvidia:rtx-5060-ti" => d(&[16, 8], "GDDR7", P5X8),
        "nvidia:rtx-5070" => d(&[12], "GDDR7", P5),
        "nvidia:rtx-5070-ti" => d(&[16], "GDDR7", P5),
        "nvidia:rtx-5080" => d(&[16], "GDDR7", P5),
        "nvidia:rtx-5090" => d(&[32], "GDDR7", P5),
        "amd:rx-470" | "amd:rx-480" | "amd:rx-570" | "amd:rx-580" => d(&[8, 4], "GDDR5", P3),
        "amd:rx-590" => d(&[8], "GDDR5", P3),
        "amd:rx-5500-xt" => d(&[8, 4], "GDDR6", P4X8),
        "amd:rx-5600-xt" => d(&[6], "GDDR6", P4),
        "amd:rx-5700" | "amd:rx-5700-xt" => d(&[8], "GDDR6", P4),
        "amd:rx-6400" => d(&[4], "GDDR6", P4X4),
        "amd:rx-6500-xt" => d(&[4, 8], "GDDR6", P4X4),
        "amd:rx-6600" | "amd:rx-6600-xt" | "amd:rx-6650-xt" => d(&[8], "GDDR6", P4X8),
        "amd:rx-6700" => d(&[10], "GDDR6", P4),
        "amd:rx-6700-xt" | "amd:rx-6750-xt" => d(&[12], "GDDR6", P4),
        "amd:rx-6800" | "amd:rx-6800-xt" | "amd:rx-6900-xt" | "amd:rx-6950-xt" => d(&[16], "GDDR6", P4),
        "amd:rx-7600" => d(&[8], "GDDR6", P4X8),
        "amd:rx-7600-xt" => d(&[16], "GDDR6", P4X8),
        "amd:rx-7700-xt" => d(&[12], "GDDR6", P4),
        "amd:rx-7800-xt" | "amd:rx-7900-gre" => d(&[16], "GDDR6", P4),
        "amd:rx-7900-xt" => d(&[20], "GDDR6", P4),
        "amd:rx-7900-xtx" => d(&[24], "GDDR6", P4),
        "amd:rx-9060-xt" => d(&[16, 8], "GDDR6", P5),
        "amd:rx-9070" | "amd:rx-9070-xt" => d(&[16], "GDDR6", P5),
        "intel:arc-a380" => d(&[6], "GDDR6", P4X8),
        "intel:arc-a580" => d(&[8], "GDDR6", P4X8),
        "intel:arc-a750" => d(&[8], "GDDR6", P4),
        "intel:arc-a770" => d(&[16, 8], "GDDR6", P4),
        "intel:arc-b570" => d(&[10], "GDDR6", P4X8),
        "intel:arc-b580" => d(&[12], "GDDR6", P4X8),
        _ => return None,
    })
}

/// Starke Karte, bei der "leistungsstark" in der Beschreibung passt. Alte und schwache Karten wie GT 710, GTX 1650
/// oder RX 6600 nicht.
pub fn stark(key: &str) -> bool {
    let key = key.split('@').next().unwrap_or(key);
    const STARK: [&str; 37] = [
        "nvidia:gtx-1080-ti",
        "nvidia:rtx-2070-super",
        "nvidia:rtx-2080",
        "nvidia:rtx-2080-super",
        "nvidia:rtx-2080-ti",
        "nvidia:rtx-3060-ti",
        "nvidia:rtx-3070",
        "nvidia:rtx-3070-ti",
        "nvidia:rtx-3080",
        "nvidia:rtx-3080-ti",
        "nvidia:rtx-3090",
        "nvidia:rtx-3090-ti",
        "nvidia:rtx-4060-ti",
        "nvidia:rtx-4070",
        "nvidia:rtx-4070-super",
        "nvidia:rtx-4070-ti",
        "nvidia:rtx-4070-ti-super",
        "nvidia:rtx-4080",
        "nvidia:rtx-4080-super",
        "nvidia:rtx-4090",
        "nvidia:rtx-5060",
        "nvidia:rtx-5060-ti",
        "nvidia:rtx-5070",
        "nvidia:rtx-5070-ti",
        "nvidia:rtx-5080",
        "nvidia:rtx-5090",
        "amd:rx-6700-xt",
        "amd:rx-6750-xt",
        "amd:rx-6800",
        "amd:rx-6800-xt",
        "amd:rx-6900-xt",
        "amd:rx-6950-xt",
        "amd:rx-7800-xt",
        "amd:rx-7900-gre",
        "amd:rx-7900-xt",
        "amd:rx-7900-xtx",
        "amd:rx-9070-xt",
    ];
    STARK.contains(&key) || matches!(key, "amd:rx-7700-xt" | "amd:rx-9070" | "amd:rx-9060-xt" | "amd:rx-5700-xt" | "intel:arc-a770" | "intel:arc-b580")
}

/// GPU-Hersteller aus dem Schlüssel: "NVIDIA", "AMD" oder "Intel"
pub fn hersteller(key: &str) -> Option<&'static str> {
    match key.split(':').next()? {
        "nvidia" => Some("NVIDIA"),
        "amd" => Some("AMD"),
        "intel" => Some("Intel"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bekannte_karten() {
        let d = daten("nvidia:gtx-1080-ti").unwrap();
        assert_eq!((d.vram, d.speichertyp, d.anschluss), (&[11][..], "GDDR5X", "PCI Express 3.0 x16"));
        assert_eq!(daten("nvidia:rtx-3060@12gb").unwrap().vram[0], 12);
        assert_eq!(daten("amd:rx-7900-xtx").unwrap().vram, &[24]);
        assert!(daten("nvidia:gtx-480").is_none());
        assert_eq!(hersteller("amd:rx-6800"), Some("AMD"));
        assert!(stark("nvidia:gtx-1080-ti") && stark("nvidia:rtx-3060-ti") && stark("amd:rx-7700-xt"));
        assert!(!stark("nvidia:gt-710") && !stark("nvidia:gtx-1650") && !stark("amd:rx-6600") && !stark("nvidia:rtx-3060"));
    }
}
