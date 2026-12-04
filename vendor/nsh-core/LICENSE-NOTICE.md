# Vendored crate: `nsh-core` 0.8.0

Upstream: <https://github.com/longbridge/nsh> (homepage <https://nsh.dev>).
Licence: **Apache-2.0** (as declared in the crate's `Cargo.toml`). The upstream
repository's `LICENSE` file is not shipped inside the published crate, so it is not
vendored here either; take it from the repository.

Everything in this directory is unmodified upstream source **except** the patch
described below.

## Why it is vendored

`study-calc` needs the keypad's operator keys — `+ − × ÷` and the decimal point — to
be usable from a full-size keyboard. NSH 0.8 cannot express them:

- `keymap::Key` has no variant for a keypad operator, and
- `Key::from_virtual_key` maps the keypad's digits (`0x60..=0x69`) but returns `None`
  for `0x6A–0x6F`, so no binding can ever match them.

## The patch

`src/keymap.rs` only:

1. `Key` gains `NumpadAdd`, `NumpadSubtract`, `NumpadMultiply`, `NumpadDivide` and
   `NumpadDecimal`.
2. `Key::from_virtual_key` maps `0x6A`, `0x6B`, `0x6D`, `0x6E`, `0x6F` to them.
3. `Key::from_hid_usage` maps the keypad's operator usages too, so the mapping is not
   Windows-only.
4. `Key::virtual_key` answers the codes back.
5. `NAMED` gains `"numpadadd"`, `"numpadsubtract"`, `"numpadmultiply"`,
   `"numpaddivide"`, `"numpaddecimal"` (plus `numpadenter`), so a keystroke can be
   written down.

No other file changes. The patch is small, additive and carries its own tests, and it
is offered upstream — see `docs/nsh-issue-numpad.md`.

## Removing the vendoring

When upstream ships an equivalent, delete this directory, drop the `[patch.crates-io]`
entry from the workspace `Cargo.toml`, and replace the bindings' `numpad…` spellings
with whatever names upstream chooses. `crates/study-calc-ui/src/keys.rs` is the only
place that knows them.
