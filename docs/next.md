# What is left

The working list. Rewritten whenever an item closes; `PLAN.md` keeps the measurements
and the decisions, this file keeps the queue.

State, 2026-12-05: **every v1 app runs**, the app owns a `.tns` document, the golden
corpus is **301 cases**, and 338 tests pass. P0–P3, P5 and P6 are done; P4 and P7 are
deferred past v1 by decision. The entry line now draws the device's maths — boxes,
stacked shapes, a drawn radical, a caret that can stand inside any shape — and the page
around it carries the device's own furniture: the `1.1` tab, `*name`, `RAD` + battery
bar, and its row metrics, all measured off the trial. A page splits into 1–4 panes, and
`home` opens the device's app picker. See the 2026-12-05 entries in
`PLAN.md`.

## Now

Nothing is in flight.

## Next, in order

| # | Item | Size | What "done" means |
| --- | --- | --- | --- |
| 1 | **Authoring entry rows** | **large** | The last unbuilt part of a document, and the only reverse-engineering job left. **Re-scoped 2026-12-05:** the block is not the `TIXC` name table — the card body is *binary*, so a row is a widget tree in `sp:auth` plus value payloads in `sp:entr`/`sp:exct`, and neither is decoded (`docs/spec/tns-format.md`). Three steps, in order: make the expander treat the five payload-carrying elements as opaque and prove the payload boundary with a byte-exact `Problem1.xml` round trip; decode the payload framing from a differential save (one row changed, the rest identical); decode the widget tree from the card parser in `phoenix.dll`. Done means a document we author with one row opens in the software and shows that row. |

## Close behind, when a capture session runs

The batches the 2026-12-05 session measured disagree with our display in five places,
and the exact radian trigonometry is missing outright. Both are named in `display.md`
and in `PLAN.md`'s table; neither needs the trial except to confirm the fix:

- a `Fix` mode that prints `0` for a small value instead of `1.E-4`, drops the
  approximate dot, and honours 12 decimals where the device caps at 12 digits;
- `Float` using E-notation where the device prints decimals;
- `arcsin(1)` in Radian (`π/2`) and `sin(π/12)` (`(√3−1)·√2/4`), which our engine leaves
  approximate and unevaluated;
- the rest of the oracle sheet — the finance block (rows 21–28) and `convert()` (row 15)
  — which still needs the TI software running.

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
