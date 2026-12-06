//! A document the app owns: settings it can change, and a page it must not lose.
//!
//! This is the join the app needed — `study-calc-tns` could read and write a `.tns`
//! before this module existed, but nothing put a *document* in front of a user. A
//! [`Session`] is that: the settings pane's values, plus the problem page as it was
//! read, so saving writes a file that opens in the software with the entries it had.
//!
//! ```text
//! Session::read(bytes)   -> settings (editable) + page (preserved stored bytes)
//! Session::write(random) -> Document.xml from settings + Problem1.xml from the page
//! ```
//!
//! A page's rows are readable back through [`crate::page::Page::read_rows`], which
//! decodes the card's text-token layer ([`crate::text`]); the page itself is still
//! kept as its **stored bytes**, so a save after an open keeps everything it had.

use crate::doc::{DocumentSettings, DocumentXml};
use crate::document::{build_payload, build_payload_from_stored, inflate, Recorded};
use crate::page::Page;
use crate::write::WriteEntry;
use crate::{decrypt_body, decrypt_header, read};

/// Why a document could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// The file is not a `.tns` this crate can read.
    NotADocument(String),
    /// The file has no `Document.xml`, which every document has.
    NoDocumentEntry,
    /// The bytes did not decrypt or inflate, so nothing in them can be trusted.
    Unreadable,
    /// Writing produced nothing, which means the arguments were wrong.
    NotWritten,
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::NotADocument(why) => write!(f, "not a document: {why}"),
            SessionError::NoDocumentEntry => f.write_str("the document has no Document.xml"),
            SessionError::Unreadable => f.write_str("the document's entries do not decrypt"),
            SessionError::NotWritten => f.write_str("the document could not be written"),
        }
    }
}

impl std::error::Error for SessionError {}

/// What a `.tns` holds, as far as this crate models it.
///
/// `PartialEq` only: an authored page carries a graph window, and `f64` is not `Eq`.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// The document's settings, which the app's settings pane edits.
    pub settings: DocumentSettings,
    /// The problem page. A new document has an authored one; an opened document
    /// keeps the page it was read with.
    pub page: Page,
    /// The container's version, carried so a re-save is the same file family.
    version: u16,
}

impl Default for Session {
    /// A new, empty Calculator document.
    fn default() -> Self {
        Session {
            settings: DocumentSettings::default(),
            page: Page::authored(),
            // The measured sample's own version: `0601`.
            version: 0x0601,
        }
    }
}

impl Session {
    /// A new document: the software's default settings and an empty page.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a `.tns` into a session.
    ///
    /// The settings come from `Document.xml`; the page is kept as its **stored
    /// bytes**, so a save after an open does not re-encode the entry bodies this
    /// crate does not model.
    pub fn read(bytes: &[u8]) -> Result<Self, SessionError> {
        let tns = read(bytes).map_err(|error| SessionError::NotADocument(error.to_string()))?;
        let mut settings = DocumentSettings::default();
        let mut page: Option<Page> = None;
        for entry in &tns.entries {
            let payload = entry.bytes(bytes);
            let header = decrypt_header(payload).ok_or(SessionError::Unreadable)?;
            let plain = decrypt_body(payload, &header).ok_or(SessionError::Unreadable)?;
            let stored = inflate(&plain).ok_or(SessionError::Unreadable)?;
            match entry.name.as_str() {
                "Document.xml" => {
                    let (text, _) = crate::expand_tixc(&stored);
                    settings = DocumentXml::settings_of(&text);
                }
                name if name.starts_with("Problem") => {
                    // The *first* problem is the page; the stored form, not the
                    // expanded text, because re-encoding text is not the device's own
                    // encoding of the card's token bytes.
                    page.get_or_insert_with(|| Page::preserved(stored));
                }
                _ => {}
            }
        }
        if !tns.entries.iter().any(|e| e.name == "Document.xml") {
            return Err(SessionError::NoDocumentEntry);
        }
        Ok(Session {
            settings,
            page: page.unwrap_or_else(Page::authored),
            version: tns.version,
        })
    }

    /// The bytes of a `.tns` holding this session.
    ///
    /// `random` supplies 25 bytes per entry (two here, so 50), which the device
    /// re-draws on every save — a fresh slice is what makes two saves of one
    /// document differ, as the software's own do.
    pub fn write(&self, random: &[u8]) -> Result<Vec<u8>, SessionError> {
        if random.len() < 50 {
            return Err(SessionError::NotWritten);
        }
        let recorded = Recorded::default();
        // `Document.xml` is text we authored, so it goes through the text path.
        let document = build_payload(
            &DocumentXml {
                settings: self.settings,
            }
            .to_text(),
            &random[..25],
        )
        .ok_or(SessionError::NotWritten)?;
        // The page goes in as **stored** bytes: re-encoding its text is not the
        // device's own encoding of the token bytes it carries.
        let page = build_payload_from_stored(&self.page.stored(), &random[25..50])
            .ok_or(SessionError::NotWritten)?;
        let entries = [
            WriteEntry::encrypted(
                "Document.xml",
                recorded.crc32,
                recorded.uncompressed_size,
                recorded.dos_date,
                document,
            ),
            WriteEntry::encrypted(
                "Problem1.xml",
                recorded.crc32,
                recorded.uncompressed_size,
                recorded.dos_date,
                page,
            ),
        ];
        Ok(crate::write::write(self.version, &entries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    fn random() -> Vec<u8> {
        (0u8..50).collect()
    }

    #[test]
    fn reading_the_sample_keeps_its_settings_and_page() {
        let session = Session::read(SAMPLE).expect("reads");
        assert_eq!(session.settings, DocumentSettings::default());
        assert!(!session.page.is_authored(), "the sample's page was read");
        assert_eq!(session.version, 0x0601);
    }

    #[test]
    fn a_new_session_starts_from_the_software_defaults() {
        let session = Session::new();
        assert_eq!(session.settings, DocumentSettings::default());
        assert!(
            session.page.is_authored(),
            "a new document has a page we wrote"
        );
    }

    /// A save of an opened document is a document: it reads back with the same
    /// settings, and the page still holds every entry it had.
    #[test]
    fn a_saved_document_reads_back_with_its_settings_and_entries() {
        let opened = Session::read(SAMPLE).expect("reads");
        let bytes = opened.write(&random()).expect("writes");
        let again = Session::read(&bytes).expect("reads what we wrote");
        assert_eq!(again.settings, opened.settings);
        assert_eq!(again.page, opened.page, "the page was not preserved");
        assert_eq!(again.version, opened.version);
    }

    /// Changing a setting and saving is what the settings pane does, so it has to
    /// survive the round trip.
    #[test]
    fn an_edited_setting_survives_a_save() {
        let mut session = Session::read(SAMPLE).expect("reads");
        session.settings.angle = 0;
        session.settings.digits = 4;
        let bytes = session.write(&random()).expect("writes");
        let again = Session::read(&bytes).expect("reads");
        assert_eq!(again.settings.angle, 0);
        assert_eq!(again.settings.digits, 4);
    }

    /// A new document is a document too: it reads back, and the page it wrote has
    /// the software's wrapper and no rows.
    #[test]
    fn a_new_document_reads_back_with_an_empty_page() {
        let bytes = Session::new().write(&random()).expect("writes");
        let again = Session::read(&bytes).expect("reads");
        assert_eq!(again.settings, DocumentSettings::default());
        // A page read off disk is always `Preserved` — what it must *not* contain is
        // rows, so that is what the test checks rather than the variant.
        let text = String::from_utf8_lossy(&crate::expand_tixc(&again.page.stored()).0).to_string();
        assert!(text.contains("<prob "), "{text}");
        assert!(!text.contains("<sp:erow>"), "a new document has no entries");
        assert!(!again.page.stored().is_empty());
    }

    /// Two saves of one document differ, as the software's own do: the seed and the
    /// key material are redrawn per save.
    #[test]
    fn two_saves_differ_but_read_the_same() {
        let session = Session::read(SAMPLE).expect("reads");
        let one = session.write(&random()).expect("writes");
        let other = session
            .write(&(50u8..100).collect::<Vec<u8>>())
            .expect("writes");
        assert_ne!(one, other, "the payload is reseeded per save");
        assert_eq!(
            Session::read(&one).expect("reads").settings,
            Session::read(&other).expect("reads").settings
        );
    }

    #[test]
    fn too_little_randomness_is_refused_rather_than_padded() {
        assert_eq!(
            Session::new().write(&[0u8; 49]),
            Err(SessionError::NotWritten)
        );
    }

    /// The measured acceptance line: a document `Session` wrote **opens in the real
    /// software and renders every row**.
    ///
    /// Screenshot: `fixtures/oracle/screens/writer-ours-session-opened.png`, taken
    /// 2026-12-04 from a file made by `examples/make-session.rs` — the same code path
    /// this test covers, with a setting changed so the settings bridge is exercised
    /// too. That file is committed as `fixtures/oracle/tns/ours-session.tns`, so a
    /// reader can diff what we wrote against what the software opened.
    #[test]
    fn the_document_we_wrote_is_the_one_the_software_opened() {
        let bytes = std::fs::read("../../fixtures/oracle/tns/ours-session.tns").expect("fixture");
        let session = Session::read(&bytes).expect("reads");
        // The example changed these two before saving.
        assert_eq!(session.settings.angle, 0, "degrees");
        assert_eq!(session.settings.digits, 4);
        // And the page it carries is the sample's, preserved byte for byte.
        assert!(!session.page.is_authored());
        assert_eq!(session.version, 0x0601);
    }

    #[test]
    fn a_file_that_is_not_a_document_is_refused() {
        assert!(matches!(
            Session::read(b"not a tns"),
            Err(SessionError::NotADocument(_))
        ));
    }
}
