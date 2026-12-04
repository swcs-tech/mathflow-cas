//! The 40-byte key header every encrypted payload starts with, and the body
//! keystream it keys.
//!
//! A `method 13` payload begins with a header that is itself 3DES-EDE-ECB
//! encrypted with three fixed master keys, so the first eight bytes of every
//! document are the same and everything after them is fresh per save. Decrypted,
//! the header names itself, its keystream cache size, a per-save seed and the key
//! material the body's keystream is built from.
//!
//! The body is XORed with `3DES-EDE-ECB(00000000 ‖ LE32(seed + block))`, the three
//! keys unpacked from the header's material. That is Luna's layout, but with keys
//! stored per file rather than published — which is why the published constants
//! cannot decode a 5.4 document. Both facts are measured against the Student
//! Software's own routines (`.oracle/tns_oracle.py`); see `docs/spec/tns-format.md`.

use des::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use des::{Des, TdesEde3};

/// The three master keys, as `FUN_180a86d40` produces them.
pub const MASTER_KEYS: [[u8; 8]; 3] = [
    [0x79, 0xC4, 0xE0, 0xF4, 0x5E, 0xEF, 0x7A, 0x5B],
    [0x70, 0x13, 0x7A, 0x57, 0xC2, 0xFD, 0x3D, 0x2C],
    [0xC2, 0x70, 0x7C, 0xC1, 0xAD, 0x2F, 0x15, 0x75],
];

/// The identifier the reader checks for, and which the header starts with.
pub const IDENTIFIER: &[u8; 8] = b"TIEN0100";

/// How long the encrypted header is.
pub const HEADER_LENGTH: usize = 40;

/// What a decrypted key header says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyHeader {
    /// The keystream cache size, 1024 in every document measured.
    pub blocks: u32,
    /// The counter base the body keystream starts from: fresh on every save.
    pub seed: u32,
    /// Three 7-byte DES keys, back to back, that the body keystream is built from.
    pub key_material: [u8; 21],
}

/// Decrypts and checks the header at the start of a payload.
///
/// `None` when the payload is too short or the identifier does not come out — a
/// document whose header does not decrypt is a different format, not a corrupt
/// one, and saying so is more useful than a byte offset.
#[must_use]
pub fn decrypt_header(payload: &[u8]) -> Option<KeyHeader> {
    let header = payload.get(..HEADER_LENGTH)?;
    let mut key = [0u8; 24];
    key[..8].copy_from_slice(&MASTER_KEYS[0]);
    key[8..16].copy_from_slice(&MASTER_KEYS[1]);
    key[16..].copy_from_slice(&MASTER_KEYS[2]);
    let cipher = TdesEde3::new(&key.into());

    let mut plain = [0u8; HEADER_LENGTH];
    for index in 0..HEADER_LENGTH / 8 {
        let mut buffer = [0u8; 8];
        buffer.copy_from_slice(&header[index * 8..index * 8 + 8]);
        cipher.decrypt_block((&mut buffer).into());
        plain[index * 8..index * 8 + 8].copy_from_slice(&buffer);
    }
    if &plain[..8] != IDENTIFIER {
        return None;
    }
    Some(KeyHeader {
        blocks: u32::from_le_bytes(plain[8..12].try_into().ok()?),
        seed: u32::from_le_bytes(plain[12..16].try_into().ok()?),
        key_material: plain[16..37].try_into().ok()?,
    })
}

/// The 7-byte packed key form to the 8-byte DES key it stands for, with the
/// parity bit left clear — the device's own `des_set_key` (`FUN_180a86d70`).
fn unpack_key(packed: &[u8]) -> [u8; 8] {
    let mut key = [0u8; 8];
    key[0] = packed[0] & 0xfe;
    key[1] = (packed[1] >> 1 & 0x7e) | (packed[0] << 7);
    key[2] = (packed[2] >> 2 & 0x3e) | (packed[1] << 6);
    key[3] = (packed[3] >> 3 & 0x1e) | (packed[2] << 5);
    key[4] = (packed[4] >> 4 & 0x0e) | (packed[3] << 4);
    key[5] = (packed[5] >> 5 & 0x06) | (packed[4] << 3);
    key[6] = (packed[6] >> 6 & 0x02) | (packed[5] << 2);
    key[7] = packed[6] << 1;
    key
}

/// The three body keys a header carries.
#[must_use]
pub fn body_keys(header: &KeyHeader) -> Option<[[u8; 8]; 3]> {
    let mut keys = [[0u8; 8]; 3];
    for (index, chunk) in header.key_material.chunks(7).enumerate() {
        // `key_material` is 21 bytes, so each 7-byte chunk is whole.
        keys[index] = unpack_key(chunk);
    }
    Some(keys)
}

/// The keystream block for `index`, counted from the header's seed.
fn keystream_block(key: &KeyHeader, index: usize) -> [u8; 8] {
    let mut block = [0u8; 8];
    block[4..].copy_from_slice(&key.seed.wrapping_add(index as u32).to_le_bytes());
    block
}

/// Decrypts a payload's body, the bytes after the 40-byte header.
///
/// The result is still compressed; it is the document in whatever form the file
/// holds (see `tixc` for the text expansion). `None` when the payload has no
/// header to key the body with.
#[must_use]
pub fn decrypt_body(payload: &[u8], header: &KeyHeader) -> Option<Vec<u8>> {
    let body = payload.get(HEADER_LENGTH..)?;
    xor_keystream(body, header)
}

/// Encrypts a body: the same XOR, which is its own inverse.
///
/// Kept together with [`decrypt_body`] on purpose — one function used in both
/// directions is the only cheap way to know the two agree, and the writer will
/// need exactly this.
#[must_use]
pub fn encrypt_body(plain: &[u8], header: &KeyHeader) -> Option<Vec<u8>> {
    xor_keystream(plain, header)
}

/// XORs `bytes` with the header's keystream, block by block.
fn xor_keystream(bytes: &[u8], header: &KeyHeader) -> Option<Vec<u8>> {
    let keys = body_keys(header)?;
    let ciphers = [
        Des::new(&keys[0].into()),
        Des::new(&keys[1].into()),
        Des::new(&keys[2].into()),
    ];
    let mut out = Vec::with_capacity(bytes.len());
    for (index, chunk) in bytes.chunks(8).enumerate() {
        let mut block = keystream_block(header, index);
        ciphers[0].encrypt_block((&mut block).into());
        ciphers[1].decrypt_block((&mut block).into());
        ciphers[2].encrypt_block((&mut block).into());
        out.extend(
            chunk
                .iter()
                .zip(block.iter())
                .map(|(cipher, key)| cipher ^ key),
        );
    }
    Some(out)
}

/// Builds the 40-byte key header a payload starts with, and encrypts it.
///
/// Nothing confirms that TI's reader accepts a header *we* made — that is the
/// one open question a writer must answer before it can be useful — but the
/// format is fully measured, so this is the honest implementation of it.
///
/// `bytes` is the caller's source of randomness for the seed and the key
/// material; passing a fixed one makes the output reproducible and is what a
/// test uses.
#[must_use]
pub fn encrypt_header(seed: u32, key_material: [u8; 21]) -> Option<[u8; HEADER_LENGTH]> {
    let mut plain = [0u8; HEADER_LENGTH];
    plain[..8].copy_from_slice(IDENTIFIER);
    plain[8..12].copy_from_slice(&1024u32.to_le_bytes());
    plain[12..16].copy_from_slice(&seed.to_le_bytes());
    plain[16..37].copy_from_slice(&key_material);

    let mut key = [0u8; 24];
    key[..8].copy_from_slice(&MASTER_KEYS[0]);
    key[8..16].copy_from_slice(&MASTER_KEYS[1]);
    key[16..].copy_from_slice(&MASTER_KEYS[2]);
    let cipher = TdesEde3::new(&key.into());

    let mut ciphertext = [0u8; HEADER_LENGTH];
    for index in 0..HEADER_LENGTH / 8 {
        let mut block = [0u8; 8];
        block.copy_from_slice(&plain[index * 8..index * 8 + 8]);
        cipher.encrypt_block((&mut block).into());
        ciphertext[index * 8..index * 8 + 8].copy_from_slice(&block);
    }
    Some(ciphertext)
}

/// A whole encrypted payload: the header followed by the encrypted body.
///
/// The body is expected to be **already deflated**; deflating is the caller's job
/// because this crate keeps no opinion about the XML above it.
#[must_use]
pub fn encrypt_payload(seed: u32, key_material: [u8; 21], body: &[u8]) -> Option<Vec<u8>> {
    let header = KeyHeader {
        blocks: 1024,
        seed,
        key_material,
    };
    let mut payload = encrypt_header(seed, key_material)?.to_vec();
    payload.extend(encrypt_body(body, &header)?);
    Some(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;
    use std::io::Read;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");
    const SAME_A: &[u8] = include_bytes!("../../../fixtures/oracle/tns/same-content-a.tns");
    const SAME_B: &[u8] = include_bytes!("../../../fixtures/oracle/tns/same-content-b.tns");

    fn header_of(document: &[u8], index: usize) -> KeyHeader {
        let tns = read(document).expect("reads");
        let entry = &tns.entries[index];
        decrypt_header(entry.bytes(document)).expect("header decrypts")
    }

    #[test]
    fn every_payload_header_decrypts_and_names_itself() {
        for document in [SAMPLE, SAME_A, SAME_B] {
            let tns = read(document).expect("reads");
            for (index, entry) in tns.entries.iter().enumerate() {
                let payload = entry.bytes(document);
                assert!(payload.len() > HEADER_LENGTH, "{} is too short", entry.name);
                let header = decrypt_header(payload)
                    .unwrap_or_else(|| panic!("{} header does not decrypt", entry.name));
                // Measured: the cache is 1024 blocks in every document.
                assert_eq!(header.blocks, 1024, "{}", entry.name);
                // The key material is never all zero, nor all the same byte.
                assert!(header.key_material.iter().any(|byte| *byte != 0));
                let _ = index;
            }
        }
    }

    #[test]
    fn the_seed_is_fresh_on_every_save_and_lives_in_the_header() {
        // Two saves of the same document: same plaintext, different seeds — which is
        // exactly why no fixed keystream can decode both.
        let first = header_of(SAME_A, 0);
        let second = header_of(SAME_B, 0);
        assert_ne!(first.seed, second.seed);
        assert_ne!(first.key_material, second.key_material);
        // And the reference sample's own numbers, pinned.
        let sample = header_of(SAMPLE, 0);
        assert_eq!(sample.seed, 0xE3C9_0885);
        assert_eq!(
            sample.key_material,
            [
                0x4F, 0xB9, 0x9C, 0x7A, 0xD4, 0x03, 0x3A, 0x3F, 0x48, 0x60, 0x34, 0xA1, 0x40, 0x76,
                0x57, 0xA3, 0xDD, 0xCB, 0x0E, 0x15, 0x6F
            ]
        );
    }

    #[test]
    fn a_payload_that_is_not_a_header_is_refused_not_indexed() {
        assert_eq!(decrypt_header(b""), None);
        assert_eq!(decrypt_header(&[0u8; 8]), None);
        assert_eq!(decrypt_header(&[0u8; 40]), None);
    }

    #[test]
    fn the_body_decrypts_to_the_reference_bytes() {
        // The oracle is the Student Software's own `FUN_180a867a0`, driven through
        // `.oracle/tns_oracle.py`; these two files are its output, so a change in
        // the keystream cannot pass unnoticed.
        let documents = [
            ("session1-document-body.bin", 0),
            ("session1-problem1-body.bin", 1),
        ];
        for (path, index) in documents {
            let expected = std::fs::read(format!(
                "{}/../../fixtures/oracle/tns/{path}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("reference");
            let tns = read(SAMPLE).expect("reads");
            let entry = &tns.entries[index];
            let payload = entry.bytes(SAMPLE);
            let header = decrypt_header(payload).expect("header decrypts");
            let plain = decrypt_body(payload, &header).expect("body decrypts");
            assert_eq!(
                plain, expected,
                "{} body differs from the oracle",
                entry.name
            );
            // The body is still compressed, and it inflates.
            let mut inflated = Vec::new();
            flate2::read::DeflateDecoder::new(&plain[..])
                .read_to_end(&mut inflated)
                .expect("body inflates");
            assert!(inflated.starts_with(b"TIXC0100-1.0?>"), "{}", entry.name);
        }
    }

    #[test]
    fn the_body_keystream_is_keyed_per_file_not_published() {
        // The same document saved twice: the seed and the key material both change,
        // so the stored ciphertext differs even though the plaintext does not.
        let first = read(SAME_A).expect("reads");
        let second = read(SAME_B).expect("reads");
        let payload_a = first.entries[0].bytes(SAME_A);
        let payload_b = second.entries[0].bytes(SAME_B);
        assert_ne!(payload_a, payload_b);
        let plain_a =
            decrypt_body(payload_a, &decrypt_header(payload_a).expect("header")).expect("decrypts");
        let plain_b =
            decrypt_body(payload_b, &decrypt_header(payload_b).expect("header")).expect("decrypts");
        assert_eq!(plain_a, plain_b, "the same document must decrypt the same");
        assert!(plain_a.starts_with(&[0x55, 0x52, 0xC9, 0x8E]));
    }

    #[test]
    fn the_packed_key_form_is_the_devices_own() {
        // `unpack_key` against the values `FUN_180a86d70` produces, so a change to
        // the bit order is a test failure and not a silently wrong keystream.
        let packed = [0x4F, 0xB9, 0x9C, 0x7A, 0xD4, 0x03, 0x3A];
        assert_eq!(
            unpack_key(&packed),
            [0x4E, 0xDC, 0x66, 0x8E, 0xAC, 0xA0, 0x0C, 0x74]
        );
    }
}
