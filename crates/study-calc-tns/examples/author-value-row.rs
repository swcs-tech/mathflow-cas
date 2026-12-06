//! Authors a page whose rows carry the values that used to be "binary": a surd, a
//! boolean, a matrix and an approximate float. This is the differential-save probe
//! `docs/spec/tns-format.md` still owes the device — one document, four rows, one
//! save.
//!
//! `cargo run -p study-calc-tns --example author-value-row -- .oracle/value-rows.tns`
//! then open the file in the Student Software: each row should show its value. A second
//! argument is the pane count (1 to 4), for the layout probe.
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| ".oracle/value-rows.tns".to_string());
    let panes: u8 = std::env::args()
        .nth(2)
        .and_then(|panes| panes.parse().ok())
        .unwrap_or(1);

    let rows = [
        ("sqrt(2)", "\u{221A}2"),
        ("isPrime(2)", "true"),
        ("mRow(2,[1,2;3,4],1)", "[[2,4][3,4]]"),
        ("round(-2.5,0)", "\u{2212}3."),
    ];
    let page = study_calc_tns::Page::with_panes(
        panes,
        rows.iter()
            .map(|(input, output)| study_calc_tns::EntryRow {
                input: input.to_string(),
                output: output.to_string(),
                failed: false,
            })
            .collect(),
    );
    let mut session = study_calc_tns::Session::new();
    session.page = page;

    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!(
        "wrote {path} ({} bytes), {} rows, {panes} pane(s)",
        bytes.len(),
        rows.len()
    );
}
