//! Authors a page with **one row of our own**, to find out whether the software will
//! render it. The card's widget tree is binary and not decoded, so it is copied from
//! the measured sample; the row is written from text.
//!
//! `cargo run -p study-calc-tns --example author-row -- .oracle/authored-row.tns`
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| ".oracle/authored-row.tns".to_string());

    let sample = std::fs::read("fixtures/oracle/tns/session1.tns").expect("sample");
    let mut session = study_calc_tns::Session::read(&sample).expect("reads the sample");
    let stored = session.page.stored();
    let (xml, expansion) = study_calc_tns::expand_tixc(&stored);
    assert!(expansion.is_clean(), "{expansion:?}");

    // The skeleton: everything the sample has up to and including its widget tree.
    let closing = b"</sp:auth>";
    let end = xml
        .windows(closing.len())
        .position(|window| window == closing)
        .expect("the sample has a widget tree")
        + closing.len();
    // The skeleton is the measured fixture the crate ships: the page up to its widget
    // tree, without the `TIXC` banner the writer adds back.
    let banner = study_calc_tns::BANNER.len();
    std::fs::write("fixtures/oracle/tns/card-skeleton.bin", &xml[banner..end])
        .expect("writes skeleton");
    let mut page = Vec::new();
    page.extend_from_slice(&xml[..end]);

    // One row, written as text: the entry, the exact form, and what to show.
    page.extend_from_slice(
        b"<sp:erow><sp:entr>1+2</sp:entr><sp:exct>1+2</sp:exct><sp:rslt><sp:warn2>{}</sp:warn2><sp:disp>3</sp:disp><sp:full>3</sp:full></sp:rslt><sp:ctxt ang=\"1\" cplx=\"1\" comp=\"1\"/></sp:erow>",
    );
    page.extend_from_slice(b"</wdgt></card></prob>");

    let compressed = study_calc_tns::tixc_compress(&page);
    println!(
        "skeleton {} + row {} bytes → {} stored",
        end,
        page.len() - end,
        compressed.len()
    );
    session.page = study_calc_tns::Page::preserved(compressed);

    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!("wrote {path} ({} bytes)", bytes.len());
}
