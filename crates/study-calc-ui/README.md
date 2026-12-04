# study-calc-ui

The desktop shell for `study-calc`: a screen pane with history and an entry line,
and the CX II CAS keypad bound to `study-calc-keypad` actions.

Nothing here decides behaviour. Every key press becomes an `Action`, every evaluated
line becomes a history row, and every answer comes from `study-calc-eval` — so the
app's behaviour is provable from `cargo test` in this crate without opening a window.

Part of the `study-calc` work-alike. Not affiliated with Texas Instruments.
