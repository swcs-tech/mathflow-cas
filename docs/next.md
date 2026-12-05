# What is left

The working list. Rewritten whenever an item closes; `PLAN.md` keeps the measurements
and the decisions, this file keeps the queue.

State, 2026-12-05: **every v1 app runs**, the app owns a `.tns` document, the golden
corpus is **320 cases**, and 345 tests pass. P0–P3, P5 and P6 are done; P4 and P7 are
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
| 1 | **A row whose value is binary** | medium | Text rows are done: a document we author with rows opens in the software and shows them (`device-authored-row.png`). What a row cannot carry yet is a value the device keeps **binary** — a surd, a boolean, a matrix, an approximate float — because that payload framing is undecoded. Attack it with a differential save: one document, one row changed, the rest byte-identical. Also written and unconfirmed: a surd as `&#8730;2`, ASCII bytes with the glyph from the XML parser. |
| 2 | **The card's widget tree** | large | `sp:auth` is binary and copied verbatim from the measured sample (`card-skeleton.bin`). Decoding it would let a page be built without the sample: several panes, more than one app, a page whose rows the device reflows itself. Not needed for authoring rows. |

## Close behind, when a capture session runs

The oracle sheet is filled through row 40; what remains there is the `▶` conversion
glyph (row 15), which only the device's menu can insert. Two measured divergences are
recorded and not fixed, because fixing either is a design decision:

- the printed *form* of a surd product — the device writes `(√3−1)·√2/4`, our normal
  form expands it to `(√6 - √2) / 4`;
- the device's float noise surfacing — `tvmFV(…)` is `5.E-9` there, exactly `0.` here.

Also unbuilt: `convert()` does not exist on the device (it echoes), so nothing to add
there, and the device **echoes an unknown function** (`asin(1)` → `asin(1)`) where we
error — a display rule the sheet has now hit twice.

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
