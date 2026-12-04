# study-calc-keypad

The key matrix of a TI-Nspire CX II CAS as **data**, and the headless state
machine that turns a key press into an action: modifier latching (`2nd`, `ctrl`,
`shift`), the entry line's cursor and editing rules, and the mapping each key has
in each mode.

No windowing, no input backend. A UI (or a test) feeds `Key` presses in and reads
`Action`s out, so every key behaviour is provable from `cargo test`.

Part of the `study-calc` work-alike. Not affiliated with Texas Instruments.
