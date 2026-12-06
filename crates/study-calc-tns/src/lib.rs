//! The container a TI-Nspire document is stored in.
//!
//! A `.tns` file is a ZIP with three local quirks, all measured against a
//! document saved by the Student Software 5.4 (see `docs/spec/tns-format.md`):
//!
//! 1. The first local header's `PK\x03\x04` is replaced by a ten-byte header:
//!    `*TIM` (u32), `LP` (u16), then the four ASCII digits of the format
//!    version (`0601`). The rest of that first header follows as usual.
//! 2. `method 13` means "encrypted". The header's CRC is **not** the CRC of the
//!    stored bytes (measured: `0x42e67477` in the header against `0x9D26A53D` of
//!    the bytes themselves), and what it does cover is still open — see
//!    `docs/spec/tns-format.md`.
//! 3. There is no end-of-central-directory record; the file simply ends after the
//!    central directory, whose entries point back at the local headers.
//!
//! Reading the container is independent of decrypting a payload, and it is the
//! half a writer has to reproduce first.
//!
//! What a caller does with one entry:
//!
//! ```
//! use study_calc_tns::{decrypt_body, decrypt_header, expand_tixc, read};
//!
//! let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/oracle/tns/session1.tns");
//! let document = std::fs::read(path).expect("sample");
//! let tns = read(&document).expect("a .tns document");
//! let payload = tns.entries[0].bytes(&document);
//! let header = decrypt_header(payload).expect("a key header");
//! let compressed = decrypt_body(payload, &header).expect("a decryptable body");
//! // `compressed` is still raw deflate; the caller inflates it, then expands tags.
//! let _ = (compressed, expand_tixc);
//! ```

#![deny(missing_docs)]

pub mod doc;
pub mod document;
pub mod graph;
pub mod page;
pub mod payload;
pub mod session;
pub mod text;
pub mod tixc;
pub mod write;

pub use doc::{DocumentSettings, DocumentXml};
pub use document::{
    build_payload, build_payload_from_stored, deflate, inflate, write_document, Document, Recorded,
};
pub use graph::GraphPane;
pub use page::{AuthoredPage, EntryRow, Page, PaneApp};
pub use payload::{
    body_keys, decrypt_body, decrypt_header, encrypt_body, encrypt_header, encrypt_payload,
    KeyHeader, HEADER_LENGTH, IDENTIFIER, MASTER_KEYS,
};
pub use session::{Session, SessionError};
pub use text::{decode as decode_text, encode as encode_text, TextError};
pub use tixc::{compress as tixc_compress, expand as expand_tixc, Expansion, BANNER};
pub use write::{expected_length, write, WriteEntry};

use std::ops::Range;

/// What went wrong while reading a container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TnsError {
    /// The file does not open with `*TIM`.
    NotATnsDocument,
    /// The header chain ran past the end of the file.
    Truncated {
        /// The byte offset the reader needed and could not find.
        at: usize,
    },
    /// A name that is not ASCII, or a field that cannot be an offset.
    Malformed(String),
}

impl std::fmt::Display for TnsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TnsError::NotATnsDocument => f.write_str("not a .tns document: missing *TIM header"),
            TnsError::Truncated { at } => write!(f, "truncated .tns document at byte {at}"),
            TnsError::Malformed(what) => write!(f, "malformed .tns document: {what}"),
        }
    }
}

impl std::error::Error for TnsError {}

/// The four digits of the format version, as the header spells them.
pub const MAGIC_LENGTH: usize = 10;

/// One file inside the container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The name as stored: `Document.xml`, `Problem1.xml`, …
    pub name: String,
    /// The ZIP method. `13` is the Nspire's own "encrypted" marker, `8` is
    /// deflate and `0` is stored.
    pub method: u16,
    /// The CRC the header carries. For method 13 it is neither the stored bytes'
    /// nor anything this crate can compute yet: see the format doc.
    pub crc32: u32,
    /// Where the stored bytes are in the file.
    pub stored: Range<usize>,
    /// The size the header claims the payload has once uncompressed.
    pub uncompressed_size: u32,
}

impl Entry {
    /// The stored bytes, as a slice of the document.
    #[must_use]
    pub fn bytes<'a>(&self, document: &'a [u8]) -> &'a [u8] {
        &document[self.stored.clone()]
    }
}

/// A parsed container: its format version and its entries, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tns {
    /// The version the header spells, e.g. `0x0601`.
    pub version: u16,
    /// The entries, in the order the file stores them.
    pub entries: Vec<Entry>,
    /// Where the central directory starts.
    pub central_directory: usize,
}

/// Reads a container's header chain.
///
/// # Errors
///
/// Returns [`TnsError`] when the magic is missing, a header is cut short, or a
/// name is not ASCII.
pub fn read(document: &[u8]) -> Result<Tns, TnsError> {
    if document.len() < MAGIC_LENGTH || &document[..4] != b"*TIM" || &document[4..6] != b"LP" {
        return Err(TnsError::NotATnsDocument);
    }
    let digits = &document[6..MAGIC_LENGTH];
    let version = u16::from_str_radix(
        std::str::from_utf8(digits).map_err(|_| TnsError::Malformed("version".into()))?,
        16,
    )
    .map_err(|_| TnsError::Malformed("version".into()))?;

    let mut entries = Vec::new();
    let mut position = MAGIC_LENGTH;
    let mut first = true;
    loop {
        let signature = document
            .get(position..position + 4)
            .ok_or(TnsError::Truncated { at: position })?;
        match signature {
            // The central directory: every entry has been read.
            b"PK\x01\x02" => {
                return Ok(Tns {
                    version,
                    entries,
                    central_directory: position,
                })
            }
            b"PK\x03\x04" => position += 4,
            // The first header carries the `*TIM` magic where its signature
            // would be, so it starts immediately after the ten-byte header.
            _ if first => {}
            _ => {
                return Err(TnsError::Malformed(format!(
                    "unexpected signature at byte {position}"
                )))
            }
        }
        first = false;
        let header = document
            .get(position..position + 26)
            .ok_or(TnsError::Truncated { at: position })?;
        let method = u16::from_le_bytes([header[4], header[5]]);
        let crc32 = u32::from_le_bytes([header[10], header[11], header[12], header[13]]);
        let stored_size =
            u32::from_le_bytes([header[14], header[15], header[16], header[17]]) as usize;
        let uncompressed_size =
            u32::from_le_bytes([header[18], header[19], header[20], header[21]]);
        let name_length = u16::from_le_bytes([header[22], header[23]]) as usize;
        let extra_length = u16::from_le_bytes([header[24], header[25]]) as usize;

        let name_start = position + 26;
        let name_end = name_start + name_length;
        let name = document
            .get(name_start..name_end)
            .ok_or(TnsError::Truncated { at: name_start })?;
        let name = String::from_utf8(name.to_vec())
            .map_err(|_| TnsError::Malformed("a name that is not UTF-8".into()))?;

        let data_start = name_end + extra_length;
        let data_end = data_start + stored_size;
        if data_end > document.len() {
            return Err(TnsError::Truncated { at: data_start });
        }
        entries.push(Entry {
            name,
            method,
            crc32,
            stored: data_start..data_end,
            uncompressed_size,
        });
        position = data_end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Calculator document, typed into the Student Software 5.4 and saved by it.
    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    #[test]
    fn the_sample_container_reads_into_two_entries() {
        let tns = read(SAMPLE).expect("reads");
        assert_eq!(tns.version, 0x0601);
        let names: Vec<&str> = tns.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Document.xml", "Problem1.xml"]);
        // Measured: the first payload starts right after the ten-byte magic and
        // its twelve-byte name, and each entry's bytes end where the next header
        // begins.
        assert_eq!(tns.entries[0].stored, 48..565);
        assert_eq!(tns.entries[1].stored, 607..2089);
        assert_eq!(tns.central_directory, 2089);
        assert_eq!(SAMPLE.len(), 2227);
        assert_eq!(tns.entries[0].method, 13);
        assert_eq!(tns.entries[1].uncompressed_size, 12_339);
    }

    #[test]
    fn the_header_crc_is_not_the_stored_bytes_crc() {
        // A writer cannot copy the obvious rule: pin both numbers so a change in
        // either the parser or the belief about the CRC is visible.
        let tns = read(SAMPLE).expect("reads");
        let entry = &tns.entries[0];
        assert_eq!(entry.crc32, 0x42e6_7477);
        assert_eq!(crc32fast::hash(entry.bytes(SAMPLE)), 0x9d26_a53d);
        assert_ne!(crc32fast::hash(entry.bytes(SAMPLE)), entry.crc32);
    }

    /// Two saves of the *same* document, one second apart.
    const SAME_A: &[u8] = include_bytes!("../../../fixtures/oracle/tns/same-content-a.tns");
    const SAME_B: &[u8] = include_bytes!("../../../fixtures/oracle/tns/same-content-b.tns");

    #[test]
    fn the_payload_is_randomised_per_save_and_the_crc_proves_it() {
        // The discovery that shapes the format doc: `Document.xml` is byte-for-byte
        // the same *plaintext* in both saves — its header CRC, stored size and
        // uncompressed size all agree — yet the stored bytes differ from the ninth
        // byte on. So the CRC is the plaintext's (a CRC32 collision is not at issue),
        // and the obfuscation is reseeded on every save.
        let a = &read(SAME_A).expect("reads").entries[0];
        let b = &read(SAME_B).expect("reads").entries[0];
        assert_eq!(a.name, "Document.xml");
        assert_eq!(a.crc32, b.crc32, "same plaintext, so the same CRC");
        assert_eq!(a.uncompressed_size, b.uncompressed_size);
        assert_eq!(a.stored.len(), b.stored.len());
        let (left, right) = (a.bytes(SAME_A), b.bytes(SAME_B));
        assert_ne!(left, right, "yet the stored bytes differ");
        // The first eight bytes are a fixed prefix; everything after is reseeded.
        assert_eq!(left[..8], right[..8]);
        assert_ne!(left[8..], right[8..]);
        assert_eq!(
            &left[..8],
            &[0x0f, 0xce, 0xd8, 0xd2, 0x81, 0x06, 0x86, 0x5b]
        );
    }

    #[test]
    fn a_file_that_is_not_a_document_is_refused() {
        assert_eq!(
            read(b"not a document at all"),
            Err(TnsError::NotATnsDocument)
        );
        assert_eq!(read(b""), Err(TnsError::NotATnsDocument));
    }

    #[test]
    fn a_truncated_document_says_where_it_stopped() {
        let cut = read(&SAMPLE[..40]);
        assert!(matches!(cut, Err(TnsError::Truncated { .. })), "{cut:?}");
        let cut = read(&SAMPLE[..SAMPLE.len() - 200]);
        assert!(matches!(cut, Err(TnsError::Truncated { .. })), "{cut:?}");
    }
}
