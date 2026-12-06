# What is left

The working list. Rewritten whenever an item closes; `PLAN.md` keeps the measurements
and the decisions, this file keeps the queue.

State, 2026-12-06: **every v1 app runs**, the app owns a `.tns` document, the golden
corpus is **320 cases**, and 366 tests pass. P0–P3, P5 and P6 are done; P4 and P7 are
deferred past v1 by decision. The entry line now draws the device's maths — boxes,
stacked shapes, a drawn radical, a caret that can stand inside any shape — and the page
around it carries the device's own furniture: the `1.1` tab, `*name`, `RAD` + battery
bar, and its row metrics, all measured off the trial. A page splits into 1–4 panes, and
`home` opens the device's app picker. A saved document carries every row it computed,
whatever the answer prints, and opening one shows the history it was saved with — a
row typed after an open is saved too, while an untouched page keeps its own bytes. A
page is saved at the pane count the app shows, from the device's own layout table, and a
Graphs pane is saved with the window and **both** functions it was showing. See the 2026-12-05
and 2026-12-06 entries in `PLAN.md`.

## Now

Nothing is in flight.

## Next, in order

Nothing is queued. What is left in P5 is two small gaps, neither of which blocks a
document: a **third** plotted curve (the device's colour and caption slot are measured
for two) and a caption placed from its curve rather than from a measured slot.

## Close behind, when a capture session runs

The oracle sheet is filled through row 40; what remains there is the `▶` conversion
glyph (row 15), which only the device's menu can insert. One measured divergence is
recorded and not fixed: our three-pane layout is one row, and the device has no
three-across arrangement, so a three-pane document is saved as its one-above-two-below
layout — same panes, different shape.
Two more divergences are recorded and not fixed, because fixing either is a design
decision:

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
