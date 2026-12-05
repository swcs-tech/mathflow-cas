//! Two probes that ask what the software reads when it opens a page: the entry text
//! a row was typed with, or the value it stored.
//!
//! `cargo run -p study-calc-tns --example edit-row -- entry .oracle/row-entry.tns`
//! rewrites the first row's entry (`8^(1/3)` → `9^(1/3)`) and leaves its stored value
//! (`2`) alone.
//! `... -- value .oracle/row-value.tns` leaves the entry and rewrites the value
//! (`2` → `3`).
/// Replaces the first occurrence of `from` in `text`, byte for byte: the card is
/// binary, so it must never go through `String`.
fn replace_once(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = text
        .windows(from.len())
        .position(|window| window == from)
        .unwrap_or_else(|| panic!("{from:?} is not in the page"));
    let mut out = Vec::with_capacity(text.len() + to.len());
    out.extend_from_slice(&text[..at]);
    out.extend_from_slice(to);
    out.extend_from_slice(&text[at + from.len()..]);
    out
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "entry".to_string());
    let path = std::env::args()
        .nth(2)
        .unwrap_or_else(|| format!(".oracle/row-{mode}.tns"));

    let sample = std::fs::read("fixtures/oracle/tns/session1.tns").expect("sample");
    let mut session = study_calc_tns::Session::read(&sample).expect("reads the sample");
    let stored = session.page.stored();
    let (xml, expansion) = study_calc_tns::expand_tixc(&stored);
    assert!(expansion.is_clean(), "{expansion:?}");

    let edited = match mode.as_str() {
        // The entry text only: the stored value stays `2`.
        "entry" => replace_once(&xml, b"<sp:entr>8^(1/3)", b"<sp:entr>9^(1/3)"),
        // The stored value only: the entry text stays `8^(1/3)`.
        "value" => {
            let once = replace_once(&xml, b"<sp:disp>2</sp:disp>", b"<sp:disp>3</sp:disp>");
            replace_once(&once, b"<sp:full>2</sp:full>", b"<sp:full>3</sp:full>")
        }
        other => panic!("mode is `entry` or `value`, not {other:?}"),
    };
    assert_ne!(edited, xml, "the edit did not apply");

    let compressed = study_calc_tns::tixc_compress(&edited);
    println!(
        "stored {} → edited {} text → {} stored",
        stored.len(),
        edited.len(),
        compressed.len()
    );
    session.page = study_calc_tns::Page::preserved(compressed);

    // 50 bytes: a seed and key material for each of the document's two entries.
    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!("wrote {path} ({} bytes, mode {mode})", bytes.len());
}
