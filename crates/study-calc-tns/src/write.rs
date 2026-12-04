//! Writing a `.tns` container.
//!
//! The layout is the reader's, backwards: the ten-byte `*TIM` + `LP` + version
//! header, then one local header per entry (the first without its `PK\x03\x04`,
//! because the magic stands in its place), then the central directory, then
//! nothing — the measured files have **no** end-of-central-directory record.
//!
//! What this module does not decide is what goes *inside* an entry. The caller
//! passes the bytes it wants stored and the sizes it wants recorded, which keeps
//! the container question separate from the payload question — and the payload
//! question still has one open piece (what the CRC and uncompressed size cover).

/// One file to store.
#[derive(Clone, Debug)]
pub struct WriteEntry {
    /// The name as stored: `Document.xml`, `Problem1.xml`, …
    pub name: String,
    /// The ZIP method: `13` is the Nspire's encrypted marker, `8` deflate, `0`
    /// stored.
    pub method: u16,
    /// The CRC to record. See `docs/spec/tns-format.md` — what this *should* cover
    /// is the one open question, so the caller supplies it.
    pub crc32: u32,
    /// The size to record as uncompressed.
    pub uncompressed_size: u32,
    /// The DOS date/time, as one 4-byte field — the Nspire packs it where a ZIP
    /// keeps two 2-byte ones. It is the only field that changes between two saves
    /// of the same document, so a writer has to carry it.
    pub dos_date: u32,
    /// The bytes as stored, already encrypted and deflated if the method says so.
    pub data: Vec<u8>,
}

impl WriteEntry {
    /// An encrypted entry holding `payload`, with the sizes and date the caller
    /// measured.
    #[must_use]
    pub fn encrypted(
        name: &str,
        crc32: u32,
        uncompressed_size: u32,
        dos_date: u32,
        payload: Vec<u8>,
    ) -> Self {
        WriteEntry {
            name: name.to_string(),
            method: 13,
            crc32,
            uncompressed_size,
            dos_date,
            data: payload,
        }
    }
}

/// Builds a `.tns` document out of its entries.
///
/// The version is the four ASCII digits the header carries (`0601` for the
/// format measured). A caller with no entries gets a document with only the
/// magic and an empty central directory, which [`crate::read`] accepts.
#[must_use]
pub fn write(version: u16, entries: &[WriteEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"*TIM");
    out.extend_from_slice(b"LP");
    out.extend_from_slice(format!("{version:04x}").as_bytes());

    // Where each local header started, for the central directory.
    let mut offsets = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        // Measured: the first entry's recorded offset is 0, not 10 — the magic
        // sits in the ten bytes where its signature would be, so the device counts
        // the header as starting there.
        offsets.push(if index == 0 { 0 } else { out.len() });
        // The first header's signature is replaced by the `*TIM` magic above.
        if index > 0 {
            out.extend_from_slice(b"PK\x03\x04");
        }
        out.extend_from_slice(&local_header(entry));
        out.extend_from_slice(entry.name.as_bytes());
        out.extend_from_slice(&entry.data);
    }

    let central_start = out.len();
    for (entry, offset) in entries.iter().zip(offsets.iter()) {
        out.extend_from_slice(&central_header(entry, *offset));
    }
    let central_length: usize = entries.iter().map(central_length).sum();
    // The `TIPD` trailer, measured on all four samples: a 22-byte mini-EOCD.
    out.extend_from_slice(&trailer(entries.len(), central_length, central_start));
    out
}

/// The 22-byte record the file ends with.
///
/// It is not a ZIP end-of-central-directory record (`PK`) and it is not
/// a ZIP64 one; it is TI's own, and it repeats exactly what a reader needs to find
/// the directory. Measured on four documents saved by the software:
/// `TIPD`, a zero word, the entry count twice, the directory's length, its offset,
/// and a zero word.
fn trailer(count: usize, central_length: usize, central_start: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(22);
    out.extend_from_slice(b"TIPD");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(count as u16).to_le_bytes());
    out.extend_from_slice(&(count as u16).to_le_bytes());
    out.extend_from_slice(&(central_length as u32).to_le_bytes());
    out.extend_from_slice(&(central_start as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// The local header's fixed part, without a signature (the caller writes it).
fn local_header(entry: &WriteEntry) -> Vec<u8> {
    let mut header = Vec::with_capacity(26);
    header.extend_from_slice(&20u16.to_le_bytes()); // version needed
    header.extend_from_slice(&0u16.to_le_bytes()); // flags
    header.extend_from_slice(&entry.method.to_le_bytes());
    header.extend_from_slice(&entry.dos_date.to_le_bytes());
    header.extend_from_slice(&entry.crc32.to_le_bytes());
    header.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
    header.extend_from_slice(&entry.uncompressed_size.to_le_bytes());
    header.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes()); // extra length
    header
}

/// The central directory entry, which repeats the local header with its offset.
fn central_header(entry: &WriteEntry, offset: usize) -> Vec<u8> {
    let mut header = Vec::with_capacity(central_length(entry));
    header.extend_from_slice(b"PK\x01\x02");
    header.extend_from_slice(&20u16.to_le_bytes()); // version made by
    header.extend_from_slice(&20u16.to_le_bytes()); // version needed
    header.extend_from_slice(&0u16.to_le_bytes()); // flags
    header.extend_from_slice(&entry.method.to_le_bytes());
    header.extend_from_slice(&entry.dos_date.to_le_bytes());
    header.extend_from_slice(&entry.crc32.to_le_bytes());
    header.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
    header.extend_from_slice(&entry.uncompressed_size.to_le_bytes());
    header.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes()); // extra length
    header.extend_from_slice(&0u16.to_le_bytes()); // comment length
    header.extend_from_slice(&0u16.to_le_bytes()); // disk number
                                                   // Measured: the device writes 1 and 0x20 here, and matching them is what makes
                                                   // a file we build byte-identical to one it saved.
    header.extend_from_slice(&1u16.to_le_bytes()); // internal attributes
    header.extend_from_slice(&0x20u32.to_le_bytes()); // external attributes
    header.extend_from_slice(&(offset as u32).to_le_bytes());
    header.extend_from_slice(entry.name.as_bytes());
    header
}

/// How long one central entry is: 46 fixed bytes plus the name.
fn central_length(entry: &WriteEntry) -> usize {
    46 + entry.name.len()
}

/// The bytes a `.tns` file is expected to weigh, so a caller can check the
/// writer against a real file without parsing one.
#[must_use]
pub fn expected_length(entries: &[WriteEntry]) -> usize {
    let magic = 10;
    let local: usize = entries
        .iter()
        .map(|entry| 26 + entry.name.len() + entry.data.len())
        .sum();
    // Every local header after the first also carries its four-byte signature.
    let signatures = entries.len().saturating_sub(1) * 4;
    let central: usize = entries.iter().map(central_length).sum();
    magic + local + signatures + central + 22
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    fn document_entry() -> WriteEntry {
        WriteEntry::encrypted(
            "Document.xml",
            0x42E6_7477,
            1174,
            0x5D83_AD78,
            vec![0xAB; 64],
        )
    }

    #[test]
    fn a_written_document_reads_back_with_the_same_entries() {
        let entries = vec![document_entry()];
        let bytes = write(0x0601, &entries);
        assert_eq!(bytes.len(), expected_length(&entries));
        let parsed = read(&bytes).expect("our own document reads");
        assert_eq!(parsed.version, 0x0601);
        assert_eq!(parsed.entries.len(), 1);
        let entry = &parsed.entries[0];
        assert_eq!(entry.name, "Document.xml");
        assert_eq!(entry.method, 13);
        assert_eq!(entry.crc32, 0x42E6_7477);
        assert_eq!(entry.uncompressed_size, 1174);
        assert_eq!(entry.bytes(&bytes), &[0xAB; 64]);
        // The reader found the central directory where the writer put it, and the
        // file ends with the 22-byte `TIPD` trailer rather than a ZIP EOCD.
        let central_length = 46 + "Document.xml".len();
        assert_eq!(parsed.central_directory, bytes.len() - central_length - 22);
        assert_eq!(&bytes[bytes.len() - 22..bytes.len() - 18], b"TIPD");
    }

    #[test]
    fn two_entries_keep_their_order_and_payloads() {
        let entries = vec![
            document_entry(),
            WriteEntry::encrypted(
                "Problem1.xml",
                0x390C_E09C,
                12339,
                0x5D83_AD78,
                vec![0xCD; 32],
            ),
        ];
        let bytes = write(0x0601, &entries);
        let parsed = read(&bytes).expect("reads");
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].name, "Document.xml");
        assert_eq!(parsed.entries[1].name, "Problem1.xml");
        assert_eq!(parsed.entries[1].bytes(&bytes), &[0xCD; 32]);
    }

    #[test]
    fn no_end_of_central_directory_record_is_written() {
        let bytes = write(0x0601, &[document_entry()]);
        // The measured files stop after the central directory; a real ZIP would
        // end with `PK\x05\x06`.
        assert!(!bytes.windows(4).any(|window| window == b"PK\x05\x06"));
    }

    #[test]
    fn the_first_local_header_carries_no_signature_of_its_own() {
        let bytes = write(0x0601, &[document_entry()]);
        // Bytes 0..10 are the magic; the local header starts at 10 with `version
        // needed`, so the first `PK\x03\x04` appears only in the central directory.
        assert_eq!(&bytes[10..12], &20u16.to_le_bytes());
        let first_signature = bytes.windows(4).position(|window| window == b"PK\x03\x04");
        assert_eq!(
            first_signature, None,
            "a single entry has no local signature"
        );
    }
}

#[cfg(test)]
mod roundtrip {
    use super::*;
    use crate::{decrypt_body, decrypt_header, encrypt_payload, read};

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The two halves must agree: encrypting a real body and re-decrypting it has
    /// to give the original, and the container around it has to read back.
    #[test]
    fn a_payload_we_encrypt_decrypts_to_what_we_started_with() {
        let parsed = read(SAMPLE).expect("reads");
        for entry in &parsed.entries {
            let payload = entry.bytes(SAMPLE);
            let header = decrypt_header(payload).expect("header");
            let body = decrypt_body(payload, &header).expect("body");

            // Rebuild the payload from the body with the header's own numbers.
            let rebuilt =
                encrypt_payload(header.seed, header.key_material, &body).expect("re-encrypts");
            // The bytes must be identical: XOR is its own inverse, so any change
            // in the header or the keystream shows up here.
            assert_eq!(rebuilt, payload, "{} does not rebuild", entry.name);

            // And the rebuilt payload decrypts back to the same body.
            let again = decrypt_header(&rebuilt).expect("header");
            assert_eq!(decrypt_body(&rebuilt, &again).expect("body"), body);
        }
    }

    /// The whole container, not just the payload: a document built from the real
    /// entries' own stored bytes must read back with the same header fields.
    #[test]
    fn a_document_rebuilt_from_real_entries_reads_back_identically() {
        let parsed = read(SAMPLE).expect("reads");
        let entries: Vec<WriteEntry> = parsed
            .entries
            .iter()
            .map(|entry| WriteEntry {
                name: entry.name.clone(),
                method: entry.method,
                crc32: entry.crc32,
                uncompressed_size: entry.uncompressed_size,
                dos_date: 0,
                data: entry.bytes(SAMPLE).to_vec(),
            })
            .collect();
        let bytes = write(parsed.version, &entries);
        let again = read(&bytes).expect("reads");
        assert_eq!(again.version, parsed.version);
        assert_eq!(again.entries.len(), parsed.entries.len());
        for (original, rebuilt) in parsed.entries.iter().zip(again.entries.iter()) {
            assert_eq!(original.name, rebuilt.name);
            assert_eq!(original.method, rebuilt.method);
            assert_eq!(original.crc32, rebuilt.crc32);
            assert_eq!(original.uncompressed_size, rebuilt.uncompressed_size);
            assert_eq!(original.bytes(SAMPLE), rebuilt.bytes(&bytes));
        }
    }
}

#[cfg(test)]
mod identical {
    use super::*;
    use crate::read;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The decisive test: rebuild the file from the entries the device stored, with
    /// the device's own header fields, and get **the same bytes back**.
    ///
    /// If this passes, the container is solved and the only thing standing between
    /// us and a usable writer is the payload's unknown CRC semantics — not the
    /// container.
    #[test]
    fn a_container_rebuilt_from_ti_entries_is_byte_identical() {
        let parsed = read(SAMPLE).expect("reads");
        let dos_date = u32::from_le_bytes([SAMPLE[16], SAMPLE[17], SAMPLE[18], SAMPLE[19]]);
        let entries: Vec<WriteEntry> = parsed
            .entries
            .iter()
            .map(|entry| WriteEntry {
                name: entry.name.clone(),
                method: entry.method,
                crc32: entry.crc32,
                uncompressed_size: entry.uncompressed_size,
                dos_date,
                data: entry.bytes(SAMPLE).to_vec(),
            })
            .collect();
        let rebuilt = write(parsed.version, &entries);
        assert_eq!(
            rebuilt.len(),
            SAMPLE.len(),
            "length differs: {} against {}",
            rebuilt.len(),
            SAMPLE.len()
        );
        let first_difference = rebuilt.iter().zip(SAMPLE.iter()).position(|(a, b)| a != b);
        assert_eq!(
            first_difference,
            None,
            "the rebuilt container differs from the device's at {:?}",
            first_difference.map(|at| (at, rebuilt.get(at).copied(), SAMPLE.get(at).copied()))
        );
    }
}
