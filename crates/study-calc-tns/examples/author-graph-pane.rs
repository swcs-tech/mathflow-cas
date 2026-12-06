//! Authors a page whose second pane is a **Graphs** pane: `f1(x)=x^2` in a window of
//! `x` and `y` from −5 to 5, beside a Calculator pane with one row.
//!
//! `cargo run -p study-calc-tns --example author-graph-pane -- .oracle/graph-pane.tns [mode]`
//! then open the file in the Student Software: the plot should show `x^2` in the
//! window given here, with its `f1(x)=x^2` caption. `mode` narrows the probe:
//! `default` (the measured scene, untouched), `window` (the window only), `curve`
//! (the function only), `full` (both, the default) and `two` (both curves).
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| ".oracle/graph-pane.tns".to_string());

    let mode = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "full".to_string());
    let window = if mode == "default" || mode == "curve" {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        [-5.0, 5.0, -5.0, 5.0]
    };
    let start = if window == [0.0; 4] {
        study_calc_tns::GraphPane::default()
    } else {
        study_calc_tns::GraphPane::with_curve(window, None)
    };
    let mut curves = Vec::new();
    if matches!(mode.as_str(), "curve" | "full" | "two") {
        curves.push("x^2".to_string());
    }
    if mode == "two" {
        curves.push("sin(x)".to_string());
    }
    let graph = study_calc_tns::GraphPane::new(start.window, curves);

    let session_page = study_calc_tns::Page::with_page(
        vec![
            study_calc_tns::PaneApp::Calculator,
            study_calc_tns::PaneApp::Graphs,
        ],
        vec![study_calc_tns::EntryRow {
            input: "1+2".to_string(),
            output: "3".to_string(),
            failed: false,
        }],
        graph,
    );

    let mut session = study_calc_tns::Session::new();
    session.page = session_page;

    let random: Vec<u8> = (0u8..50)
        .map(|n| n.wrapping_mul(37).wrapping_add(11))
        .collect();
    let bytes = session.write(&random).expect("writes");
    std::fs::write(&path, &bytes).expect("writes the file");
    println!(
        "wrote {path} ({} bytes): Calculator + Graphs, mode {mode}",
        bytes.len()
    );
}
