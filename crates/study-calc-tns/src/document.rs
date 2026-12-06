//! Writing a `.tns` document: text in, file out.
//!
//! This is the end-to-end shape the writer needs, and it is deliberately one
//! function per step so each step can be checked on its own:
//!
//! ```text
//! XML text --compress--> TIXC abbreviated --deflate--> body
//!          --encrypt (header + keystream)--> payload --container--> .tns
//! ```
//!
//! [`compress`](crate::tixc::compress) and the container are verified byte-exact
//! against files the software wrote. The one value that is **not** verified is the
//! ZIP `crc32`: TI's documents store a number that matches neither the stored
//! bytes nor the inflated text, and nothing measured so far explains it. So
//! [`write_document`] takes it from the caller and states the uncertainty, rather
//! than inventing a value that looks plausible.

use std::io::Write;

use flate2::{write::DeflateEncoder, Compression};

use crate::payload::{encrypt_payload, KeyHeader};
use crate::tixc::compress;
use crate::write::{write, WriteEntry};

/// Why a document could not be built.
#[derive(Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The deflater refused the buffer, which means the crate is misconfigured.
    Deflate,
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Deflate => f.write_str("the deflater refused the document"),
        }
    }
}

impl std::error::Error for WriteError {}

/// A source of randomness for the per-save seed and key material.
///
/// The device writes a fresh seed and fresh keys every time, which is why the same
/// document saves to different bytes; a writer has to do the same or it will
/// produce documents no other tool expects. Kept as a slice so tests can pass a
/// fixed one and get reproducible output.
pub type Random<'a> = &'a [u8];

/// The body's bytes as the payload holds them: compressed, encrypted, with a
/// header.
///
/// `text` is the XML as it should appear once expanded, **including** the
/// `TIXC0100-1.0?>` banner. Providing the banner separately is pointless — it is
/// part of the text and the format has no notion of it before the fact.
///
/// `random` supplies 25 bytes: 4 for the seed and 21 for the key material.
#[must_use]
pub fn build_payload(text: &[u8], random: Random<'_>) -> Option<Vec<u8>> {
    if random.len() < 25 {
        return None;
    }
    let mut seed_bytes = [0u8; 4];
    seed_bytes.copy_from_slice(&random[..4]);
    let seed = u32::from_le_bytes(seed_bytes);
    let mut key_material = [0u8; 21];
    key_material.copy_from_slice(&random[4..25]);

    let abbreviated = compress(text);
    let deflated = deflate(&abbreviated).ok()?;
    encrypt_payload(seed, key_material, &deflated)
}

/// The body's bytes from **already-abbreviated** (`TIXC`) content.
///
/// [`build_payload`] takes expanded text and runs [`compress`] on it. That is wrong
/// for a problem page: its payloads hold the card's text-token bytes, which the
/// stored-layer text model would re-encode into different bytes. A page read from a
/// file is therefore written from the stored bytes it had, through this function.
#[must_use]
pub fn build_payload_from_stored(stored: &[u8], random: Random<'_>) -> Option<Vec<u8>> {
    if random.len() < 25 {
        return None;
    }
    let mut seed_bytes = [0u8; 4];
    seed_bytes.copy_from_slice(&random[..4]);
    let seed = u32::from_le_bytes(seed_bytes);
    let mut key_material = [0u8; 21];
    key_material.copy_from_slice(&random[4..25]);

    let deflated = deflate(stored).ok()?;
    encrypt_payload(seed, key_material, &deflated)
}

/// Raw deflate, with no zlib wrapper — the window bits the device uses.
pub fn deflate(bytes: &[u8]) -> Result<Vec<u8>, WriteError> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes).map_err(|_| WriteError::Deflate)?;
    encoder.finish().map_err(|_| WriteError::Deflate)
}

/// Raw inflate, the inverse of [`deflate`].
pub fn inflate(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(bytes), &mut out).ok()?;
    Some(out)
}

/// Convenience for the measured-safe header fields: zero CRC and size.
impl Default for Recorded {
    fn default() -> Self {
        Recorded {
            crc32: 0,
            uncompressed_size: 0,
            dos_date: 0,
        }
    }
}

/// One document to write.
#[derive(Clone, Debug)]
pub struct Document {
    /// The text of `Document.xml`, banner included.
    pub document: Vec<u8>,
    /// The text of each `ProblemN.xml`, in order, banner included.
    pub problems: Vec<Vec<u8>>,
}

/// The ZIP fields a document's entries carry.
///
/// **Measured: the reader does not validate them.** A document whose `crc32` and
/// `uncompressed_size` are both zero opens in the Student Software and renders
/// correctly, so a writer may put zero in both. Recording `crc32(stored)` is
/// equally accepted. The fields are required rather than hardcoded because they
/// are still meaningful to other tools, and because what TI records is the number a
/// reader would only recompute by decoding the whole document (its text-token layer
/// included). See `docs/spec/tns-format.md`.
#[derive(Clone, Copy, Debug)]
pub struct Recorded {
    /// The CRC the local header records.
    pub crc32: u32,
    /// The uncompressed size the local header records.
    pub uncompressed_size: u32,
    /// The DOS date: the one field that distinguishes two saves of one document.
    pub dos_date: u32,
}

/// Builds a whole `.tns` document.
///
/// `random` is 25 bytes per entry, taken in order: the device reseeds each entry
/// separately, so a writer that reused one seed for both would produce a file with
/// two payloads that are observably linked.
pub fn write_document(
    document: &Document,
    recorded: &Recorded,
    random: &[u8],
    version: u16,
) -> Option<Vec<u8>> {
    let entries_count = 1 + document.problems.len();
    if random.len() < 25 * entries_count {
        return None;
    }
    let mut entries = Vec::with_capacity(entries_count);
    let mut offset = 0;
    let push = |name: String, text: &[u8], offset: usize| {
        let payload = build_payload(text, &random[offset..offset + 25])?;
        Some(WriteEntry::encrypted(
            &name,
            recorded.crc32,
            recorded.uncompressed_size,
            recorded.dos_date,
            payload,
        ))
    };
    entries.push(push(
        "Document.xml".to_string(),
        &document.document,
        offset,
    )?);
    offset += 25;
    for (index, problem) in document.problems.iter().enumerate() {
        entries.push(push(format!("Problem{}.xml", index + 1), problem, offset)?);
        offset += 25;
    }
    Some(write(version, &entries))
}

/// Reads a header back out of a payload, so a caller can check what it built.
#[must_use]
pub fn header_of(payload: &[u8]) -> Option<KeyHeader> {
    crate::payload::decrypt_header(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The full pipeline against the reference document.
    ///
    /// The payload's **header** must be byte-identical, and its body must decode to
    /// the same 687 abbreviated bytes. The deflated stream itself is not compared
    /// byte for byte: any conforming deflater may choose different block
    /// boundaries, and TI's zlib does. What a reader cares about is what comes out.
    #[test]
    fn a_document_payload_rebuilds_the_reference_content() {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[0].bytes(SAMPLE);
        let header = header_of(payload).expect("header");
        let body = crate::decrypt_body(payload, &header).expect("body");
        let stored = inflate(&body).expect("inflates");
        let (text, _) = crate::expand_tixc(&stored);

        let mut random = [0u8; 25];
        random[..4].copy_from_slice(&header.seed.to_le_bytes());
        random[4..].copy_from_slice(&header.key_material);
        let rebuilt = build_payload(&text, &random).expect("builds");

        // The header is deterministic: same seed, same keys, same bytes.
        assert_eq!(
            &rebuilt[..crate::HEADER_LENGTH],
            &payload[..crate::HEADER_LENGTH],
            "the key header differs"
        );

        // The body decrypts and inflates to the same stored bytes.
        let rebuilt_header = header_of(&rebuilt).expect("header");
        let rebuilt_body = crate::decrypt_body(&rebuilt, &rebuilt_header).expect("body");
        assert_eq!(
            inflate(&rebuilt_body).expect("inflates"),
            stored,
            "the abbreviated form differs"
        );
    }

    #[test]
    fn a_fresh_seed_makes_a_different_file_for_the_same_text() {
        let a = [1u8; 25];
        let b = [2u8; 25];
        let text = b"TIXC0100-1.0?><a></a>";
        assert_ne!(
            build_payload(text, &a).expect("builds"),
            build_payload(text, &b).expect("builds")
        );
    }

    #[test]
    fn a_short_random_source_is_refused_rather_than_padded() {
        assert!(build_payload(b"x", &[0u8; 24]).is_none());
    }
}
