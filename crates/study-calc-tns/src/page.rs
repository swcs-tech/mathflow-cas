//! A problem page: the `ProblemN.xml` entry a document carries.
//!
//! A page is kept in **one of two states**, and the distinction is the whole point
//! of this module:
//!
//! - **Authored** ([`Page::authored`]) — the wrapper elements the software's own
//!   file has (`prob`, `sym`, `card`, `isDummyCard`, `flag`, `wdgt`) and no rows. A
//!   new document starts with one of these.
//! - **Preserved** ([`Page::preserved`]) — the page's **stored bytes**, exactly as
//!   they came out of the file. Saving re-deflates and re-encrypts those bytes
//!   untouched, so a document that was opened keeps every entry it had.
//!
//! Why a page is never authored *with* rows: the card body is a **binary**
//! structure — a widget tree in `sp:auth` and value payloads in `sp:entr`/`sp:exct`
//! — and neither has been decoded. Measured on `session1.tns`: the early rows hold
//! plain text (`8^(1/3)`) and later ones hold bytes such as `mRow\xfa2\xca…`, with a
//! literal `<` inside them, so they are not `TIXC` text and a text encoder cannot
//! write them (`docs/spec/tns-format.md`, *the card body is binary*). Inventing them
//! would put a document on disk that the software renders as garbage. Preserving the
//! stored bytes is the only lossless option, and it is what stops a save from eating
//! a user's work.

use crate::tixc::BANNER;

/// The wrapper a `Problem1.xml` needs, with no rows.
///
/// The measured sample's own header, minus the parts that are the software's build
/// stamp rather than the document's content: `pbname` is empty and `isDummyCard` is
/// `0`, because the page is a real one.
const PAGE_HEAD: &str = concat!(
    r#"<prob xmlns="urn:TI.P" ver="1.0" pbname="">"#,
    r#"<sym></sym>"#,
    r#"<card clay="0" h1="0" h2="0" w1="0" w2="0">"#,
    r#"<isDummyCard>0</isDummyCard>"#,
    r#"<flag>0</flag>"#,
    r#"<wdgt xmlns:sp="urn:TI.S" type="TI.S" ver="1.0">"#,
    r#"<sp:value>0</sp:value>"#,
);

/// The closing elements that match [`PAGE_HEAD`].
const PAGE_TAIL: &str = "</wdgt></card></prob>";

/// A problem page, authored or preserved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// A page we wrote: the software's wrapper, no rows.
    #[default]
    Authored,
    /// A page read from a file, kept as the **stored** bytes it had.
    ///
    /// "Stored" means after `TIXC` abbreviation and before deflate: what
    /// [`crate::document::build_payload`] would have produced from the text. Writing
    /// it re-deflates these bytes rather than re-encoding text, because re-encoding
    /// is what corrupts the binary entry bodies.
    Preserved(Vec<u8>),
}

impl Page {
    /// A page with no rows, for a new document.
    #[must_use]
    pub fn authored() -> Self {
        Page::Authored
    }

    /// A page that keeps the stored bytes it was read with.
    #[must_use]
    pub fn preserved(stored: Vec<u8>) -> Self {
        Page::Preserved(stored)
    }

    /// The stored bytes to write for this page.
    ///
    /// An authored page is encoded here — the one place text becomes `TIXC`, which
    /// is safe because we wrote the text and it holds no binary bodies.
    #[must_use]
    pub fn stored(&self) -> Vec<u8> {
        match self {
            Page::Authored => {
                let mut text = Vec::with_capacity(256);
                text.extend_from_slice(BANNER);
                text.extend_from_slice(PAGE_HEAD.as_bytes());
                text.extend_from_slice(PAGE_TAIL.as_bytes());
                crate::tixc::compress(&text)
            }
            Page::Preserved(stored) => stored.clone(),
        }
    }

    /// Whether this is a page we wrote, rather than one read from a file.
    ///
    /// Deliberately *not* `is_empty`: a preserved page's stored bytes are the
    /// binary bodies this crate does not decode, so "has no entries" is not a
    /// question it can answer. What it can answer is where the page came from, and
    /// that is what decides how it is written.
    #[must_use]
    pub fn is_authored(&self) -> bool {
        matches!(self, Page::Authored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The stored bytes of the reference page, and its expanded text.
    fn measured() -> (Vec<u8>, Vec<u8>) {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[1].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let stored = crate::document::inflate(&plain).expect("inflates");
        let text = crate::expand_tixc(&stored).0;
        (stored, text)
    }

    #[test]
    fn an_authored_page_has_the_software_wrapper() {
        let stored = Page::authored().stored();
        let (text, expansion) = crate::expand_tixc(&stored);
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(expansion.is_clean(), "{expansion:?}");
        assert!(text.starts_with("TIXC0100-1.0?><prob"), "{text}");
        for part in [
            "<sym>",
            "<card ",
            "<isDummyCard>0</isDummyCard>",
            "<flag>0</flag>",
            "<wdgt ",
            "</wdgt></card></prob>",
        ] {
            assert!(text.contains(part), "{part} is missing");
        }
        assert!(
            !text.contains("<sp:erow>"),
            "an authored page has no entries"
        );
    }

    /// The property that makes a save safe: what a page was read with is what it is
    /// written with, byte for byte — including the binary entry bodies this crate
    /// does not model.
    #[test]
    fn a_preserved_page_is_written_back_byte_for_byte() {
        let (stored, _) = measured();
        let page = Page::preserved(stored.clone());
        assert_eq!(page.stored(), stored);
        assert!(!page.is_authored());
    }

    /// And the preserved bytes still expand to the same text, so a document we
    /// re-save is the document that was opened.
    #[test]
    fn a_preserved_page_expands_to_what_it_was_read_from() {
        let (stored, text) = measured();
        let again = crate::expand_tixc(&Page::preserved(stored).stored()).0;
        assert_eq!(again, text);
    }

    #[test]
    fn a_page_knows_where_it_came_from() {
        assert!(Page::authored().is_authored());
        assert!(!Page::preserved(vec![1, 2, 3]).is_authored());
    }
}
