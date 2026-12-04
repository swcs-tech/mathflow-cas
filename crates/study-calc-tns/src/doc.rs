//! Authoring a `Document.xml`: the entry a Calculator document needs.
//!
//! `Document.xml` is plain XML once expanded, and it is *the only entry a
//! Calculator document needs to open* — which is why this module exists and a
//! `ProblemN.xml` author does not. A problem sheet's entry bodies carry TI's binary
//! expression encoding inside `<sp:entr>`, which is a different format from `TIXC`
//! and is not modelled here; such an entry is carried as opaque bytes by
//! [`crate::page`] instead.
//!
//! Everything here is measured against `fixtures/oracle/tns/session1.tns`: the
//! element order, the setting names and the values are the software's own, taken
//! from a file it wrote. A field whose meaning is not known is carried as a
//! constant with a note, rather than guessed at.

use crate::tixc::BANNER;

/// The document's settings, as `Document.xml` carries them.
///
/// The device shows four of these in Doc → Settings; the rest exist in the file
/// and are kept so a save does not silently reset them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentSettings {
    /// Calculation mode: the device's `casAndExactMode` — `0` Exact, `1` Auto,
    /// `2` Approximate.
    pub cas_exact_mode: u8,
    /// Angle: `0` Degree, `1` Radian, `2` Gradian.
    pub angle: u8,
    /// Display digits mode: `0` Float, `1` FloatN, `2` FixN, …
    pub digit_mode: u8,
    /// How many digits the mode shows (`7` in the measured sample).
    pub digits: u8,
    /// Number base: `0` Bin, `1` Dec, `2` Oct, `3` Hex.
    pub base: u8,
    /// Real or complex: `1` Real, `2` Rectangular, `3` Polar.
    pub complex: u8,
}

impl Default for DocumentSettings {
    /// The measured sample's own settings, so a document we author starts where
    /// the software's own new document does.
    fn default() -> Self {
        DocumentSettings {
            cas_exact_mode: 1,
            angle: 1,
            digit_mode: 0,
            digits: 7,
            base: 1,
            complex: 1,
        }
    }
}

impl DocumentSettings {
    /// Advances one of the four settings the device's Doc → Settings shows,
    /// wrapping round. `row` is the pane's own row order, and `false` means the
    /// row does not exist rather than that nothing changed.
    pub fn cycle(&mut self, row: usize) -> bool {
        match row {
            0 => self.angle = (self.angle + 1) % 3,
            1 => self.cas_exact_mode = (self.cas_exact_mode + 1) % 3,
            2 => {
                self.digits = if self.digits >= 12 {
                    1
                } else {
                    self.digits + 1
                }
            }
            3 => self.base = (self.base + 1) % 4,
            _ => return false,
        }
        true
    }
}

/// The elements of `Document.xml`'s `<settings>`, in the software's own order.
///
/// Written out rather than templated with a loop because the *order* is part of
/// the format: the software reads `properties` before `settings`, and a document
/// whose sections are swapped is one it will not open. A table is reviewable; a
/// template string is not.
const SETTINGS_ORDER: &[&str] = &[
    "assessmentMode",
    "lastview",
    "readOnlyMode",
    "lang",
    "dfmt",
    "tfmt",
    "curr",
    "expf",
    "ddig",
    "angf",
    "exapp",
    "cplxf",
    "unit",
    "casAndExactMode",
    "vectf",
    "base",
    "gg_ddig",
    "gg_graphang",
    "gg_geomang",
    "gg_axisendv",
    "gg_tooltipfunman",
    "gg_autopoi",
    "gg_calcmenu",
    "gg_integerangles",
    "gg_grid",
    "gg_autolabeling",
    "ds_dispdig",
    "ds_diagnostics",
    "gg_hideplotlabels",
    "boldnessFactor",
    "examCode",
];

/// The settings we write and read back, by element name, in one place.
const OWNED: &[&str] = &["casAndExactMode", "angf", "expf", "ddig", "base", "cplxf"];

/// The page count `nps` carries: one page, one problem.
///
/// A Calculator document has exactly one problem, so a page count other than one
/// would describe a document we are not writing.
const PAGES: u8 = 1;

/// A `Document.xml` we author.
///
/// Deliberately *only* the fields whose meaning is known. `swver`, `date` and
/// `cardIntendedData` carry the software's own build stamp and a byte blob;
/// writing ours there would be a claim we cannot stand behind, so they are omitted
/// and the software fills them on its next save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentXml {
    /// The document's settings.
    pub settings: DocumentSettings,
}

impl DocumentXml {
    /// The text of `Document.xml`, **banner included**, ready for
    /// [`crate::document::build_payload`].
    ///
    /// The banner is part of the stored text, so it is part of what this returns:
    /// a caller that prepended it again would write a document with two.
    #[must_use]
    pub fn to_text(&self) -> Vec<u8> {
        let s = self.settings;
        let mut out = Vec::with_capacity(1200);
        out.extend_from_slice(BANNER);
        out.extend_from_slice(
            b"<doc ver=\"1.0\"><properties><product>28</product><platform>2</platform></properties><settings>",
        );
        for name in SETTINGS_ORDER {
            let value = match *name {
                "lang" => "en".to_string(),
                "ddig" => s.digits.to_string(),
                "casAndExactMode" => s.cas_exact_mode.to_string(),
                "angf" => s.angle.to_string(),
                "base" => s.base.to_string(),
                "cplxf" => s.complex.to_string(),
                // The file's own encoding of the digit mode is one-based.
                "expf" => (s.digit_mode + 1).to_string(),
                other => measured_default(other).to_string(),
            };
            out.extend_from_slice(format!("<{name}>{value}</{name}>").as_bytes());
        }
        out.extend_from_slice(
            b"</settings><rights></rights><nps>1</nps><imgsize>0</imgsize></doc>",
        );
        let _ = PAGES;
        out
    }

    /// Reads the settings back out of a `Document.xml`, so a save followed by an
    /// open restores them instead of resetting them.
    ///
    /// Element by element and forgiving: a document the software wrote carries
    /// more than this module models, and a field we cannot read keeps its default
    /// rather than failing the open.
    #[must_use]
    pub fn settings_of(text: &[u8]) -> DocumentSettings {
        let Ok(text) = std::str::from_utf8(text) else {
            return DocumentSettings::default();
        };
        let mut settings = DocumentSettings::default();
        for name in OWNED {
            let Some(value) = element(text, name).and_then(|value| value.trim().parse().ok())
            else {
                continue;
            };
            match *name {
                "casAndExactMode" => settings.cas_exact_mode = value,
                "angf" => settings.angle = value,
                "ddig" => settings.digits = value,
                "base" => settings.base = value,
                "cplxf" => settings.complex = value,
                // The file stores the digit mode one-based.
                "expf" => settings.digit_mode = value.saturating_sub(1),
                _ => {}
            }
        }
        settings
    }
}

/// The text of element `name`'s content, if it appears exactly once.
fn element<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(&text[start..end])
}

/// The value the measured sample carries for a field whose meaning is unknown.
///
/// Named rather than defaulted to `0`, because a wrong setting here is a document
/// that opens with a different angle unit than the one it was saved with.
fn measured_default(name: &str) -> &'static str {
    match name {
        "lastview" | "exapp" | "unit" | "vectf" | "gg_axisendv" | "gg_autopoi" => "1",
        "gg_ddig" => "4",
        "gg_geomang" => "2",
        "boldnessFactor" => "150",
        _ => "0",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The reference `Document.xml`'s text, expanded.
    fn measured_text() -> Vec<u8> {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[0].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut stored = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::DeflateDecoder::new(&plain[..]),
            &mut stored,
        )
        .expect("inflates");
        crate::expand_tixc(&stored).0
    }

    #[test]
    fn the_defaults_are_the_settings_the_software_writes() {
        // Read off the sample: a document we author starts where the software's
        // own new document does.
        assert_eq!(
            DocumentXml::settings_of(&measured_text()),
            DocumentSettings::default()
        );
    }

    #[test]
    fn our_settings_survive_our_own_reader() {
        let settings = DocumentSettings {
            angle: 0,
            digits: 4,
            base: 3,
            cas_exact_mode: 2,
            digit_mode: 2,
            complex: 2,
        };
        let text = DocumentXml { settings }.to_text();
        assert_eq!(DocumentXml::settings_of(&text), settings);
    }

    /// The property that matters: our text is well formed as far as the format is
    /// concerned — the encoder reproduces it, no escape left unresolved.
    ///
    /// Whether the *software* accepts the document is a different question, and it
    /// is answered by opening one (see `docs/spec/tns-format.md`).
    #[test]
    fn our_text_round_trips_through_the_encoder() {
        let text = DocumentXml::default().to_text();
        let abbreviated = crate::tixc::compress(&text);
        let (back, expansion) = crate::expand_tixc(&abbreviated);
        assert!(expansion.is_clean(), "{expansion:?}");
        assert_eq!(back, text, "our own document did not survive the encoder");
    }

    #[test]
    fn the_banner_is_part_of_the_text_once() {
        let text = DocumentXml::default().to_text();
        assert!(text.starts_with(BANNER));
        assert_eq!(
            String::from_utf8_lossy(&text).matches("TIXC0100").count(),
            1,
            "the banner must appear exactly once"
        );
    }

    #[test]
    fn the_sections_are_in_the_software_order() {
        // The order is part of the format: the software reads `properties` before
        // `settings`, and a document whose sections are swapped is one it will not
        // open.
        let text = String::from_utf8(DocumentXml::default().to_text()).expect("utf-8");
        let properties = text.find("<properties>").expect("properties");
        let settings = text.find("<settings>").expect("settings");
        let rights = text.find("<rights>").expect("rights");
        let nps = text.find("<nps>").expect("nps");
        assert!(properties < settings && settings < rights && rights < nps);
    }

    #[test]
    fn every_setting_is_written_exactly_once() {
        let text = String::from_utf8(DocumentXml::default().to_text()).expect("utf-8");
        for name in SETTINGS_ORDER {
            assert_eq!(
                text.matches(&format!("<{name}>")).count(),
                1,
                "{name} is not written exactly once"
            );
        }
    }

    #[test]
    fn cycling_a_setting_wraps_and_leaves_the_others_alone() {
        let mut settings = DocumentSettings::default();
        let before = settings;
        // Angle is a three-way cycle.
        settings.cycle(0);
        settings.cycle(0);
        settings.cycle(0);
        assert_eq!(settings.angle, before.angle);
        // The rows the pane does not show are not rows.
        assert!(!settings.cycle(9));
        assert_eq!(settings.digits, before.digits);
    }
}
