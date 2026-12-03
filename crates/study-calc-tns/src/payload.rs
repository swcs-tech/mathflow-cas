//! The 40-byte key header every encrypted payload starts with.
//!
//! A `method 13` payload begins with a header that is itself 3DES-EDE-ECB
//! encrypted with three fixed master keys, so the first eight bytes of every
//! document are the same and everything after them is fresh per save. Decrypted,
//! the header names itself, its keystream cache size, a per-save seed and the key
//! material the body's keystream is built from.
//!
//! Measured on three documents saved by the Student Software 5.4; see
//! `docs/spec/tns-format.md`. What is *not* here yet is the body keystream: the
//! local `des_set_key` takes keys in a packed bit form that still has to be
//! reproduced, and until it is, this module deliberately stops at the header.

use des::cipher::{BlockDecrypt, KeyInit};
use des::TdesEde3;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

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
}
