//! A problem page: the `ProblemN.xml` entry a document carries.
//!
//! A page is kept in **one of two states**, and the distinction is the whole point
//! of this module:
//!
//! - **Authored** ([`Page::authored`], [`Page::with_rows`]) — the wrapper the
//!   software's own file has (`prob`, `sym`, `card`, `isDummyCard`, `flag`, `wdgt`,
//!   the widget tree) plus the rows we write. A new document starts with one of
//!   these.
//! - **Preserved** ([`Page::preserved`]) — the page's **stored bytes**, exactly as
//!   they came out of the file. Saving re-deflates and re-encrypts those bytes
//!   untouched, so a document that was opened keeps every entry it had.
//!
//! **Writing rows works because the device trusts them (measured 2026-12-05).** Two
//! probes on the trial: a row whose entry text was rewritten (`8^(1/3)` →
//! `9^(1/3)`) still showed its stored `2`, and a row whose stored value was rewritten
//! (`2` → `3`) still showed its own entry — so the software renders `sp:entr` and
//! `sp:disp` as stored and never re-evaluates on open. A page we build with one row
//! (`1+2` → `3`) opened and showed it.
//!
//! What is *not* decoded is the card's **binary** widget tree: `sp:auth` holds bytes
//! that are not `TIXC` text, so [`SKELETON`] is copied from the measured sample and
//! the rows are appended as text (`docs/spec/tns-format.md`).

use crate::tixc::BANNER;

/// The wrapper a page starts with: everything up to the widget tree, which is binary.
///
/// Measured: the sample's `prob`/`card` elements carry binary attribute bytes too, so
/// the whole span up to `</sp:auth>` is copied rather than rebuilt.
const SKELETON: &[u8] = include_bytes!("../../../fixtures/oracle/tns/card-skeleton.bin");

/// One entry row: what was typed, and what the device shows for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    /// The entry line's text, as typed.
    pub input: String,
    /// The answer as the device prints it, or the quoted error message.
    pub output: String,
}

/// The closing elements that follow the rows.
const PAGE_TAIL: &str = "</wdgt></card></prob>";

/// A problem page, authored or preserved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// A page we wrote: the software's wrapper and the rows we were given.
    Authored(Vec<EntryRow>),
    /// A page read from a file, kept as the **stored** bytes it had.
    ///
    /// "Stored" means after `TIXC` abbreviation and before deflate: what
    /// [`crate::document::build_payload`] would have produced from the text. Writing
    /// it re-deflates these bytes rather than re-encoding text, because re-encoding
    /// is what corrupts the binary entry bodies.
    Preserved(Vec<u8>),
}

impl Default for Page {
    fn default() -> Self {
        Page::authored()
    }
}

impl Page {
    /// A page with no rows, for a new document.
    #[must_use]
    pub fn authored() -> Self {
        Page::Authored(Vec::new())
    }

    /// A page carrying these rows, written as text beside the sample's widget tree.
    #[must_use]
    pub fn with_rows(rows: Vec<EntryRow>) -> Self {
        Page::Authored(rows)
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
            Page::Authored(rows) => {
                let mut text = Vec::with_capacity(256 + rows.len() * 160);
                text.extend_from_slice(BANNER);
                text.extend_from_slice(SKELETON);
                for row in rows {
                    write_row(&mut text, row);
                }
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
        matches!(self, Page::Authored(_))
    }

    /// The rows this page carries, for a caller that wants to round-trip them.
    #[must_use]
    pub fn rows(&self) -> &[EntryRow] {
        match self {
            Page::Authored(rows) => rows,
            Page::Preserved(_) => &[],
        }
    }
}

/// Appends one `<sp:erow>`, the shape the device writes: the entry, its exact form,
/// the result element with the value it shows, and the context the row was entered
/// in.
///
/// The `ctxt` attributes are the sample's (`ang="1" cplx="1" comp="1"`), not the
/// document's live settings — measured, and enough for the software to render the
/// row. `exct` is written as the entry's text, which is what the sample does for
/// every row whose value is text.
fn write_row(out: &mut Vec<u8>, row: &EntryRow) {
    out.extend_from_slice(b"<sp:erow><sp:entr>");
    escape(out, &row.input);
    out.extend_from_slice(b"</sp:entr><sp:exct>");
    escape(out, &row.input);
    out.extend_from_slice(b"</sp:exct><sp:rslt><sp:warn2>{}</sp:warn2><sp:disp>");
    escape(out, &row.output);
    out.extend_from_slice(b"</sp:disp><sp:full>");
    escape(out, &row.output);
    out.extend_from_slice(b"</sp:full></sp:rslt><sp:ctxt ang=\"1\" cplx=\"1\" comp=\"1\"/></sp:erow>");
}

/// The characters XML cannot hold raw, and everything outside ASCII.
///
/// Measured 2026-12-05: the card's text holds **no** byte above `0x7F` — the device
/// writes a surd or `π` as a binary payload, never as UTF-8 — and a row whose value
/// carried `√2` as UTF-8 made the software refuse the whole document ("an error was
/// found in the format of this document"). So a non-ASCII answer is written as a
/// numeric character reference, which keeps the bytes ASCII and leaves the glyph to
/// the XML parser.
fn escape(out: &mut Vec<u8>, text: &str) {
    for glyph in text.chars() {
        match glyph {
            '&' => out.extend_from_slice(b"&amp;"),
            '<' => out.extend_from_slice(b"&lt;"),
            '>' => out.extend_from_slice(b"&gt;"),
            '"' => out.extend_from_slice(b"&quot;"),
            '\'' => out.extend_from_slice(b"&apos;"),
            other if other.is_ascii() => out.push(other as u8),
            other => out.extend_from_slice(format!("&#{};", other as u32).as_bytes()),
        }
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

    /// The skeleton is the measured sample's own head, minus the banner: this is
    /// where the widget tree comes from, and it fails if the file is regenerated from
    /// something else.
    #[test]
    fn the_skeleton_is_the_samples_own_head() {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[1].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut stored = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::DeflateDecoder::new(&plain[..]),
            &mut stored,
        )
        .expect("inflates");
        let (xml, _) = crate::expand_tixc(&stored);
        let end = xml
            .windows(b"</sp:auth>".len())
            .position(|window| window == b"</sp:auth>")
            .expect("the sample has a widget tree")
            + b"</sp:auth>".len();
        assert_eq!(SKELETON, &xml[crate::BANNER.len()..end]);
    }

    /// A page we author carries the rows we give it, in the shape the device writes:
    /// the entry, its exact form, and the value it shows.
    #[test]
    fn an_authored_page_keeps_its_rows() {
        let page = Page::with_rows(vec![
            EntryRow {
                input: "1+2".to_string(),
                output: "3".to_string(),
            },
            EntryRow {
                input: "sqrt(2)".to_string(),
                output: "1.41421".to_string(),
            },
        ]);
        assert_eq!(page.rows().len(), 2);
        let (text, expansion) = crate::expand_tixc(&page.stored());
        assert!(expansion.is_clean(), "{expansion:?}");
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(
            text.contains("<sp:erow><sp:entr>1+2</sp:entr><sp:exct>1+2</sp:exct>"),
            "{text}"
        );
        assert!(text.contains("<sp:disp>3</sp:disp><sp:full>3</sp:full>"), "{text}");
        assert!(text.contains("<sp:entr>sqrt(2)</sp:entr>"), "{text}");
        assert!(text.ends_with("</sp:erow></wdgt></card></prob>"), "{text}");
    }

    /// An entry is XML, so a character the markup owns is escaped.
    #[test]
    fn a_row_escapes_what_the_markup_owns() {
        let page = Page::with_rows(vec![EntryRow {
            input: "1<2&3".to_string(),
            output: "\"Error: nope\"".to_string(),
        }]);
        let (text, _) = crate::expand_tixc(&page.stored());
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(text.contains("<sp:entr>1&lt;2&amp;3</sp:entr>"), "{text}");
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
