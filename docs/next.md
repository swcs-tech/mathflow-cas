# What is left

The working list. Rewritten whenever an item closes; `PLAN.md` keeps the measurements
and the decisions, this file keeps the queue.

State, 2026-12-04: **every v1 app runs**, the app owns a `.tns` document, and 318 tests
pass. P0–P3, P5 and P6 are done; P4 and P7 are deferred past v1 by decision.

## Now

Nothing is in flight.

## Next, in order

| # | Item | Size | What "done" means |
| --- | --- | --- | --- |
| 1 | **Fixture batches to 300** (292 today) | small | `Float1..12` and `Fix` rounding, Scientific/Engineering, Degree/Gradian. Every query is already written out in `docs/spec/oracle-sheet.md`; this is a capture session against the trial, not design work. Needs the TI software running. |
| 2 | **The keypad's row/column table** | small | `key.rs` records physical coordinates that are *not* verified; the pad's drawn layout is measured from `fixtures/oracle/screens/keypad-cx2-cas.png` and tested, so this only matters if coordinates are ever consumed. Mostly a deletion if they are not. |
| 3 | **`Intersect` between several crossings** | small | The device lets the pad step from one crossing to the next. This answers the leftmost in the view. Needs a list of crossings (scan the whole view) plus a highlight and the pad's step. |
| 4 | **Page layouts (1–4 panes) and the app switcher** | medium | `tab`'s blue legend is `+page`, and the device's Home screen is the app picker. Both are layout over state the shell already holds. |
| 5 | **Authoring entry rows** | **large** | The last unbuilt part of a document, and the only reverse-engineering job left. Blocked on two things at once: TI's binary expression encoding inside `<sp:entr>`, and the `sp:auth` widget/row table (`Index`, `ID`, `RefCnt`, `fn0`) that addresses the rows. Measured twice: a row authored as plain text opens as an empty page, with and without the `<sp:ctxt …/>` tail. See `docs/spec/tns-format.md`. |

## Upstream reports worth filing

Both are measured, both have workarounds in place, and neither blocks anything.

| Finding | Workaround in use |
| --- | --- |
| Numpad `+ - * /` cannot be bound or observed (`docs/nsh-issue-numpad.md`, drafted) | `vendor/nsh-core` with a five-variant patch |
| The file dialog silently never answers in a Rust-only window | an in-app path prompt |
| `Painter::fill_text` draws nothing on the Windows backend (measured 2026-12-04) | axis numbers are views over the canvas |

## Not v1

- **P4** — Spreadsheet and Data & Statistics. `study-calc-stats` has no crate.
- **P7** — Geometry, Notes, Program Editor (Lua), Python, DataQuest, exam mode,
  localisation.
- **Mobile (stages 4–5)** — needs a CAS answer for phones (numeric-only build or
  Symbolica), and iOS needs a Mac.
