//! Writes a document through `Session` — the app's own save path — for the oracle to
//! open. Run with a path, e.g. `cargo run -p study-calc-tns --example make-session --
//! .oracle/ours-session.tns`.
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| ".oracle/ours-session.tns".to_string());

    // Read the reference document, change a setting, and save it: this is exactly
    // what the app does when a user opens a file, cycles a setting and saves.
    let sample = std::fs::read("fixtures/oracle/tns/session1.tns").expect("sample");
    let mut session = study_calc_tns::Session::read(&sample).expect("reads the sample");
    session.settings.angle = 0;
    session.settings.digits = 4;

    // 50 bytes: a seed and key material for each of the document's two entries.
    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!("wrote {path} ({} bytes)", bytes.len());

    // And read it back, so the example fails loudly if the file is not ours.
    let again = study_calc_tns::Session::read(&bytes).expect("reads what we wrote");
    println!(
        "read back: angle={} digits={} page={}",
        again.settings.angle,
        again.settings.digits,
        if again.page.is_authored() {
            "authored"
        } else {
            "preserved"
        }
    );
}
