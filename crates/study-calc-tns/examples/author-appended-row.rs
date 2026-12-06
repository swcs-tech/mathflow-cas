//! Authors the two probes the device still owes an answer to, in one file: a page
//! **read back** from a document the software wrote, with a row appended to it, and
//! one of those appended rows an **error** (which the device marks by omitting
//! `sp:full`).
//!
//! `cargo run -p study-calc-tns --example author-appended-row -- .oracle/appended.tns`
//! then open the file in the Student Software: the page should show the sample's 48
//! rows, then `2+2 → 4` and `1/0 → "Error: Domain error"`.
//!
//! That is the exact path `Calc::save_document` takes for a document that was opened
//! and then added to: the page is rebuilt from what `Page::read_rows` decoded.
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| ".oracle/appended.tns".to_string());

    let sample = std::fs::read("fixtures/oracle/tns/session1.tns").expect("the sample");
    let mut session = study_calc_tns::Session::read(&sample).expect("reads the sample");
    let (mut rows, _) = session.page.read_rows();
    let read = rows.len();

    rows.push(study_calc_tns::EntryRow {
        input: "2+2".to_string(),
        output: "4".to_string(),
        failed: false,
    });
    rows.push(study_calc_tns::EntryRow {
        input: "1/0".to_string(),
        output: "\"Error: Domain error\"".to_string(),
        failed: true,
    });
    session.page = study_calc_tns::Page::with_rows(rows);

    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!(
        "wrote {path} ({} bytes): {read} rows read back + 1 value + 1 error",
        bytes.len()
    );
}
