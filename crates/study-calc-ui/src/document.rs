//! The app's document: the setting bridge, and save/open.
//!
//! `study-calc-value::Settings` is what the evaluator formats with; the file's
//! `DocumentSettings` is what a `.tns` stores. They are two encodings of the same
//! four rows the device's Doc → Settings shows, so this module is the one place that
//! knows both, and the mapping is exhaustive in both directions — a setting added on
//! one side fails to compile here until it is handled.

use std::path::{Path, PathBuf};

use nsh_core::file_dialog::FileFilter;
use study_calc_tns::{DocumentSettings, Session};
use study_calc_value::{AngleUnit, Base, ComplexFormat, FloatMode, NumberMode, Settings};

/// The filter both dialogs use: a document is a `.tns` and nothing else.
#[must_use]
pub fn filter() -> FileFilter {
    FileFilter::new("TI-Nspire document", ["tns"])
}

/// The file's settings, from the app's.
#[must_use]
pub fn to_document(settings: &Settings) -> DocumentSettings {
    DocumentSettings {
        angle: match settings.angle {
            AngleUnit::Degree => 0,
            AngleUnit::Radian => 1,
            AngleUnit::Gradian => 2,
        },
        cas_exact_mode: match settings.mode {
            NumberMode::Exact => 0,
            NumberMode::Auto => 1,
            NumberMode::Approximate => 2,
        },
        digit_mode: match settings.float {
            FloatMode::Auto => 0,
            FloatMode::Float(_) => 1,
            FloatMode::Fix(_) => 2,
            FloatMode::Sci(_) => 3,
        },
        digits: match settings.float {
            FloatMode::Auto => 7,
            FloatMode::Float(digits) | FloatMode::Fix(digits) | FloatMode::Sci(digits) => digits,
        },
        base: match settings.base {
            Base::Binary => 0,
            Base::Decimal => 1,
            Base::Octal => 2,
            Base::Hex => 3,
        },
        complex: match settings.complex {
            ComplexFormat::Real => 1,
            ComplexFormat::Rectangular => 2,
            ComplexFormat::Polar => 3,
        },
    }
}

/// The app's settings, from the file's.
///
/// Unknown values fall back to the device's default for that field rather than to
/// an arbitrary one: a document from another software version must not make the
/// app print answers in a mode it does not have.
#[must_use]
pub fn from_document(settings: &DocumentSettings) -> Settings {
    Settings {
        angle: match settings.angle {
            0 => AngleUnit::Degree,
            2 => AngleUnit::Gradian,
            _ => AngleUnit::Radian,
        },
        mode: match settings.cas_exact_mode {
            0 => NumberMode::Exact,
            2 => NumberMode::Approximate,
            _ => NumberMode::Auto,
        },
        float: match settings.digit_mode {
            1 => FloatMode::Float(settings.digits),
            2 => FloatMode::Fix(settings.digits),
            3 => FloatMode::Sci(settings.digits),
            _ => FloatMode::Auto,
        },
        base: match settings.base {
            0 => Base::Binary,
            2 => Base::Octal,
            3 => Base::Hex,
            _ => Base::Decimal,
        },
        complex: match settings.complex {
            2 => ComplexFormat::Rectangular,
            3 => ComplexFormat::Polar,
            _ => ComplexFormat::Real,
        },
    }
}

/// An open document: where it came from, and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenDocument {
    /// The path it was opened from or last saved to; `None` until it is saved.
    pub path: Option<PathBuf>,
    /// The document itself.
    pub session: Session,
    /// Whether it has unsaved changes.
    pub changed: bool,
    /// How many of the page's rows were read back when it was opened.
    ///
    /// `0` for a new document. A page we authored is rewritten from the history on
    /// every save; a page **read from a file** is kept as its stored bytes — unless the
    /// history no longer holds the rows it was opened with, which is the one case where
    /// keeping those bytes would drop the user's work.
    pub rows_from_file: usize,
    /// How many of the page's rows could **not** be read back.
    ///
    /// Non-zero means the page holds rows this model cannot see, so re-writing it from
    /// the history would drop them. The save then keeps the file's page and says what
    /// did not go in, rather than losing either the old rows or the new one silently.
    pub rows_unreadable: usize,
}

impl OpenDocument {
    /// A new, unsaved document.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let mut session = Session::new();
        session.settings = to_document(settings);
        OpenDocument {
            path: None,
            session,
            changed: false,
            rows_from_file: 0,
            rows_unreadable: 0,
        }
    }

    /// A document read from `bytes`, at `path`.
    pub fn open(bytes: &[u8], path: Option<PathBuf>) -> Result<Self, study_calc_tns::SessionError> {
        let session = Session::read(bytes)?;
        let (rows, in_page) = session.page.read_rows();
        Ok(OpenDocument {
            path,
            session,
            changed: false,
            rows_from_file: rows.len(),
            rows_unreadable: in_page - rows.len(),
        })
    }

    /// Reads a document from disk.
    ///
    /// The path is in every error, because "not a document" without one leaves the
    /// user looking at an open dialog and no idea which file it was.
    pub fn open_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::open(&bytes, Some(path.to_path_buf()))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Writes the document to `path`, and remembers that it is saved there.
    ///
    /// `random` is 50 bytes for the two entries; the caller supplies it because the
    /// engine has no randomness and must not grow one.
    pub fn save(&mut self, path: &Path, random: &[u8]) -> Result<(), String> {
        let bytes = self
            .session
            .write(random)
            .map_err(|error| error.to_string())?;
        std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        self.path = Some(path.to_path_buf());
        self.changed = false;
        Ok(())
    }

    /// The name a title bar or a save dialog shows.
    #[must_use]
    pub fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    #[test]
    fn the_settings_bridge_is_the_identity_for_every_combination() {
        // Every value of every field, both ways: a mapping that loses one is a
        // document that opens in the wrong mode.
        for angle in [AngleUnit::Degree, AngleUnit::Radian, AngleUnit::Gradian] {
            for mode in [NumberMode::Exact, NumberMode::Auto, NumberMode::Approximate] {
                for float in [
                    FloatMode::Auto,
                    FloatMode::Float(4),
                    FloatMode::Fix(2),
                    FloatMode::Sci(3),
                ] {
                    for base in [Base::Binary, Base::Decimal, Base::Octal, Base::Hex] {
                        for complex in [
                            ComplexFormat::Real,
                            ComplexFormat::Rectangular,
                            ComplexFormat::Polar,
                        ] {
                            let settings = Settings {
                                angle,
                                mode,
                                float,
                                base,
                                complex,
                            };
                            assert_eq!(
                                from_document(&to_document(&settings)),
                                settings,
                                "{settings:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn opening_the_sample_gives_the_software_settings() {
        let document = OpenDocument::open(SAMPLE, None).expect("opens");
        // The trial's own document ships `Float6`-era settings; what matters is that
        // the bridge reads them back rather than resetting to the defaults.
        assert_eq!(
            from_document(&document.session.settings),
            Settings {
                angle: AngleUnit::Radian,
                mode: NumberMode::Auto,
                float: FloatMode::Auto,
                base: Base::Decimal,
                complex: ComplexFormat::Real,
            }
        );
        assert_eq!(document.name(), "Untitled");
    }

    #[test]
    fn a_document_round_trips_through_disk() {
        let dir = std::env::temp_dir().join("study-calc-document-test");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("round-trip.tns");
        let mut document = OpenDocument::open(SAMPLE, None).expect("opens");
        document.session.settings.angle = 0;
        document
            .save(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");
        assert!(!document.changed);

        let opened = OpenDocument::open_file(&path).expect("opens what we wrote");
        assert_eq!(opened.session.settings.angle, 0);
        assert_eq!(opened.session.page, document.session.page);
        assert_eq!(opened.name(), "round-trip.tns");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_document_that_is_not_one_says_so() {
        let dir = std::env::temp_dir().join("study-calc-document-test");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("nonsense.tns");
        std::fs::write(&path, b"not a tns").expect("writes");
        let error = OpenDocument::open_file(&path).expect_err("refuses");
        assert!(error.contains("nonsense.tns"), "{error}");
        std::fs::remove_file(&path).ok();
    }
}
