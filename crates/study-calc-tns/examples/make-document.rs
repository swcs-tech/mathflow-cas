//! Rewrites a `.tns` document with a **fresh** seed and fresh key material, so the
//! result is a file the software must accept on our crypto alone.
//!
//! ```text
//! cargo run --example make-document -p study-calc-tns -- in.tns out.tns
//! ```
//!
//! It reads the input entry by entry, decrypts, inflates, expands the `TIXC` text
//! and rebuilds the file through `write_document`. The ZIP `crc32` and
//! `uncompressed_size` are written as **zero**: measured on 2026-12-04, the
//! Student Software opens such a file and renders it, so the reader does not
//! validate either field. See `docs/spec/tns-format.md`.

use study_calc_tns::{
    decrypt_body, decrypt_header, expand_tixc, inflate, read, write_document, Document, Recorded,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: make-document <in.tns> <out.tns>");
        std::process::exit(2);
    };
    let sample = std::fs::read(&input).expect("the input document reads");
    let parsed = read(&sample).expect("a .tns document");

    let mut texts = Vec::new();
    for entry in &parsed.entries {
        let payload = entry.bytes(&sample);
        let header = decrypt_header(payload).expect("a key header");
        let body = decrypt_body(payload, &header).expect("a decryptable body");
        let abbreviated = inflate(&body).expect("the body inflates");
        let (text, expansion) = expand_tixc(&abbreviated);
        eprintln!(
            "{}: expanded to {} bytes, clean = {}",
            entry.name,
            text.len(),
            expansion.is_clean()
        );
        texts.push(text);
    }
    let Some(document) = texts.split_first() else {
        eprintln!("the input has no entries");
        std::process::exit(1);
    };

    let document = Document {
        document: document.0.clone(),
        problems: document.1.to_vec(),
    };
    // Zero is what the reader was measured to accept; a real writer may record
    // `crc32(stored)` instead, which also works.
    let recorded = Recorded {
        crc32: 0,
        uncompressed_size: 0,
        dos_date: 0x5D83_AD78,
    };
    // 25 bytes per entry (4 seed + 21 key material). Fixed so the output is
    // reproducible; a real writer draws them from the OS.
    let random: Vec<u8> = (0u8..25 * (1 + document.problems.len()) as u8)
        .map(|byte| byte.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes =
        write_document(&document, &recorded, &random, parsed.version).expect("the document builds");
    std::fs::write(&output, &bytes).expect("the output is writable");
    eprintln!("{output}: {} bytes", bytes.len());
}
