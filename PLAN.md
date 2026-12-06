# study-calc — a TI-Nspire CX II CAS work-alike

*TI-Nspire is a trademark of Texas Instruments. This project is an independent
work-alike that reads and writes `.tns` documents; it is not affiliated with TI
and ships none of TI's software, fonts or artwork.*

Target: same *functionality* as a TI-Nspire CX II CAS. UI is a normal desktop
app built with NSH, not a device skin, but the key matrix, entry grammar, modes
and app behaviour must match the device.

Decisions locked: **product `study-calc`**, crates `study-calc-*` (engine crates
published, verified free on crates.io) · Rust workspace · **UI: NSH 0.8** (chosen from the four-way
spike; Slint, egui and Exact rejected — see `ui-spike/README.md` and
`ui-spike/BENCH.md`) · Giac as CAS backend · engine + tests first, UI after ·
`.tns` document compatibility required · **v1 scope = Calculator app + Graphs app
only** (no Geometry / Spreadsheet / Data&Statistics / Notes / DataQuest /
Lua / Python / Text) · real CX II CAS Student Software allowed as a dev-time
oracle.

## Verified environment facts

| Fact | Evidence |
| --- | --- |
| Rust 1.99.1 (toolchains `stable`, `nightly`, `1.99.1`), host `x86_64-pc-windows-msvc`, MSVC toolchain present | `rustc -vV`, `rustup toolchain list`, clean `cargo build` |
| Slint 1.19, egui/eframe 0.38, NSH 0.8 and Exact (expo/exact) all build and run here; the same graph app exists in each (`ui-spike/`) | 225 / 327 / 599 crates; 47 / 24 / 86 MB debug binaries; Exact needs Bun 1.4.5 + a 594 MB checkout |
| NSH 0.8 app in Rust: 42.5 MB release binary, 599 crates, 0 % idle CPU, 50 MB working set, ~4.4 ms per redraw | `ui-spike/BENCH.md` |
| Xcas 1.9.0 installed via winget to `C:\xcas` (not on PATH) | `winget list` |
| `giacrs` 0.1.3 (crates.io) links a *system* libgiac — Arch/Linux oriented | crate README |
| `.tns` = TI zip container, entries DES-encrypted with 3 published keys, content = `Document.xml` + `ProblemN.xml` (+ Lua/Python in CDATA) | `luna-nspire` 2.1.0 source (`src/des.rs`, `src/zip_writer.rs`) |
| `luna-nspire` writes byte-identical `.tns` (Lua/Python/Notes/XML), no reader | crate README |
| Oracle: TI-Nspire CX CAS Student Software **5.4.0.259** trial installed (30 days, no licence number), CX II CAS handheld type available | `C:\Program Files\TI Education\…`, activation wizard |
| Optional fidelity oracle beyond that: TI-Nspire CX CAS Student Software 6.3 via winget (needs a licence number from hardware) | `winget search` |

## Naming (decided — rename pending)

> The GitHub repository is `mathflow-cas`; the product and crates below are still
> `study-calc`. **Decided, not yet executed**: crates become `mathflow-cas-*`
> (`use mathflow_cas_value::Number`), the binary becomes `mathflow-cas`, and the NSH
> app id becomes `com.<domain>.mathflowcas`. The ordered steps, the exact `git mv`
> and `sed` passes, the twelve verified-free crates.io names and the risks are in
> **`docs/rename-plan.md`**. Do it before the first `cargo publish` and before
> P5/P6 add files carrying the old names.



Product **study-calc**; crates **`study-calc-<part>`**; binary `study-calc`; NSH app
id `com.<yourdomain>.studycalc` (set it once the domain exists — NSH bakes it into
the Windows app id, changing it later forces a cold rebuild and leaves the old app
installed).

- Imports read `study_calc_value::Number`, `study_calc_graph::Window`. Long, but
  explicit, and it survives anyone else's `value`/`graph` crate.
- All 12 names were checked against crates.io on 2026-12-02 and every one is free
  (`study-calc`, `-value`, `-parse`, `-cas`, `-giac`, `-eval`, `-graph`, `-stats`,
  `-keypad`, `-tns`, `-ui`, `-app`).
- **TI** and **Nspire** stay out of every name, the exe, the app id and the window
  title. Compatibility is stated in prose in the README. No TI fonts, artwork or
  skin, ever.

## Publishing (engine crates)

`study-calc-ui` and `study-calc-app` are `publish = false` (they are the app, not a
library); the nine engine crates are meant for crates.io.

- Licence: `MIT OR Apache-2.0` on every crate, `LICENSE-MIT` + `LICENSE-APACHE` at
  the workspace root, `license.workspace = true`.
- Each crate gets its own `README.md` (crates.io shows it), `description`,
  `keywords`, `categories`, `repository`, `docs.rs` metadata, and `#![deny(missing_docs)]`
  on public items — these are libraries with a promise, not internal helpers.
- MSRV: Rust **1.99.1**, stated as `rust-version` in each manifest and tested in CI;
  raised only in a minor version with a note.
- Semver: everything starts at `0.1.0` and moves in lockstep while the engine is
  young (`[workspace.package] version`). A breaking change bumps the minor, not the
  patch. Nothing is published until `study-calc-value`, `-parse` and `-eval` have a
  corpus worth standing behind.
- `cargo publish --dry-run` per crate in CI from P1 onward, so the day we actually
  publish is not the day we discover the missing README.

## Architecture

```
crates/
  study-calc-value/   numbers: 14-digit float, exact int/rational/complex, units, formatting, modes
  study-calc-parse/   lexer + parser: TI precedence, implicit multiplication, 2D templates, spans
  study-calc-cas/     `Cas` trait: simplify expand factor solve diff integrate lim sum prod matrix
  study-calc-giac/    Cas impl over one `giac.exe` call per command
  study-calc-eval/    function library, dispatch, settings, variables (a-z), evaluation
  study-calc-graph/   window math, sampling, trace/analysis, plot types, regression (pure, no drawing)
  study-calc-stats/   lists, spreadsheets, distributions, regressions  (post-v1, no crate yet)
  study-calc-keypad/  key matrix -> actions state machine (fully headless, testable)  [done]
  study-calc-tns/     .tns read + write: container, 3DES payload, TIXC text, document builder
  study-calc-ui/      NSH shell: the screen pane and keypad; behaviour in calc.rs  (publish = false)
  study-calc-app/     binaries `study-calc` (CLI) and `study-calc-ui` (app)  (publish = false)
fixtures/     golden corpora (expr -> display), .tns sample documents
```

Rule: every crate below `study-calc-ui` is pure Rust with no windowing/async deps, so the
whole engine is testable from `cargo test` and a `tn` CLI reads the same goldens.

## UI: NSH (decided)

Four candidates were built and measured with the same app (`ui-spike/`). NSH wins
on the two things this app is made of — a custom-drawn screen and idle time:

| Criterion | NSH 0.8 | Numbers for the others |
| --- | --- | --- |
| Idle CPU | **0 % of a core** | egui ~97 % (reproduced with a one-label control app), Slint 0, Exact 0 |
| Working set / private | **50 / 30 MB** | Slint 81 / 97 MB, Exact 63 / 47→81 MB, egui 232 / 407 MB |
| Redraw cost | ~4.4 ms per "new wave + repaint" | Slint 4.3, egui 11–30 (noisy), Exact 7.1 at a third of the samples |
| Startup | 189 / 162 ms | Slint 187 / 224, egui 212 / 226, Exact 135 / 99 |
| Drawing API | `canvas(|…| Painter)` with `move_to`, `line_to`, `arc`, `fill_text`, `stroke_color`, `line_width` | Slint needs SVG path strings, egui has a painter, Exact uses SVG in Contract |
| Authoring | Rust only: `#[component]`, `nsh init --template rust`, no TSX/JS | Slint needs `.slint` markup, Exact needs Contract |
| Theme | `nsh_base::theme()` tokens, adaptive light/dark | per-framework equivalents |
| Binary | 42.5 MB | Slint 11.7, egui 14.7, Exact 41.4 |

Constraints this choice locks in:

- **Pin `nsh-* = "0.8"`** (crates.io, Rust 1.97+, Apache-2.0) and upgrade
  deliberately: it is pre-1.0 and its API moves. `Cargo.lock` is committed.
- `study-calc-ui` is the only crate that may import `nsh_*`; nothing below it does.
  If NSH has to be swapped, the engine and the golden corpus are untouched.
- v1 targets windows/desktops only; NSH's iOS/Android/web targets are not in scope.
- Painting is in **layout points**, so widgets take their size from `on_layout`
  rather than assuming pixels; the graph canvas and key grid need that to stay
  DPI-correct.
- The keypad is plain NSH views (`on_press`, `active`, `theme()`), never a bitmap
  skin: every key is a real element, so keyboard, mouse and tests hit one handler.

## Platforms (decided order)

`study-calc` is one workspace with four surfaces, built in this order. Each stage
must not close a door the next one needs.

| Stage | Target | What it needs | Gate before it starts |
| --- | --- | --- | --- |
| 1 | engine crates | nothing | portability rules below |
| 2 | `study-calc-app` CLI | `std` only, no UI deps | P0–P3 goldens green |
| 3 | desktop UI (NSH, Windows first, then macOS/Linux) | `nsh-platform-windows` | P5 `.tns` round-trip |
| 4 | Android | NDK + `nsh package --target android` | a CAS answer for mobile (below) |
| 5 | iOS | **a Mac with Xcode** — this machine is Windows | same as Android |

A web (WASM) build comes nearly free after stage 3 (NSH packages it, and the engine
is pure Rust), but it is not planned work.

### Portability rules for the engine (enforced from P0)

- Only `study-calc-giac` may spawn a process or read `PATH`. Nothing else in the
  engine may call `std::process`, `std::env::var` for configuration, or assume a
  filesystem layout: paths and settings come in as arguments.
- No UI, async runtime, or windowing dependency below `study-calc-ui` (already the
  rule); also no `cfg(target_os)` branches in engine crates.
- CI runs `cargo check` for `aarch64-linux-android` and `aarch64-apple-ios` on the
  engine crates from P0 onward. It costs a minute and catches desktop-isms the day
  they appear, not at stage 4.
- Goldens are plain data and run identically on every target, so a mobile build is
  checked against the same corpus as the desktop one.

### The CAS backend is the one real platform problem

`giac.exe` is a desktop subprocess. On Android/iOS there is no subprocess to spawn,
so the mobile build needs a different answer:

| Option | Mobile | Licence | Verdict |
| --- | --- | --- | --- |
| A. Numeric-only mobile build (like the non-CAS **CX II**) | easy | none | no CAS menus on phones; the trait returns `Unsupported` and the UI hides them — a real TI product configuration, not a hack |
| B. **Symbolica** in-process (Rust) | good: pure Rust, cross-compiles | free non-commercial, paid for distribution | the clean path if mobile CAS matters; one more `Cas` impl, same goldens |
| C. libgiac via FFI, cross-compiled | hard (C++17 + GMP/MPFR for two more targets) | **GPL-3+**: linking it into the app puts the whole distributed binary under GPL — awkward with App Store terms | not recommended |

Desktop stays on the subprocess: our code is not linking GPL code, it invokes a
program the user installs, which keeps the engine's `MIT OR Apache-2.0` intact.
Bundling `giac.exe` in an installer would be distributing a GPL binary, with its
source-offer obligations — a decision for packaging day, not now. (This is the
usual reading of GPL, not legal advice.)

So `study-calc-cas` is a trait with three possible implementations, and the UI asks
the trait which commands exist instead of hard-coding a menu. That decision is
worth honouring from P1, because it is the difference between an afternoon and a
rewrite at stage 4.

## Why subprocess for Giac, not FFI

`giacrs` assumes a system libgiac of the host ABI. On Windows the only practical
libgiac is the Cygwin/MinGW build shipped with Xcas while our Rust is MSVC —
linking those is a losing fight (the shipped `giac.dll` is Cygwin-linked).

Measured behaviour of `C:\xcas\giac.exe` (1.9.0-56):

| Mode | Result |
| --- | --- |
| `giac.exe "expr"` | clean answer after stripping banner/`//`/`Added` lines, ~0.25 s |
| piped multi-line stdin | **hangs after the first command** (readline, non-tty) |
| `giac.exe -io` | needs xcas's private handshake; not documented |
| `giac.exe "a;b;c"` | one comma-joined line — ambiguous split when a result contains commas |

So: **one `giac.exe` call per CAS command with a per-call mode prefix, results
cached.** 0.25 s per user-triggered CAS action is below what the device itself
takes, and graph sampling never touches Giac (our own evaluator does it).
`shortcut: one process per CAS command (~0.25 s), upgrade to a pty/-io session if
latency ever becomes visible.`

Giac's reply is text in its own `gen` dialect (`solve` returns `list[-2,2]`), so
`study-calc-giac` parses it into our AST and `study-calc-value` re-renders it — Giac strings never
reach the screen. `study-calc-cas` is a trait, so an FFI or pty backend can replace the
subprocess without touching callers.

## Engineering conventions

Chosen once so they do not get re-argued in review.

- **TDD on the engine.** A behaviour gets a fixture before it gets code. "Fixes a
  bug" means a case that failed, added to the corpus.
- **Layout.** `crates/<name>/src/lib.rs`, tests either inline (`#[cfg(test)]`) or in
  `tests/` when they need fixtures. Files stay under ~400 lines; a file past 600 is
  a design smell to split, not a longer file to keep.
- **Public API.** Engine crates are libraries: `#![deny(missing_docs)]`, no
  `pub(crate)` leakage, errors as typed enums (no `String` errors across crate
  boundaries), and `Result` in every fallible signature.
- **No panics on user input.** Parse and evaluate errors are values; `unwrap` only
  where a fixture proves it cannot fail, and `expect` carries a sentence.
- **Lints.** Workspace `[workspace.lints.rust] unsafe_code = "forbid"` in the
  engine (the NSH UI is excluded: its platform code needs its own policy),
  `clippy::all` warnings and `cargo fmt --check` in CI. `clippy::pedantic` stays
  off for now: it reports ~40 findings that are mostly casts and `# Errors` docs,
  to be taken in one pass with the P1 API change rather than as noise per PR.
- **Display is presentation.** `format(value, settings)` never mutates the value and
  the digits settings reach approximate results only — measured: with `Fix 2` the
  device prints `1/3` as `1/3`, `2^0.5` as `1.41`, and `1/3*3` as `1`.
- **Determinism.** No wall-clock, randomness or hash-iteration order in the engine:
  the same input and settings give the same display, forever. Where the device is
  random, the seed is an argument.
- **Commits.** Conventional commits, one phase per PR, the fixture diff in the PR
  description — a numbers change is the reviewable part.

## Phase plan

Acceptance criteria are the test suites, not vibes.

**Where we are (2026-12-04):** P0, P1, P2, P3 and P5 done — **a document we write
opens in the real TI software** · P6 done bar cosmetics: the Calculator and the Graphs
app both work, the real keyboard types, 2D maths renders, and the window reflows to a
phone width · P4 and P7 deferred past v1. 250 tests, 292 fixture cases.

### P0 — Foundations (value + parse + CLI + golden harness) — **done** (fixtures still growing)

- `study-calc-value`: `Number` = exact rational, approximate float (12 significant
  digits under `Float`), or symbolic (`π`, `√2`); later complex and integer + unit.
  Display formatting per Calculation Mode (`Exact`/`Auto`/`Approximate`) and digits
  (`Float`, `FloatN`, `FixN`, `SciN`).
- `study-calc-parse`: TI grammar — `^` right-assoc and binding tighter than unary minus,
  implicit multiplication, `→` store, `with`/`|`, `=` vs `==`, lists/matrices,
  string literals for units.
- `study-calc-cli`: read an expression, print the result exactly as the device screen
  would (one scalar per line, `...` for lists).
- Golden harness: `fixtures/*.toml` → `(settings, input, expected_display)`.

Accept: the corpus green (**273** cases today, growing to 300 with the capture
batches); `sin(30)` in degrees → `1/2`; `2(3+4)` → `14`; `1/3+1/6` → `1/2`; `1.5`
prints `1.5` in Auto and `3/2` in Exact; `pi` prints `π` outside Approximate mode;
`1/0` prints `undef`.

The measured truth for all of this lives in `docs/spec/display.md`, not in the
device's manuals.

**Status: every acceptance line is met** — `sin(30)`→`1/2`, `2(3+4)`→`14`,
`1/3+1/6`→`1/2`, `1.5` in Auto vs `3/2` in Exact, `pi`→`π`, `1/0`→`undef` — except
the corpus size, which is capture work (27 cases short).

### P1 — CAS surface on Giac — **done**

- `study-calc-cas` covers what the device's `Algebra`, `Calculus`, `Matrix` menus expose;
  `study-calc-giac` maps TI command names (`comDenom`, `rref`, `Σ`, `lim`) to Giac, plus a
  display normaliser so Giac's output form is re-rendered by `study-calc-value`.
- Tests compare *equivalence classes*, not strings (`is_equal(a,b)` via Giac
  `simplify(a-b)==0`).

Accept: every CAS menu item has ≥1 golden; `solve`, `factor`, `diff`, `∫`, `Σ`,
`lim`, `det`, `rref`, `eigenvals` covered; no Giac text leaks to the screen.

**Status: met.** 12 commands in `Command::ALL` (`simplify expand factor solve diff
integrate sum product lim seq eigenvals approx`); `det`/`rref` land through the
evaluator's matrix functions; replies are parsed into our AST, so no Giac text
reaches the screen; `tests/equivalence.rs` checks answers by meaning
(`simplify(a-b)==0`) rather than by string.

### P2 — Evaluation semantics & full function library — **done**

- Modes: Angle (deg/rad/grad), Real/Complex, Exact/Approx, Base (bin/oct/dec/hex),
  `i` handling, `EE` exponent entry.
- Library parity: trig + inverse + hyperbolic, logs, roots, factorial/gamma,
  combinatorics, complex, lists, matrices, statistics, distributions, number
  theory (gcd, lcm, primes, mod), unit conversion, financial (npv, tvm).
- Undefined/domain errors match device wording (`domain error`, `Error: …`).

Accept: a coverage matrix listing every documented device function → status
(implemented / golden / out of scope); nothing silently missing.

**Status: the matrix is `docs/spec/functions.md` and it is green**, with the gaps
named rather than hidden: `SortD` (unblocked by `Scope`, unbuilt), `SinReg`'s output
shape, `convert()` in function form, the `T` keystroke, complex `exp`/`ln`, and
`eigVl`/`eigVc` exactness past a 2×2 whole-number matrix. Every other row is
implemented with goldens.

### P3 — Graph mathematics — **done for the numbers; the table view is P6's**

- Function/parametric/polar/sequence/scatter sampling, window (`ZoomFit`,
  `Box Zoom`, `ZoomData`), trace, analysis (zero, minimum, maximum, intersect,
  dy/dx, integral, inflection), tables, inequality shading, statistics plots,
  regression fits.
- Purely numeric module; no drawing. Output = polylines + analysis results.

Accept: window/sampling goldens; analysis results inside device tolerance;
`ZoomFit` rounds to the device's documented window rules.

**Status: built.** `study-calc-graph/src/lib.rs` has the function-graph maths —
`Window` (validation, `standard`, `scale`), `sample`, `trace`, `zero`, `intersect`,
`extremum`, `derivative`, `integral`, `fit` — and `src/plots.rs` adds the rest:

| Type | What the device calls it | Here |
| --- | --- | --- |
| Function | `f1(x)=` | `Curve`, `sample` |
| Parametric | `xp1(t)=` / `yp1(t)=` | `Parametric` |
| Polar | `r1(θ)=` | `Polar` (honours the angle unit) |
| Sequence | `u1(n)=` with `u1(1)=` | `Sequence`, a first-order recurrence |
| Scatter | two lists | `Scatter` |
| Inequality | `<`, `≤`, `>`, `≥` entries | `Relation` + `shade`, a row-major mask |
| Statistics | Scatter / Histogram / Box plot | `StatPlot`, `box_summary`, `histogram` |

Windows: `Box Zoom` is `box_zoom` (a pixel rectangle becomes the window, with a
degenerate drag refused) and `ZoomData` is `zoom_data` (10 % padding with a
one-unit floor, so a single point cannot fill the screen). Analysis gained
`inflection`, found the way the device finds it — bisecting a sign change of the
numerical second derivative.

**The gate is `fixtures/graphs.toml` + `crates/study-calc-app/tests/graphs.rs`**:
19 cases, each an analysis with an expected value and an explicit tolerance
(`zero`, `intersect`, `minimum`, `maximum`, `slope`, `integral`, `inflection`,
`sample`, `fit`). They are a separate harness from the display goldens because the
answers are floats with tolerances, not strings — and the display loader now
skips that file explicitly rather than choking on its shape.

**Not built, and it is not graph *mathematics*:** the table view (a page of
`x`/`y` rows), which is layout work for P6, and the polyline rendering itself.

### P4 — deferred past v1: Spreadsheet + Data & Statistics — **deferred, not next**

Cell model, formulas, ranges, sort/fill, column formulas, distributions,
regression tables. Kept in the trait/graph-maths design only where Graphs needs
it (stat plots, regression curves).

**Not v1.** `PLAN.md`'s scope lock puts Calculator + Graphs only in v1, and
`study-calc-stats` does not exist as a crate. Distributions and regression already
live in `study-calc-eval`/`-value`, which is all Graphs needs from P4; building the
rest is post-v1.

### P5 — `.tns` documents — **done: read, write, author rows, author pages**

- Reader (`study-calc-tns`): container → key header → keystream → inflate → `TIXC`
  → XML, in every layer the software itself uses.
- Writer: the same pipeline backwards, with our own container, crypto, `TIXC` encoder
  and text-token encoder. No third-party code.
- Authoring: a page of one to four panes — a Calculator with its rows (entry, answer,
  error flag, and every kind of value a result can print) and a Graphs pane with its
  window and both plotted functions.
- Verified against files the software wrote, and every shape we write has been opened
  in the software itself.

Accept: open/save round-trip loses nothing; a file saved by us opens in the real
CX II software; a file saved by the real software opens in ours. **All three met** —
see the log entries for 2026-12-04…06.

#### State of knowledge — 2026-12-06 (read this before touching P5)

Full detail and every measurement is in **`docs/spec/tns-format.md`**; this is the
summary that decides what is work and what is still unknown.

**The format is solved.** Every layer is byte- or text-verified against a file the
software wrote, and every shape we write has been opened in the software.

```
.tns container            ZIP-shaped, method 13, no EOCD, a TIPD trailer
 ├ 40-byte key header     3DES-EDE-ECB under three fixed master keys
 │                        → blocks=1024, a seed fresh per save, 21 bytes of key material
 ├ XOR keystream          3DES-EDE(00000000 ‖ LE32(seed+i)) under that material
 ├ raw deflate            no zlib wrapper
 ├ TIXC0100 stream
 │   ├ tag-name escapes   0x0C open / 0x0E close, ids in document order, not a stack
 │   └ text tokens        two 4-bit tables + a UTF-8 escape   ← the "binary" that wasn't
 └ decoded XML            Document.xml, ProblemN.xml → cards, panes, widgets, rows
```

**The text-token layer is the correction that unblocked everything.** What looked
like binary value payloads is the card's compact text: two 32-symbol tables
(`" etaionsrhAlcduFmfpgybwvkxqjz,.'"` and `"0123456789AN,.EFx; (){}[]^+-/*PB"`) packed
two nibbles per byte, plus a lead-bits-stripped UTF-8 escape. `√2` is `80 22 1A 32`,
`true` is `a2 8e 1a`, a matrix is `[[2,4][3,4]]`, an approximate float is `−3.` — all
text. `src/text.rs` is that layer both ways.

**A page, as measured on sixteen device saves.**

- **The layout is the `card` element**, not the widget tree: `clay` names the
  arrangement and `h1 h2 w1 w2` are the cell sizes in ten-thousandths. The eight
  arrangements are `clay` 0–7 (one; two across; two down; one-above-two;
  two-above-one; tall left; tall right; 2×2).
- **Every pane is one `<wdgt>` sibling**, in cell order, and its app is its `type`:
  `TI.Scratchpad` (Calculator — `sp:mFlags`, `sp:value`, the `sp:auth` tree, then the
  rows) or `TI.GeoGrapher` (Graphs — a `gg:*` scene holding the window and the plotted
  function), which we now write; an empty pane the device writes itself as
  `TI.Placeholder`.
- **`sp:auth` is the Calculator's own format record** — a two-entry font table and one
  page element with a text leaf — and is identical at one, two, three and four panes.
  It was called "the binary widget tree"; it is text, and it decides nothing about the
  page's shape.
- **A row** is `<sp:erow><sp:entr>…</sp:entr><sp:exct>…</sp:exct><sp:rslt>
  <sp:warn2>{}</sp:warn2><sp:disp>…</sp:disp><sp:full>…</sp:full></sp:rslt>
  <sp:ctxt …/></sp:erow>`. An **error row has no `sp:full`** — the device's own marker
  (its eight error rows are exactly the eight without one), and ours.
- **A Graphs pane is a serialised scene**: `axes_system` holds the window
  (`umin/umax/vmin/vmax`), each `axis` samples 1.6× as far (`sm1`/`sm2`), the four
  axis-end labels print the window's edges, and **each plotted curve is three objects**
  (`expression`, `graph`, `label`) with ids `22 23 24` for `f1` and `25 26 27` for `f2`,
  a colour and a caption placement of their own. The scene's other ~200 numbers are the
  device's layout output and are copied rather than computed.
- **The software renders rows as stored** and never re-evaluates on open (measured
  with two rewrite probes), which is what makes authoring possible at all.

**The container's numbers are the decoded document's.** `crc32` and
`uncompressed_size` are the CRC32 and length of the fully text-decoded XML — 1174 /
`0x42E67477` and 12339 / `0x390CE09C` for the sample's two entries, exactly what the
local headers record. That closes the "unexplained CRC"; nothing is left over. The
reader does not validate the field either way, so a writer may record zero (measured:
such a file opens and renders).

**What is built, and how it is verified.**

| Layer | Module | Verified how |
| --- | --- | --- |
| Container: `*TIM`+`LP`+version, header chain, central directory, `TIPD` | `write.rs` | rebuilt `session1.tns` from TI's own entries: **0 differing bytes of 2227** |
| Key header: 40 bytes, 3DES-EDE-ECB under three master keys | `payload.rs` | decrypts every sample; `encrypt_header` re-encrypts to the same bytes |
| Body keystream | `payload.rs` | **byte-identical to TI's own `FUN_180a867a0`** on both entries |
| `TIXC` tag layer, expand and compress | `tixc.rs` | `Document.xml` 687 → 1140 → **687**; `Problem1.xml` 6489 → 11800 → **6489** |
| Text tokens, decode and encode | `text.rs` | all 85 payloads of the sample decode to the text the device printed; decoded lengths and CRCs equal the headers'; `√2` → `80 22 1A 32` |
| Page: layout, panes, widgets, rows | `page.rs` | `card` attributes equal the device's for all eight layouts; `read_rows` returns the sample's 48 rows, error flags included |
| Graphs pane: window and curves | `graph.rs` | the written scene's window, sampling and labels follow `graph-window.tns`; the two curves' trios match `graph-two.tns`; a written page opens showing both |
| Whole payload: text in, encrypted payload out | `document.rs` | header byte-identical; body inflates to the same content |

Opened in the software, which is the only proof that counts:
`writer-{crczero,ours}-opened.png` (our crypto, 2026-12-04),
`device-authored-row.png`, `device-two-rows.png` (rows, 2026-12-05),
`device-value-rows.png` (a surd, a boolean, a matrix, a float, 2026-12-06),
`device-appended-rows.png` (a device page read back, plus a value row and an error row
appended), `writer-{two,three,four}-panes-opened.png` (split pages), and
`writer-graph-pane-opened.png` (a Calculator beside a Graphs pane plotting `x^2` in a
window we chose) and `writer-two-curves-opened.png` (`f1` and `f2` both), all 2026-12-06.

Three container facts that are not in any ZIP spec and cost real time to find:

1. **A 22-byte `TIPD` trailer** ends the file, after the central directory. Not a
   ZIP EOCD (`PK\x05\x06`), not ZIP64: `TIPD`, a zero word, the entry count twice,
   the directory's length, its offset, a zero word.
2. **The first entry's recorded offset is 0, not 10** — the magic occupies the bytes
   where its signature belongs, so the device counts the header as starting there.
3. **Central-directory field values**: internal attributes `1`, external attributes
   `0x20`; the DOS date is one 4-byte field where a ZIP keeps two 2-byte ones, and it
   is the only field that differs between two saves of one document.

Three payload facts worth not re-learning:

1. **The body keys are per file**, not Luna's published constants:
   `keystream = 3DES-EDE-ECB(00…00‖seed+i)` under the 21 bytes the header carries.
   Every earlier failure was here, not in the DES.
2. **The key bytes are packed** 7-per-key with a shift-and-mask unpack, so the parity
   key is not the stored key. `unpack_key` reproduces the device's own pass, pinned by
   a test against the values `FUN_180a86d70` produces.
3. **A self-closing tag takes no `TIXC` tag id.** Getting that wrong fails silently:
   it shifts every later id and the document expands to something that is not XML.
   The same rule, read backwards, is what makes the *encoder* work.

**What is still not modelled — the honest gaps.**

1. **A third plotted curve, and computed captions.** A Graphs pane is written with its
   window and **two** curves from the measured scene (`graph.rs`); a third would need its
   own colour and caption slot, every caption is placed from the measured geometry rather
   than from its curve, and the scene's other numbers are copied rather than computed.
   `docs/spec/tns-format.md` says so where a reader will meet it.
2. **`sp:auth`'s meaning.** Its text is known and reproduced from the sample; what its
   `node`/`leaf`/`formatEntry` attributes *do* is not. Nothing needs it today: the page
   shape comes from `card`, and the rows sit beside the tree.
3. **The payload boundary.** The expander finds a payload's end by scanning for its
   closing escape rather than by tracking the token decoder's state, so a payload whose
   continuation bytes happened to spell that pair would end early. A `shortcut:` in
   `tixc.rs` says so; no real payload does it.
4. **The device's table-packed encoder.** `text::encode` writes literal ASCII and the
   UTF-8 escapes, not the shorthand-table runs, so a page we write is text-identical to
   the device's but not byte-identical. The device's decoder accepts both — proven at
   1, 2, 3 and 4 panes.
5. **Rows this model cannot read.** `Page::read_rows` reports both the rows it read and
   how many the page holds. When they differ, the app keeps the file's page rather than
   rewriting it (which would drop the unreadable row) and says so in the status strip.

**Display questions that are not P5's** (measured, unfixed, listed in `docs/next.md`):
the printed form of a surd product, the device's float noise, and the device echoing an
unknown function where we error.

**Tooling.** Ghidra 11.0.3 at `D:/tools/ghidra_11.0.3_PUBLIC`; the analysed
`phoenix.dll` database is `.oracle/ghidra-proj` (502 MB, gitignored), decompiled to
`.oracle/tns-{functions,payload,crypto,kdf}.c`. **The oracle is
`.oracle/tns_oracle.py`**: it drives the DLL's own allocate → parse-header → decrypt
through `ctypes`. Its real value was the **plaintext**, because with `C ⊕ P` in hand the
keystream is a known value and every candidate is decided by one 8-byte comparison.
Use it that way first.

**The capture session is scripted**, and that is how every device measurement above was
made: `.oracle/.nsp-{shoot,key,click,max}.ps1` for the window, `open-doc.ps1` for the
file dialog, `capture-title.ps1` to photograph any dialog by title. Four lessons worth
repeating: the software's own `Open` dialog remembers a folder, so type an **absolute
path** into *File Name* rather than trusting *Look in*; `Ctrl+O` is ignored while a modal
dialog is up, so check for one (`EnumWindows`, or a screenshot of the dialog that
`.nsp-shoot` cannot see) before concluding the app is wedged; a document the software
**refuses** leaves the previous document up with only an "Error" dialog to say so, so
read that dialog rather than the title bar; and on the graph page the entry line
**collapses** after `Enter` — `Tab` brings it back on `f2(x)=`, which is how a second
curve is entered.

#### `TNS2XML` — an independent reader, and what it settled

`D:/Documents/Projects/intanm/TNS2XML` is a 2014 on-calc reader (Ndless) by Excale.
It runs *on the handheld*, calls the OS's own decrypt/inflate entry points through a
per-OS-version table, and dumps the entries as files. It is **not** a shortcut to the
CRC, but it settles two things independently:

- **It confirms the container exactly.** It rewrites bytes 6–9 with `PK\x03\x04` and
  then reads the header core from 10 to 36 with the name at 36 — byte for byte the
  layout measured in this project, including the version digits being absorbed into
  the signature slot. Two independent derivations agreeing is worth having.
- **It confirms the keystream cache is driven in 1024-block steps.** Its hook
  decrements a counter by `0x400` per call, which is the `blocks = 1024` field in the
  key header reached from the other direction.

What it adds on the CRC: **nothing**. It never reads that field, and its own
`TNS2XML.tns` is a `PRG` program container (`PRG\x00` + ARM code), not a document, so
our reader rightly refuses it. Its interest is elsewhere: it has to **hook the OS to
bypass a return-value check**, which is why its README says *"Please fix your patented
function or the return-value-check"*. So the OS's reader does validate *something* —
but a hook that compensates a 1024-block counter is about the keystream loop, not a
CRC.

### P6 — NSH desktop shell — **all three acceptance lines met; the app has no document yet**

- Keypad views bound to `study-calc-keypad` actions (every key present, 2nd/ctrl layers),
  screen pane, history/scrolling, Home/Scratchpad, app switcher, page layouts
  (1–4 panes), catalog/vars/templates, Settings dialog.
- Screen text and maths drawn with NSH's canvas + text so the entry line can carry
  fractions, radicals and superscripts (our own layout, driven by the AST).

Accept: keyboard + click parity with P0/P1 goldens; no behaviour that exists only
in the UI; the window scales to a phone-sized viewport with the same keypad.

**Against the acceptance line:**

| Criterion | State |
| --- | --- |
| keyboard + click parity with the P0/P1 goldens | **met** — `tests/ui_parity.rs` runs all 273 cases through `Calc`, and both input paths call the same `Calc::press` |
| no behaviour that exists only in the UI | **met** — `calc.rs` holds every rule and is tested without a window |
| the window scales to a phone-sized viewport | **met** — at 560 × 900 the keypad moves under the screen and the pair scrolls; widened, it goes back beside it |

**Status: a usable calculator and a working graphing app.** Built from
`cargo run -p study-calc-app --bin study-calc-ui`:

```
1/3                    1/3        stacked fraction, on both sides
2^0.5      1.41421356237         raised exponent
√2                     √2        radical with a vinculum
1/3 → x                1/3        a store keeps its own sign
```

The split that makes the acceptance line reachable is the one the plan asked for:
**`src/calc.rs` is all the behaviour** — entry line, history, variables, error rows,
scrolling, the graph page, the catalog filter, the settings — and it is tested with no
window. `src/shell.rs` only draws that and feeds it [`Key`] presses, so there is no
behaviour that exists only in the UI.

What the shell has now:

| Piece | State |
| --- | --- |
| Screen pane | the device's page bar (`1.1` tab, the document's name, `RAD` + battery), history rows (input and answer both in 2D) on the device's row metrics, block caret, settings strip |
| Keypad | **every physical key the CX II CAS has**, laid out from the photograph band for band; the geometry is *measured* (`.oracle/keys_measure.py` finds the key rectangles), and a test proves the pad covers `Key::ALL` |
| Pad layout (2026-12-04) | three-column command band + touchpad block, the 3 × 4 digit grid with the function and operation columns beside it, split caps (`=∣trig`, `×∣÷`, `+∣−`, `catalog∣{}`), the four-row letter block and the space bar — drawn on the device's black body, not the theme's surface |
| History | `each()`-keyed rows, `up`/`down` scrolling, newest window kept in view |
| Keyboard | every digit, operator, letter and arrow; NSH matches by *virtual key*, so `+` is `shift+=` and `×` is `shift+8`. **Numpad operators do not work** — see below |
| Store | `3 → x` from the pad (`ctrl`+`var`, the device's own `sto→` legend) and from the keyboard (`shift+enter`); `:=x 3` also works |
| 2D maths | fractions stack, exponents lift, radicals get a vinculum — entry line, history and answers, driven by `mathbox.rs` |
| Variables screen | `var` lists `a`–`z` with their values; a letter inserts that name and returns |
| Catalog | every function the engine actually has, filtered as you type, `enter` inserts it |
| Settings | `doc` opens angle / mode / digits / base; each row cycles and the answers follow |
| Graphs app | tabs switch app; typing `f(x)` and `enter` plots it; the pad pans, `+`/`−` zoom, `=` does ZoomFit |
| Analyze | `trace`, `zero`, `min`, `max`, `dy/dx` under the plot |
| Page layouts | `doc → Settings → Page Layout` cycles 1 → 2 → 3 → 4 as the device does; 2 is the Calculator beside the plot, 4 is the device's 2x2. Both panes are the *same* Calculator and plot, so a split page is layout over state that already exists |
| App switcher | `home` (keyboard) opens the device's Home screen: Calculator and Graphs open in the focused pane, the rest of the device's apps say they are not built in the status strip |
| Document | save/open a real `.tns`; **a page we author carries the history as rows** (measured 2026-12-05: the software renders `sp:entr`/`sp:disp` as stored), so a saved file opens on the device showing what it computed. Rows whose answer is not ASCII are left out, and a page *opened* from a file keeps its own rows untouched |
| Layout | wide: screen beside keypad · narrow (< 940 px): keypad under the screen, scrolling |

Screenshots, all from the running app: `shell-maths.png`, `shell-graphs.png`,
`shell-graph-analysis.png`, `shell-catalog.png`, `shell-variables.png`,
`shell-pad-keys.png`, `shell-narrow.png`, `shell-two-panes.png` (the 2-pane page). The device screens the display was measured
against are beside them: `device-page-header.png` (150% zoom) and `device-radical.png`
(200%, holding `√(x²+2x−5)`, `√2` and `√(1/2)`).

**The numpad's `+ - * /` work — by vendoring `nsh-core` with a five-key patch.**
Measured 2026-12-04: `VK_ADD`, `VK_SUBTRACT`, `VK_MULTIPLY` and `VK_DIVIDE` typed
nothing, while the numpad's digits did. Two causes, both in NSH 0.8:

- **A binding could never name them.** `Key` has no keypad-operator variant,
  `Key::from_virtual_key` covers `0x60..=0x69` and stops, and `parse_key` accepts only
  `NAMED`, `f1..f24` and single US-layout characters.
- **The raw data was there all along** — `KeyEvent::code` carries `"NumpadAdd"` from
  the backend's scan-code table — so the earlier "upstream data gap" claim was wrong.
  What blocked the listener route was *routing*: `Keymap::key_path` walks the
  declarative root rather than the view an `app_window()` content closure returns, so
  a listener there never fires (measured), while `capture_keys(All)` makes it fire by
  eating every keystroke (also measured).

**The fix taken:** `vendor/nsh-core` is upstream 0.8.0 plus exactly one thing —
`Key::{NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide, NumpadDecimal}`, their
virtual-key / HID / Android codes, and the `numpadadd`-style `NAMED` spellings. One
`[patch.crates-io]` line in the workspace `Cargo.toml`; `LICENSE-NOTICE.md` beside the
copy states what changed, why, and how to delete it. `keys.rs` binds the five, and
three tests there (`keys::numpad::*`) assert through NSH's own public API that the patch
is in effect — they fail if the `[patch]` line is dropped or upstream moves.

Verified on the running app with real virtual keys: numpad `1 2 * 3 / 2 - 1 + 5 . 5`
`enter` → `12 × 3/2 − 1 + 5.5` with the answer `22.5`.

The `pending:` marker is **cleared**: this is no longer waiting on anybody. The patch is
still offered upstream (`docs/nsh-issue-numpad.md`), and if upstream ships the same
variants the vendoring is a deletion plus renaming five spellings — both recorded in
`LICENSE-NOTICE.md`.

**Not built, in the order it will bite.**

1. **Authoring entry rows — text rows done, binary values left.** A page we build with
   rows (the measured skeleton `card-skeleton.bin` + `sp:erow` elements) opens in the
   software and shows them; the device renders `sp:entr`/`sp:disp` as stored and never
   re-evaluates. What is left: a row whose **value** the device keeps binary — surds,
   booleans, matrices, approximate floats — which needs the payload framing decoded from
   a differential save. A row's text must also stay ASCII (a UTF-8 `√` makes the
   software refuse the whole document); writing it as `&#8730;` is the unconfirmed
   experiment. A page read from a file is still kept as its stored bytes and re-written
   untouched, which is what stops a save eating entries this project cannot decode.

**Built since this list was written, and crossed off:** the `menu`/`trig` screens, the
graph extras (`Intersect`, the trace cursor), the polish (scrolling history and pickers,
axis numbers), the page layouts (1–4 panes) and the app switcher. The progress log above has the evidence for each.

The pad's layout comes from `fixtures/oracle/screens/keypad-cx2-cas.png` and is
checked against `Key::ALL` by `pad.rs`'s tests, so a key the handheld has cannot be
missing from the app.

### P7 — deferred past v1: remaining apps — **deferred**

Geometry, Notes, Program Editor with the Nspire Lua API (`mlua`), Python
(restricted subset), DataQuest, exam mode, localisation. `study-calc-parse`/`study-calc-value`
keep the holes they need (strings, lists) but nothing is built for them now.

## Fidelity strategy

### Verifying against the running app (learned the hard way)

Two mistakes cost real time, and both are about *the harness*, not the app:

- **`SendKeys` cannot type `+`.** In that syntax `+` is the Shift modifier, so a
  harness that "types `x+2`" is really typing `x2` — and then the app is blamed for a
  function that parsed as a name. Every keystroke in a verification must go through
  real virtual keys (`.oracle/sendvk.ps1`, `VkKeyScan` for the character and a
  key-down/up pair with Shift held where needed). Screenshots of the entry line are the
  check, not the harness's exit code.
- **A silent `str.replace` that matches nothing looks exactly like a fix.** An edit
  script that fails to find its anchor changes no file, the build still passes, and the
  missing behaviour is then explained by the framework instead of by the edit. This is
  how "canvas `fill_text` draws nothing on this backend" got written down: the label
  code had never been inserted. Assert every anchor, and verify the *file* changed
  (`grep` for the new symbol) before believing a screenshot.

1. **Spec first, code second**: one doc per subsystem (`docs/spec/*.md`) stating
   device behaviour in testable sentences; each sentence becomes a golden.
   `docs/spec/display.md` is the first one and it is *measured*, not read from a
   manual: the trial's own document ships `Float6`, which an unwary capture would
   record as the device's precision.
2. **Oracle**: the installed 5.4 trial drives expected values/screens (dev-time
   only, never shipped). Goldens are compared as *equivalence* for CAS results and
   byte-exact for display after the normaliser.
3. **Differential runs**: random expressions through both `giac.exe` and the real
   software, ranked by divergence.

### Oracle: what is obtainable without hardware

| Source | Version | Notes |
| --- | --- | --- |
| CX CAS Student Software *trial* (direct MSI, no licence key) | 5.4.0.259 | 355 MB, per-machine install (admin/UAC). CX-II-era engine. |
| "Teacher Software 90-day trial" page | 4.5.0.1180 | older CX-era build; only useful for legacy docs |
| winget `TexasInstruments.TI-Nspire.CXCASStudent` | 6.3.0.119 | current release, needs a licence number that ships with hardware |
| TI-Nspire CX II CAS *online* calculator | current | browser, subscription-gated |

Installed at `C:\Program Files\TI Education\TI-Nspire CX CAS Student
Software\` (5.4.0.259). It is a Java/AWT app; the first run asks for a handheld
type and offers the **TI-Nspire CX CAS / CX II CAS** pair, so the CX II CAS engine
is available even though the product name says "CX CAS". A 30-day trial, no
licence number needed; the EULA is the user's to accept.

Record the version string inside every golden file so a future 6.3 capture can
re-baseline one flag at a time.

### Capture-once rule

The trial expires, so everything needed is captured as data during the window and
committed under `fixtures/oracle/`:

1. **Math outputs** — batches of expressions through the software's Home screen,
   stored as `input → exact display text` per settings profile.
2. **`.tns` samples** — Calculator and Graphs documents saved by the software.
3. **Screenshots** — number formats, error dialogs, menu trees (text extracted to
   `fixtures/oracle/menus/*.txt`).

After capture, no test depends on the software being installed; CI runs on
fixtures alone. `.tns` samples are also the fastest way to document the format:
unzip, list entries, DES-decrypt with the published keys, diff the XML.

## Open questions (not blocking P1)

| Question | Needed by | Why it matters |
| --- | --- | --- |
| Mobile CAS: numeric-only build, or Symbolica licence? | stage 4 | decides whether phones get `solve`/`factor`; see `Platforms` |
| The domain for the NSH app id (`com.<domain>.studycalc`) | first UI build | changing it later forces a cold rebuild and leaves the old app installed |
| Distribution: free download, paid, open source? | packaging | decides GPL exposure if `giac.exe` is ever bundled, and store terms |
| Do we ship the exam-mode restriction (like the device)? | P7 | schools care; it is a product decision, not a technical one |
| Test oracle after the trial ends | after 30 days | captured fixtures keep CI honest; a second oracle session needs a licence |

## Known risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Giac ≠ Nspire CAS output forms | fidelity gap in simplify/factor ordering | normaliser + equivalence tests, curated golden set |
| libgiac on Windows | build/ABI pain | subprocess backend; FFI later if needed |
| `.tns` per-app XML undocumented (Luna covers only Notes/Lua/Python) | save/load of Calculator and Graphs pages | **closed 2026-12-04**: container, cipher and `TIXC` all byte-verified, the CRC is not validated, and a file written by us opens in the Student Software. Left: the card's binary *values* and widget tree; text rows are authored |
| no framework does 2D-math typesetting (fractions, radicals, superscripts) | entry line and history are on us | own math layout in `study-calc-ui`, driven by the parsed AST |
| NSH 0.8 is young (599 crates, thin docs, pre-1.0) | API churn breaks `study-calc-ui` | pinned `0.8`, `study-calc-ui` is the only crate importing it, `Cargo.lock` committed, goldens live below the UI |
| NSH's Rust-only app path is less travelled than its TSX path | a missing widget forces hand-rolled views | spike proved canvas, text, buttons, theme, layout and press all work from Rust; the widgets we need are views we own anyway |
| egui would have been the faster iteration loop | slower UI phase | rejected on runtime behaviour (a core while idle, 8× the private memory), not taste |
| Scope: Geometry, 3D, Lua, Python | months | explicit P4/P7, gated behind P0–P6 acceptance |
| mobile has no `giac.exe` | the CAS menus on phones | `Cas` trait + "which commands exist?" query; numeric-only build or Symbolica for mobile (see Platforms) |
| iOS needs a Mac; this machine is Windows | stage 5 cannot start here | Android and desktop first; a Mac (or a cloud macOS runner) is a prerequisite, not a surprise |

## Open items (reconciled 2026-12-04)

**Closed** since the first review: fractional literals printing inside tighter
contexts; `1e9999999999` / `1E-2147483648` in the lexer; unbounded exact powers;
`tan(90°)`; gradians; the dot on an approximate zero; stack overflow on deep
nesting; juxtaposed literals; two domain-error types; `--2`; the `undef` and
`"Error: Non-real result"` wording; and the symbolic value itself — measured, not
assumed (`π`, `√2`), with `FloatN` so the trial's `Float6` is representable.

Still open, in the order they will bite:

| Item | What it needs |
| --- | --- |
| Collecting like surds: `√2 + √8` stays `√2 + 2√2`, `π+π` stays `π + π` | `simplify`'s job by decision (Q2), so the CAS slice, not the display |
| `Number::exact(n, 0)` panics | falls out of the CAS value type work |

| 9 fixtures of the 300 the gate wants (292 today) | **closed 2026-12-05**: the number-format and angle batches were measured and nine cases added — 301 now. What is left of the sheet is the finance block and `convert()` |
| **financial** is in, and the 2026-12-05 session closed the rest of that row: `convert()` is **not** a function (it echoes; only `▶` converts), `irr` takes a list and answers a percent, and the TVM inversions match | signatures are in `catalog-status.md`; the numbers are in `display.md`. Still open from that family: `SinReg`'s output shape and the `T` transpose keystroke (rows 41–44 of the sheet) |
| `SortD` needs a *list variable*, and complex `exp`/`ln` need the complex functions | `SortD` is **done** (`Variables`, both `SortD l` and `SortD(l)`); complex `exp`/`ln` still need arithmetic on `Complex`. (`countIf`/`sumIf` turned out **not** to need strings: the device filters by equality — measured, see `display.md`.) |
| `SortD` is **done**; what a store still lacks is persistence across runs | the device keeps variables in the document, so P5's writer is where a session's `a`–`z` would be saved and restored |
| ~~the ZIP `crc32` field is the one blocker for P5's writer~~ | **closed twice over.** The reader does not validate it (a file with `crc32 = 0` opens and renders), and what TI records is now known: the CRC32 and length of the fully *decoded* document — 1174 / `0x42E67477` and 12339 / `0x390CE09C` for the sample's two entries |
| ~~`Problem1.xml`'s card body expands cleanly but does not compress back~~ | **closed 2026-12-05.** The card is text in a token layer, not `TIXC` markup — reading its token bytes as XML invents names the device never wrote, so those five elements are copied verbatim and the card round-trips byte for byte (6489 → 11800 → 6489). The values themselves decoded 2026-12-05 (`src/text.rs`): a surd, a boolean, a matrix and an approximate float are all text, and a row can carry them, confirmed on the device 2026-12-06. The page's shape was measured the same day: it is the `card` element plus one `<wdgt>` per pane, not the tree. Left: the Graphs app's `gg` state, so panes after the first are written empty |
| exact `eigVl`/`eigVc` beyond a 2×2 with whole-number entries | a general surd type for larger matrices. **Q1 is now fully decided** — both sub-items (sign rule, defective-matrix error) were answered on 2026-12-04 and the `pending:` markers are gone |
| The exact radian trig table, and the *unexpanded* surd form the device prints | both measured 2026-12-05: `arcsin(1)` in Radian is `π/2` and `sin(π/12)` is `(√3−1)·√2/4`, where we answer `1.57079632679` and `sin(π / 12)`. So the table is not degrees-only, and the printed form is a product of surds rather than an expanded sum |
| Our `FixN` display drops the approximate dot and prints `0` for a small value | measured 2026-12-05: the device prints `1.` at `Fix0` and `1.235E-4` at `Fix3` for `0.000123456`, where we print `1` and `0.000`. `FixN` also caps at 12 significant digits on the device, and our `Float` mode uses E-notation where the device prints decimals — `docs/spec/display.md` has the table |

## Progress log

- **2026-12-06 — both plotted curves are written, and the graph pane is done.** The
  queue's last item, closed by one capture.
  - **The capture needed a key nobody had used**: on the software's graph page the entry
    line **collapses** after `Enter`, and `Tab` brings it back — on `f2(x)=`. With that,
    `graph-two.tns` has `f1(x)=x^2` and `f2(x)=sin(x)` in one save.
  - **What a second curve adds** (measured, not extrapolated): ids `25 26 27`; its own
    colour (`16646144` red against `65791` blue); `lbl`/`pref` `f2`/`f2(x)`; and its
    caption's placement (`t`, `dy`, `x`, `y`, `w`, `h`) — different from `f1`'s, which is
    why one could not stand in for the other.
  - **`GraphPane` now holds a list**: `GraphPane::new(window, curves)`, two at most, one
    trio per curve. The app passes `curve_input` then `second_input` — the typed text is
    kept now, because a document stores text and not a tree, and `tab` on the graph page
    is how `f2` is reached.
  - **Confirmed on the device with two curves**: a page we wrote shows `f1(x)=x^2` and
    `f2(x)=sin(x)` in the window we chose, each in its own colour, with both captions
    (`fixtures/oracle/screens/writer-two-curves-opened.png`). The device moved on to
    `f3(x)=`, so it read the two trios as two curve slots.
  - **What stays copied**: the scene's other numbers, and the captions' geometry — so a
    caption follows the measured placement rather than its curve, and clipped at the
    pane's edge in that screenshot. A third curve would need its own colour and slot
    sample. Both are named in `docs/spec/tns-format.md`.
  - Tests 364 → **366**, one new device fixture. `clippy` clean on `study-calc-tns`,
    `fmt` clean on the new code.

- **2026-12-06 — the Graphs pane is written, and it opens.** The last P5-shaped job:
  a saved page now carries the graph it was showing, not an empty pane.
  - **Three saves measured the scene.** `graphs1.tns` (empty), `graph-curve.tns`
    (`f1(x)=x^2`) and `graph-window.tns` (the same, panned by a drag). The pane is a
    `TI.GeoGrapher` widget holding a serialised scene: an `axes_system` with the
    **window** in `umin/umax/vmin/vmax`, two `axis`s that sample 1.6× as far
    (`sm1`/`sm2` — the panned save shows the ratio exactly), a grid, twelve tick
    labels, and a trio of objects per plotted function.
  - **A function is three objects**, cross-referenced by id: `expression` (the text,
    its parameter, its colour), `graph` (`par` = axes system + expression), `label`
    (the `f1(x)=…` caption, `par` = the plot). A fresh page's ids continue from the
    scene's last, `22 23 24`.
  - **The scene is text, and that was the trap.** Writing it as raw UTF-8 makes the
    software refuse the whole document — *"An error was found in the format of this
    document"* — exactly as a UTF-8 row did. On disk `<gg:umin>` is `80 22 12 31 30`
    (`−10`) and the tick labels are table-packed, so `graph.rs` runs every text run
    through the token encoder and leaves the markup alone. Bisected with four probes
    (default scene / window only / curve only / both) until the default scene opened.
  - **What is written and what is copied, said apart.** Written: the window, the
    1.6× sampling, the four axis-end labels' numbers and printed text, `aazm` (the
    "Zoom Standard" flag) and the function's three objects. Copied: the scene's other
    two hundred numbers (grid, tick metrics, camera) and its `gg:guid` — inventing
    them would be guessing at a schema.
  - **Confirmed on the device**: a page we wrote with `f1(x)=x^2` in a
    `[−5, 5] × [−5, 5]` window opens showing that curve in that window, with its
    caption, beside a Calculator pane with its row
    (`fixtures/oracle/screens/writer-graph-pane-opened.png`). The device typeset our
    `x^2` as `x²` and moved on to `f2(x)=`.
  - **Not written: a second curve.** The caption position is per curve and only one is
    measured, so `f2` is dropped on save. One capture closes it; it is the queue's item.
  - Tests 359 → **364**, three new device fixtures. `clippy` clean on
    `study-calc-tns`, `fmt` clean on the new code.

- **2026-12-06 — the device confirmed the writer, and the page layout is measured.**
  Three questions were outstanding; all three are answered, and the last one became a
  feature.
  - **Two written shapes, opened in the Student Software.** `value-rows.tns` — a surd,
    a boolean, a typeset 2×2 matrix and an approximate float — opens and shows all four
    (`fixtures/oracle/screens/device-value-rows.png`). `appended.tns` — the sample's 48
    rows **read back** from the file, plus `2+2 → 4` and an error row written **without
    `sp:full`** — opens and shows every row, the error as `"Error: Domain error"`
    (`device-appended-rows.png`). So both shapes are accepted: the text-token encoder,
    the read-back path, and `sp:full`'s absence as the error marker.
  - **The page layout is the `card` element and one `<wdgt>` per pane, not the
    `sp:auth` tree.** Measured by driving Doc → Page Layout → Select Layout through all
    eight arrangements and saving each (`panes2.tns`, `layout3..8.tns`): `clay` names
    the arrangement (0 one, 1 two across, 2 stacked, 3 one-above-two, 4 two-above-one,
    5 tall left, 6 tall right, 7 2×2) and `h1 h2 w1 w2` are the cell sizes in
    ten-thousandths of the page. Every pane is one widget: `TI.Scratchpad` (Calculator,
    with the rows), `TI.Placeholder` (empty, three bytes), `TI.GeoGrapher` (Graphs, with
    a whole `gg:*` object tree). `sp:auth` — the "widget tree" the earlier entries
    called binary — is the Calculator's own format record, identical at 1, 2, 3 and 4
    panes.
  - **So a page is built, not copied.** `card-skeleton.bin` is gone: `page.rs` writes
    the `prob` head, the `card` layout from a measured table, the Calculator's flags and
    tree, its rows, and a `TI.Placeholder` per empty pane. `Page::with_panes(n, rows)`
    takes the app's pane count, and `save_document` passes `self.page.layout()`. Our own
    pages were opened at 1, 2, 3 and 4 panes:
    `writer-{two,three,four}-panes-opened.png`. Our three-pane row has no device
    counterpart, so it is written as the one-above-two-below layout — named, not hidden.
  - **A row that will not decode is counted, not dropped silently.** `read_rows` now
    answers with the rows *and* how many the page holds. When they differ, a save keeps
    the file's page instead of rewriting it (which would drop the unreadable row) and
    says so in the status strip, so neither the old row nor the new one disappears
    without notice.
  - Tests 355 → **359**, and nine fixture documents the software itself wrote. `clippy`
    clean on `study-calc-tns`, `fmt` clean on the new code.

- **2026-12-05 — an opened document shows its history, and the widget tree stops being
  a blob.** Two items from the queue, one built and one re-scoped by measurement.
  - **Reading a page's rows back.** `Page::read_rows` parses a stored page: `sp:erow`
    runs, each payload through the text-token layer, XML entities undone. A page we
    wrote answers the rows it was given; a page the software wrote answers its own —
    `session1.tns` reads back as its 48 rows (`isPrime(2)` → `true`,
    `mRow(2,[[1,2][3,4]],1)` → `[[2,4][3,4]]`, `round(−2.5,0)` → `−3.`, `8^(1/3)` →
    `2`). So `open_document` now fills the history instead of saying it cannot.
  - **`failed` is the device's own signal, not a guess.** Eight of the sample's 48 rows
    have no `sp:full`, and they are exactly the eight that print `"Error: Domain
    error"`. `EntryRow` carries that flag, `write_row` omits `sp:full` for an error row
    (the device's shape), and a read-back recovers it — which matters, because the
    shell typesets a value and prints a message in red.
  - **Variables and the answer are still not restored**, deliberately: nothing in the
    file is a live scope this app can evaluate from. Says so where it is decided.
  - **And a row typed after an open is saved.** Showing a history that a save then
    drops would be a trap: an opened page used to be written back only as its stored
    bytes, so a new row vanished on save. Now the page is kept byte for byte while the
    history still holds the rows it was opened with, and rewritten from the history the
    moment it does not — losing the detail this model cannot reproduce is the lesser
    loss. Both halves are tested.
  - **The widget tree: text, and static for one pane.** `sp:auth` decodes to escaped
    XML (`<r2dtotree …>`), so the tree is no longer undecoded. Across three device
    saves (`session1`, and the pair `same-content-a`/`same-content-b`) only one
    `formatEntry`'s `fst` and `cc` moved while the rows went 48 → 50 → 51, and the rows are `sp:erow`
    **siblings** of the tree, not children. So it is a format/layout record; what is
    missing is a sample of a 2-pane page and a Graphs page, not a decode. The queue's
    item is rewritten to say that, and the crate still writes the measured skeleton.
  - Tests 351 → **355**. `clippy` clean on `study-calc-tns`, `fmt` clean on the new
    code.

- **2026-12-05 — the card is text, not binary: a value payload decoded.** The queue's
  medium item — "a row whose value is binary" — was framed wrong, and finding that out
  is what closed it.
  - **The five "opaque" elements carry text in a token layer.** A byte scan of `sp:entr`
    sees `0x3C`, `0x0C` and `0x0E`, so it looks like markup, and the earlier reading
    called the card binary on that evidence. It is the card's own compact text: two
    4-bit shorthand tables (`" etaionsrhAlcduFmfpgybwvkxqjz,.'"` and
    `"0123456789AN,.EFx; (){}[]^+-/*PB"`), packed two indexes per byte, plus a UTF-8
    escape. `src/text.rs` is that layer in both directions.
  - **Decoded, every row is the text the device printed.** `a2 8e 1a` → `true`,
    `fa 7a 72 c4 af 3c 4a 8a 8f` → `[[2,4][3,4]]`, `80 22 12 33 2e` → `−3.`,
    `f8 a9 a3 a3 a3 1a 4a ca 33 ae a4 ff` → `8^(((1)/(3)))`, `fa 51 c9 c2 5a 6f` →
    `{1,9,25}`. So a surd, a boolean, a matrix and an approximate float are all text,
    and a row can carry them: `page::write_text` escapes what XML owns and then encodes
    the tokens, and the app's non-ASCII filter is gone.
  - **Two older mysteries died with the same decode.** The container's `crc32` and
    `uncompressed_size` are the *fully decoded* document's: 1174 and 12339 bytes with
    CRCs `0x42E67477` and `0x390CE09C`, exactly the local headers' numbers — nothing is
    left over. And the layer is not a card peculiarity: `Document.xml`'s `<swver>` is
    `f5 d4 d0 d2 59 a2 ff`, which decodes to `5.4.0.259 `.
  - **What the encoder does not do, named rather than hidden.** `text::encode` writes
    literal ASCII and the UTF-8 escapes, not the device's table-packed runs, so its
    bytes are not compared with a device-written payload; the device's decoder accepts
    both, and the round trip is asserted through `text::decode`. The `TIXC` expander
    still copies those five elements verbatim, because their token bytes include
    `0x0C`/`0x0E`/`0x3C` and reading them as XML registers names the device never wrote.
  - **Still unconfirmed on the device:** an authored row whose value is a surd or a
    boolean has been written and decoded in tests, but not opened in the software. One
    differential save settles it. Reading a page's rows back is now a parsing job, not a
    decoding one, and is the small item that replaced this one.
  - Tests 345 → **351**. `fmt` clean.

- **2026-12-05 — a page we author with rows opens in the software.** The queue's last
  item, and the reverse-engineering job it was blocked on turned out to be two
  different jobs — one of which is now done.
  - **The `TIXC` layer is closed for the card too.** Treating `sp:auth`, `sp:entr`,
    `sp:exct`, `sp:disp` and `sp:full` as **opaque bytes** in both directions makes
    `Problem1.xml` round-trip byte for byte: 6489 stored → 11800 text → 6489. That
    retired the "name delimiter" theory properly and gave the writer its text spine.
  - **The software renders what is stored — measured, not assumed.** Two probes on one
    saved document: rewriting a row's *entry* (`8^(1/3)` → `9^(1/3)`) kept the stored
    `2`, and rewriting its *value* (`2` → `3`) kept its entry. So there is no
    re-evaluation on open, and a row is text we can write.
  - **And it opens.** A page built as "the sample's widget tree + one row of ours"
    (`1+2` → `3`) opened in the trial and showed the row; two rows of ours did too.
    Screenshots: `fixtures/oracle/screens/device-authored-row.png`,
    `device-two-rows.png`.
  - **What a row is**: `sp:entr` (the entry), `sp:exct`, and `sp:rslt` with `sp:disp`
    and `sp:full`. The page's start is the **measured skeleton**
    (`fixtures/oracle/tns/card-skeleton.bin`, everything up to `</sp:auth>`), because
    the widget tree and several head attributes are binary. `PAGE_HEAD` — the
    text-only wrapper that rendered an empty page — is gone.
  - **A limit measured the hard way:** a row whose answer is `√2` (UTF-8) makes the
    software refuse the *entire* document — *"An error was found in the format of this
    document."* The device never writes a byte above `0x7F` in the card text; surds and
    `π` go into binary payloads. So the writer now leaves such rows out (a `shortcut:`
    comment says when to upgrade), and the app's saved documents open.
  - **A second bug the end-to-end run exposed:** the app's path prompt could not accept
    `:` or `\`, so a Windows path could not be typed at all and `ctrl+s` silently wrote
    a mangled file name into the working directory. The prompt now takes typed text.
  - **What is left of the item**: the *values* the device keeps binary — booleans,
    matrices, approximate floats, surds — are undecoded, so those rows cannot be
    authored yet; and one experiment is written but unconfirmed, writing a surd as
    `&#8730;2` (ASCII bytes, glyph from the XML parser). Both are named in
    `docs/spec/tns-format.md`.
  - Tests 340 → **345**, plus the `TIXC` round-trip test for the card. `clippy` and
    `fmt` clean.
  - **Superseded later the same day:** the "binary" values are text (`src/text.rs`), a
    row carries them (confirmed on the device 2026-12-06), and the page's shape is the
    `card` element, so the skeleton is gone too. See *State of knowledge — 2026-12-06*.

- **2026-12-05 — the five display divergences closed, and the oracle sheet finished.**
  The last capture session left five places where our display disagreed with the
  device, plus three display rules nobody had measured. All of them are now fixed,
  tested and in the corpus.
  - **`FixN` was the worst of them**: a `Fix` mode printed `0` for `0.000123456` — a
    nonzero value shown as zero. It now keeps the approximate dot (`1.`), goes to an
    exponent rather than a zero (`1.E-4`, `1.235E-4`), and stops at **twelve digits in
    all**, not twelve decimals (`1.41421356237`).
  - **`FloatN` shows N decimals below one**, not N significant digits —
    `0.000123456` is `0.000123` at Float6 and `0.000123456` at Float12 — and only
    reaches for an exponent when N decimals would print a zero.
  - **The plain `Float` mode is not `FloatN` with N = 12.** Writing the new rule broke
    two fixtures that had recorded `Float` correctly (`0.0001` → `1.E-4`), so the mode
    was measured again: `0.001` is decimal, `0.000999` is `9.99E-4`, and `0.0001` is
    `0.0001` at **Float6** but `1.E-4` at `Float`. The two modes judge the small end
    differently, and our `Auto` follows `Float`.
  - **The exact trigonometry is not degrees-only.** `arcsin(1)` is `90` / `100` / `π/2`
    in degrees, gradians and radians, and `sin(π/12)` is the same exact value as
    `sin(15°)`: a radian argument written as a multiple of π now reaches the same table
    the degrees use. `sin(π/13)` still stays symbolic, as it should.
  - **`irr` was wrong three ways, and the sheet found all three**: it took scalars where
    the device demands a list (`"Error: Argument must be a list"`), answered a fraction
    where the device answers a percent (`irr(-100,{110})` is `10.`), and its solver
    called the sign-change failure `undef` where the device names it.
  - **Three measured wordings now exist in code**: `"Error: Argument must be a list"`,
    `"Error: No sign change."`, and the finance inversions' exactness. `convert()` is
    **not** a function on the device — it echoes, and only the `▶` operator converts —
    so nothing was added for it.
  - **Two divergences recorded, not fixed**: the printed *form* of a surd product
    (`(√3−1)·√2/4` vs our expanded `(√6 - √2) / 4`) and the device's float noise
    (`tvmFV(…)` is `5.E-9` there, `0.` here). Fixing either is a design decision about
    normal forms and arithmetic, not a display bug.
  - Tests 338 → **340**, corpus 301 → **320**. `clippy` and `fmt` clean.

- **2026-12-05 — the card body is binary: a correction, measured.** The authoring gap
  was recorded twice as "the `TIXC` name table gets out of step because a literal `<` in
  card content starts a tag". It is not. The card body is **binary**, and a text model
  of it is simply the wrong model.
  > **Superseded 2026-12-05/06:** it is neither markup nor binary — it is text in a
  > token layer (`src/text.rs`), and the page's shape is the `card` element rather than
  > the tree. Read *State of knowledge — 2026-12-06* above; this entry is kept for what
  > it measured, not for its conclusion.
  - **Three measurements, all from `session1.tns`.** A text writer escapes `<` in
    content, yet `sp:entr` holds a literal `0x3C` (`mRow` + `fa 32 ca 7a 71 c2 a8 a7 3c 4a
    …`) — so that content is not text. Scanning the bytes as text registers 19 garbage
    names (`J\x8a\x8c\x1aO\x0e…`) after the real 17, and the `sp:auth` blob then uses
    escape ids up to `0x25` that no scan ever registers; a device would never emit
    either. And the blob mixes printable fragments (`&lt;`, `=&quot;1&quot;`,
    `Index=&quot;0&quot;`) with non-ASCII bytes, which is a binary tree with inline
    attribute strings, not escaped XML.
  - **What that closes and what it opens.** It closes the "name delimiter" theory, the
    stack sweep and the round-trip hunt: `Problem1.xml` cannot round-trip through a text
    encoder because it is not text. It opens the real job — decode the widget tree in
    `sp:auth` and the value payloads in `sp:entr`/`sp:exct` — and names the three
    experiments that get there: an opaque-payload expander proved by a byte-exact
    `Problem1.xml` round trip, a differential save that changes one row, and the card
    parser in `phoenix.dll`.
  - **No code changed, deliberately.** A prototype that copies the five payload-carrying
    elements verbatim leaves a clean 19-name table, but two names still leak, so the
    payload boundary rule ("a payload never contains its own closing escape") is not
    proved yet — and baking an unproved rule into the crate would trade a documented gap
    for a silent one. `page.rs`'s comment now states the measured reason instead of the
    old theory.

- **2026-12-05 — page layouts and the app switcher: the page can be split, and `home`
  lists the device's apps.** Two screens the shell had never drawn, both of them layout
  over state that already exists.
  - **A page is one to four panes** (`doc → Settings → Page Layout`, cycling
    1 → 2 → 3 → 4 like the device). A split page starts from the pair, so `Layout 2` is
    the Calculator beside the plot with no further choosing; three panes are one row,
    four are the device's 2x2. The pane the keys are on is outlined in the accent
    colour.
  - **The outline cannot lie.** It is worked out from the screen the keys are on
    (`apps().iter().position(|app| app.pane() == pane)`), not from a second "focused"
    field that could disagree with it — the field exists only to say which pane the next
    choice lands in.
  - **Both panes share one Calculator and one plot.** That is the honest reading of
    "layout over state the shell already holds": two Calculator panes are two views of
    the same history, not two histories. Splitting the state per pane is a different job
    and is not pretended here.
  - **The app switcher is the device's Home screen**: `home` opens it, Calculator and
    Graphs open in the focused pane, and Geometry, Lists & Spreadsheet, Data &
    Statistics, Notes, Vernier DataQuest and Python answer `"<name> is not built"` in
    the status strip rather than opening a blank page.
  - **The page bar moved out of the Calculator pane** into the screen, because it is the
    page's furniture rather than one app's: a split page draws one bar, as the device
    does, not one per pane.
  - **Driven, not assumed.** Screenshotted at 1, 2 and 4 panes and on the Home screen.
    One harness lesson, recorded because it cost time: a click's y on this window is the
    *client's*, and the frame is ~30 px above it, so a screenshot's y is not a click's y
    — the pad's `4` key answering a click meant for `7` is how that was found. Tests 335
    → **338**.

- **2026-12-05 — the number-format, angle and exponential batches captured; the corpus
  reached 300.** One session against the trial, one Document Setting changed at a time,
  every result read off the result column. Nine cases were added to `fixtures/p0.toml`
  (292 → **301**), and three of the session's findings are corrections to what we
  believed.
  - **`FixN` is not `FloatN`.** `Float6` is six *significant* digits (`2^0.5` →
    `1.41421`), `Fix3` is three *after the point* (`1.414`); at `Fix0`/`Fix3` a small
    value switches to E-notation (`0.000123456` → `1.E-4`, `1.235E-4`) and keeps the
    approximate dot (`1.`). `Fix12` still stops at twelve significant digits
    (`1.41421356237`).
  - **Display Digits and Exponential Format reach approximate values only.** `1/3`,
    `22/7`, `123456789` and `sin(45)` print the same at `Float2` and `Fix12`; an exact
    integer ignores Scientific too. Engineering always shows an exponent, `E0`
    included, while Scientific trims trailing zeros (`1.5E0`, not `1.50000E0`).
  - **The exact trigonometry is not degrees-only.** `arcsin(1)` in Radian is `π/2`, and
    `sin(π/12)` is `(√3−1)·√2/4` — unexpanded, where the `sin(15)` capture recorded the
    same value expanded. Our engine answers `1.57079632679` and `sin(π / 12)`, so this
    is now a named code gap rather than an unmeasured corner.
  - **Our `Fix` display has a bug the capture exposed:** `0.000123456` at `Fix3` prints
    `0.000` and at `Fix0` prints `0` — a `Fix` mode must never print a bare zero, and
    ours loses the value entirely. Recorded in `display.md` with the rest of the
    divergences (the dot, the 12-digit cap, and `Float` using E-notation where the
    device prints decimals).
  - **Driver lessons, so the next session is not the same fight.** Opening Document
    Settings from the *status bar* works with one click, but every click after it dies
    if a modal is open — `EnumWindows` for a "Choose a language" dialog I had opened by
    mis-clicking a menu item is how that was found. In the dialog, a combo is set by
    clicking its arrow and then a *list item* (not `ENTER`, which can close the dialog
    without applying), and `OK` is a coordinate, not the default key.

- **2026-12-05 — the page's furniture and the drawn radical are the device's, measured.**
  Two things were still the app's by admission: the radical's proportions were
  eyeballed, and the page furniture was a desktop card. Both are now measured off the
  running trial and drawn.
  - **The radical was the wrong shape, not only the wrong size.** Typed `sqrt(2)`,
    `sqrt(x^2+2x-5)` and `sqrt(1/2)` into the software and measured the signs at 200%
    and 400% zoom: 20, 27 and 45 device px tall; 6 px wide; the stroke and the bar 1 px
    each; the hook a **fixed** 7.5 px, so it sits at 0.62 of the height over `√2` and
    0.72 over a raised exponent; the rising stroke within 7° of vertical. Ours was at
    21° and 1.7× too short, which is why it read as a wide chevron.
  - **The measurement found a real layout bug.** Over a raised exponent the sign grows
    but our radicand stayed top-aligned in it, so the extra height hung *below* the
    sign. The device keeps the bar 6.5 px above the caps over `√2` and 14 px above
    them over `√(x²+2x−5)` — the radicand sits at the **bottom** of the box, and the
    growth goes above the maths. That is `.justify_end()` plus a `min_h` on the body.
  - **The growth is not linear in rows.** A raised exponent adds 0.7 of a cap, a
    stacked fraction 2.5: `radical_height` is fitted through the three measured
    heights, and a test pins them.
  - **The page bar is the handheld's furniture:** 23 px of `#363636` with the 30 px
    white `1.1` tab, the document's name centred (`*` when unsaved — it moved out of
    the status strip, along with the angle pill, because the bar carries `RAD` there),
    and the green battery behind its near-white outline.
  - **Row metrics are the device's:** 32 px minimum, 6 px in from the left and 10 px
    out from the right, and **no rules at all** — the alternating shading is the only
    separator the device draws.
  - **Captures recorded, not remembered:** `fixtures/oracle/screens/device-page-header.png`
    (150%) and `device-radical.png` (200%, holding all three radicals), plus a
    regenerated `shell-maths.png`; `docs/spec/display.md` carries the table of numbers.
  - **Driven, not assumed.** Every number above came from typing into the trial and
    measuring its own screen, and the drawing was checked the same way — the three
    radicals in the app's history, screenshotted, then measured pixel by pixel against
    the device's. Tests 334 → **335**, `clippy` clean.

- **2026-12-05 — the entry line became the device's: drawn maths, real boxes, a caret
  in the maths.** The display layer was rewritten against the handheld, and the reason
  it had never looked like the device turned out to be three bugs, none of them in the
  maths.
  - **The line never drew at all.** The maths-or-characters choice lived in an `if`
    inside the content closure, which NSH builds **once**: on an empty line it answered
    "characters" at startup and stayed answered. Moving it into `when(...)` was not
    enough either — a `when` branch is made again **only when its condition flips**, so
    the line froze on `1` while the model held `123` (proved by pressing `enter`: the
    history row printed `123`). `entry_line` is now a single `dynamic(...)` region, the
    primitive the history, variables and catalog lists already use.
  - **Boxes are places in the line, not glyphs.** Templates leave the device's `◻` in
    the text (`Template::text`), the cursor lands on the first one, typing over one
    *fills* it (`State::over_box`), and a digit typed in a root's notch becomes the
    degree it stands for (`4` over `◻√(` is `⁴√(`). `x²` inserts `^2` and leaves the
    cursor past it; `xⁿ` inserts `^◻` and, with nothing under it to stand on, a box for
    the base as well (`◻^◻`, cursor in the exponent) — measured on the running app,
    including that the base box can then be clicked and filled.
  - **The layout knows what a box is.** `MathBox::Slot` is a box the line has (drawn
    dashed, clickable: a press puts the caret at its place in the text), `Blank` is the
    box the *picture* invents for an operator side with no value yet (drawn the same,
    but not a place — which is what stopped an invented base box stealing the real
    exponent box's click), and `Caret` is the caret standing in the maths.
  - **The radical sign is drawn, not typed.** A font's `√` is a chevron at 18 px, which
    beside a box reads as a check mark; it is now a canvas stroke — hook, rising stroke,
    and a tip that ends on the bar — sized from the radicand's row count. The bar is the
    body's top border, and the sign's tip now meets it.
  - **A half-typed line still draws.** `layout_entry` repairs for the picture only:
    unclosed brackets are closed, an empty group takes a box, and a side of an operator
    with no value is a box. The grammar is untouched — this is display, not parsing.
  - **The caret can stand anywhere in the maths.** `layout_caret` cuts the innermost
    bracket holding the caret, or the *value* it stands in when no bracket does, and
    splices the caret into the shape parsed around it: `√(0|)` keeps its sign and bar,
    `1÷|34` stays a stacked fraction, `√(2+|3)` drops the invented box the caret itself
    occupies. The display's order is now: whole line with the caret in place → caret
    spliced into the shape → whole line with the caret after it → characters (only for
    text that makes no tree at all).
  - **The caret blinks** — 530 ms, a `set_interval` on a signal that the line's build
    owns — and a box's caret blinks inside the box.
  - **Two printing facts taken off the software's own screens**
    (`fixtures/oracle/screens/approx-mode-and-errors.png`, `fix2-exact-vs-approx.png`):
    the device prints multiplication as a middle dot (`2·3`) and writes lists, matrices
    and arguments tight (`{1,2,4}`, `[1,2;3,4]`, `max(1,2)`). Both are the display's now
    — the second one is also what the software writes in its own `.tns` text, so the
    list fixture and the screen agree.
  - **Implied multiplication became its own operator.** `BinOp::Implicit` is produced by
    the parser for a factor with no sign in front of it, and multiplies exactly like `*`
    (evaluator, eigen, and `SortD List1`, which reaches the command as a juxtaposition).
    The *screen* draws it with no sign (`2x`, `3√2`, `2(3+4)`), while `2*3` keeps its
    sign. The text printer deliberately does not follow the screen here: it prints
    `2 * x` so that a printed answer still reads back as the same tree — `100(1e-4)`
    tight-printed became `1001e-4`, which is a different number, and the round-trip
    golden caught it.
  - **Driven, not assumed.** Every piece was checked on the running app by screenshotting
    its own window: `123` typed live, the `xⁿ` boxes, click-a-box-then-type,
    `3√(0)` with the caret inside the radicand, `1÷34` with the caret in the
    denominator, `2 + 3` from the pad, and the shipped `release-fast` binary in `dist/`.
  - Tests 326 → **334**. `clippy` clean.
  - Two shortcuts recorded instead of hidden: the placeholder names the grammar reads
    are plain names (`_s`, `_b`, `_k`), so a user variable literally named `_s` would
    draw as a box — the comment on the constant says when to give the parser a box atom
    of its own; and the radical's proportions are eyeballed at one size, not measured
    off the photograph.

- **2026-12-04 — `Intersect` steps between crossings, and a doc that lied is fixed.**
  The version shipped an hour earlier named only the leftmost crossing, which is half
  the device's behaviour: `x^2` and `x+2` cross twice.
  - **The scan finds all of them.** `find_crossing` became `crossings`, which walks the
    view and bisects *every* sign change, de-duplicating a crossing the next step finds
    again. `Graph::crossings` exposes the list and `Graph::crossing` is which one is
    showing.
  - **The pad steps, and only then.** With an intersection showing, left and right move
    the selection and re-answer; otherwise the arrows keep the trace and pan behaviour
    they had. The view does not pan while an answer is showing, which the test pins by
    comparing the window's width before and after.
  - **The plot shows what is being counted**: a ring on every crossing, the selected one
    filled. `1 of 2` in the strip plus two rings on the graph is the whole answer; a
    count with one mark would be worse than neither.
  - **Changing a curve forgets a selected crossing**, because an index into a list of
    crossings is a fact about two particular curves.
  - Verified on the running app: `x^2` and `x+2`, `intersect` → `1 of 2 at x = -1`,
    right arrow → `2 of 2 at x = 2` with the filled ring moved and the window unchanged.
  - **Also fixed, and it was mine:** `key.rs`'s module doc still claimed row/column
    coordinates were recorded there and wanted confirming. They were removed when the
    layout moved to `pad.rs`; the note was not. It now says what the crate is (what each
    key *does*) and where the layout lives.
  - Tests 319 → **326**.

- **2026-12-04 — three of the five remaining items closed: the pickers, the graph
  extras, and the polish.** Each was driven on the running app before it was called
  done, and each found a bug worth more than the feature.
  - **`menu` and `trig` are screens now.** Both are pickers over data a crate already
    had — `Command::ALL`, and the library's trig family — so neither can offer a name
    the engine does not answer; that invariant is a test. The trig list uses the
    engine's own spellings (`arcsin`, not `asin`), which the test caught as a guess.
    Driving it found the real flaw: a row inserted `sin(` and left the line **one
    character from a syntax error**, so enter answered one. A row now inserts the call
    closed with the cursor inside, and the catalog's insertion was fixed the same way.
  - **`Intersect` and a trace cursor.** `tab` switches the entry line between `f1` and
    `f2`; `Intersect` needs `f2` and says so when there is none. The trace cursor is a
    vertical line the pad moves once a trace shows, a hundredth of the view per press.
    `study-calc-graph::intersect` needs a *bracket*, and a view can hold several
    crossings with both ends on one side (`x^2` and `x+2` over the standard window are
    both positive at ±10), so the view is scanned first — the same shape `zero` already
    needed.
  - **The bug this pass earned:** in the Graphs pane `+`, `−` and `=` zoom, so **`x+2`
    could not be typed at all** — `+` zoomed and the entry became `x2`, a name rather
    than a function. The line now wins while it has text and the pad keeps the view
    when it does not; both halves are tested.
  - **Polish.** The history is a scroll view over *every* row (`visible()` also gained
    the ten-row cap it never had — without it the "window" was whatever remained of the
    history, which the new test caught). The catalog and both pickers scroll instead of
    stopping at forty. The plot's axes carry numbers, drawn with canvas `fill_text`, and
    a tick is a scale (`4.47`) rather than an answer (`4.466667`), so it has its own
    `axis_label` formatter.
  - **A harness lesson worth keeping:** `SendKeys` cannot type `+` (it means Shift), so
    a harness that "types `x+2`" is really typing `x2` and will verify the wrong thing.
    Real virtual keys are the only trustworthy path here.
  - Tests 297 → **318**, `fmt` and `clippy` clean. Commits `784c4fd`, `42cdb9a`,
    `4d59821`.

  **`Intersect` now steps, which it did not at first.** The first version reported the
  leftmost crossing and stopped, which is half the device's behaviour: `x^2` and `x+2`
  cross twice and only one could ever be named. It now scans the whole view, says
  `1 of 2`, marks every crossing on the plot (the selected one filled) and gives the
  arrows to the stepping — the view does not pan while an intersection is showing.

- **2026-12-04 — the app owns a document, and a save no longer loses work.** The gap
  the plan called its biggest is closed: `ctrl+s` writes a `.tns`, `ctrl+o` reads one
  back, `ctrl+n` starts a new one, `ctrl+shift+s` saves under another name, and the
  pad's own `save` key does what its legend says. The status strip shows the name, an
  `*` for unsaved changes, and what the last save or open did.
  - **Three new modules, one job each.** `study-calc-tns::doc` authors `Document.xml`
    — the settings in the software's own element order, measured from a file it
    wrote. `study-calc-tns::page` holds a problem page in one of two states,
    *authored* (wrapper, no rows) or *preserved* (the stored bytes, untouched).
    `study-calc-tns::session` is the join: read gives settings plus page, write emits
    both entries. `study-calc-ui::document` bridges the app's `Settings` to the
    file's — exhaustively, both ways, so a field added on one side fails to compile
    until it is handled.
  - **The old "card body" puzzle was miscast, and this settles it.** It was never the
    tag escape. A row's `<sp:entr>` carries TI's **binary expression encoding**: the
    early rows of `session1.tns` hold plain text (`8^(1/3)`), later ones hold bytes
    such as `mRowú2Ê…` that contain literal `0x0C`, `0x0E` and `<`. No text
    encoder can survive that, so the fix is a boundary rather than a rule: a page read
    from a file keeps its stored bytes and is re-deflated untouched. That is why a
    save preserves entries this project cannot decode.
  - **Verified against the real software, both directions.** A new document the app
    wrote opens in TI and shows an empty page
    (`fixtures/oracle/screens/writer-app-newdocument-opened.png`); a document opened,
    re-saved and re-opened keeps its settings and every row
    (`writer-ours-session-opened.png`, fixture `fixtures/oracle/tns/ours-session.tns`).
    On the running app: `6*7`, `ctrl+s`, typed `out-app.tns`, `enter` → status
    `saved out-app.tns`, asterisk gone; `ctrl+o` on that path → `opened out-app.tns`.
  - **One NSH gap found the hard way, worked around rather than hidden.** The platform
    file dialog needs a control layer a Rust-only window does not have: the request is
    sent and the `Answer` never resolves — silence, not an error (log shows the
    request, then nothing). Open and save-as are therefore an in-app **path prompt**
    typed with the same keypad, which also makes the flow testable without a window.
    Marked `pending:` for an upstream report beside the numpad one.
  - Tests 297, `fmt` and `clippy` clean.


- **2026-12-04 — the keypad is the device's layout, measured rather than guessed.**
  Asked to make the pad match the handheld, and the honest way was to measure rather
  than eyeball: `.oracle/keys_measure.py` finds the light key rectangles inside the
  black body, and every position below comes from that pass.
  - **Three things the old table had wrong.** The top band is **three columns**
    (`esc`/`save`/`tab` · touchpad · `on`/`doc`/`menu`), not one row. The number
    block is a **3 × 4 digit grid** with `0`, `.` and `(−)` on the bottom row —
    `0` is the *leftmost digit column*, not a centred key. And **two keys share one
    cap** five times over: `=∣trig`, `^∣x²`, `eˣ∣10ˣ`, `catalog∣{}`, `×∣÷`, `+∣−`.
  - **The model that expresses it is a band of cells**, each a whole cap, a half
    (drawn against its partner with a rule between), a gap that pushes a row into
    the device's columns, or a wide key for the space bar. `pad.rs` holds the bands
    and the tests that make them meaningful: every `Key::ALL` entry reachable, the
    halves always paired, the digit grid 12 keys, the stagger on the last letter row.
  - **`enter` is drawn twice, and that is the device.** The number block's wide
    `enter` and the letter block's `↩` are two physical keys for one function, so
    `Key::ALL` keeps one variant and the pad test allows exactly that one duplicate.
  - **Two real bugs the screenshot caught, worth recording.** The device is *black*;
    using the theme's `muted` for keys made the pad turn into the background in the
    light theme and vanish entirely. And `catalog` wrapped inside its half cap,
    which reads as two keys — legends now shrink to fit and never wrap.
  - **The blue second legends are there**, and they live on `Key` rather than in the
    shell: `second_legend()` is what `ctrl` turns each key into (`save`, `clear`,
    `CAPS`, `sto→`, `≠ ≥ ▸`, `ln`/`log`, `∞β°`, `capture`, `ans`, `≈` …), read off
    the same photograph. `Key::legend` is what the key *types*; the two are kept
    apart because a legend is not an action. Two tests pin all 21 of them and assert
    that digits and letters have none — an invented second legend would be a promise
    the handheld does not make.
  - Verified on the running app by clicking real pads: `4`, `2`, `2`, `enter` →
    `422` in the history. Screenshot refreshed:
    `fixtures/oracle/screens/shell-pad-keys.png`. Tests 253, `fmt` and `clippy` clean.
  - **Then a regression the user caught, and it was painting changing what is
    clickable.** After the legends went in, each cap became a *column* of two
    children (legend, then cap), and the wrapper around them took the pointer press.
    Clicking any pad key left the wrapper holding the mouse, the window's keyboard
    focus went with it, and **every later keystroke was dropped** — arrows,
    Backspace, digits. Measured both ways on the running app: at `e66ff7e` a click
    followed by keyboard input loses the input; with the wrapper
    `PointerEvents::BoxNone` the same sequence works (`5` clicked, then `8` typed →
    `758`, then `left`+`backspace` → `7|8`). Two tests in `keys.rs` now pin the shape
    of the repair, because this class of bug cannot be seen in a screenshot.
  - **And the pad had grown too wide for its window**: the letters' last column,
    the `↩` key and the space bar were clipped. Seven letter columns at the digit
    pitch is the same width the number block's five columns take, which is what the
    photograph shows; `LETTER_W` is now derived from `PAD_W` instead of being a
    guessed 35 pt.
  - The blue legends also gained their behaviour while this was in hand: `ctrl`
    answers `ln(`, `log(`, `√`, `ⁿ√`, `[`, `]`, `sto→` and `clear`, and the symbol
    menus (`∞β°` constants, `(−)` answer, `catalog` bases, `?` units, `÷` fraction)
    open a picker whose every entry is tested to parse. The two legends with no
    grammar behind them — `≠ ≥ ▸` (no relation operator) and `"a"` (no text type) —
    answer `NotModelled` with the reason instead of opening an empty menu.
    Tests 253 → **258**.

- **2026-12-04 — the `TIXC` card escape is solved, and the stack model was the bug.**
  The previous entry named `FUN_1808e1e20` as the place to read instead of sweeping
  more models, and that was right. Decompiled it and its three helpers
  (`FUN_1808e2470`, `FUN_1808e2560`, `FUN_1808e25f0`; dump kept in
  `.oracle/tns-helper.c`) and the rule is nothing like a path or column encoding:
  - **A tag's *name* is escaped, once it has been written in full.** `0x0C <id>` opens
    (`<name`), `0x0E <id>` closes (`</name>`), one id table shared by both, ids handed
    out in document order on first **literal** appearance. Not a stack: nothing is
    popped, so a name keeps one id for the whole document.
  - **A bare escaped opening tag has its `>` implied.** That single fact is what broke
    every earlier decode — the tag opened, the `>` was never written, and a
    closing-tag-only model had no way to account for it. Confirmed against the
    device's own token test: it ends a tag token on space, `/` or `>` only.
  - **Attributes are never escaped.** `0x0F` appears 3 times in 6489 bytes and is
    device-internal; `<sp:ctxt ang="1" cplx="1" comp="1"/>` is written literally.
  - **The dictionary is exactly the plan's table** — `prob, sym, card, isDummyCard,
    flag, wdgt, sp:mFlags, sp:value, sp:auth, sp:erow, sp:entr, sp:exct, sp:rslt,
    sp:warn2, sp:disp, sp:full, sp:ctxt` (ids 0–16) — so the earlier table was right
    and only its *use* was wrong.

  `src/tixc.rs` is rewritten on the measured model: 29 tests, `Document.xml` still
  687 → 1140 → 687 byte for byte, and `Problem1.xml` now expands **cleanly**
  (6489 → 7713, no unresolved escape) where it used to leave tags open.

  **What is still open is smaller and now honestly pinned.** `Problem1.xml` does not
  compress back to its stored bytes (6479 of 6489). The residual diff is entirely in
  the card's `sp:auth` blob and has one cause: with the device's delimiter, a literal
  `<` following an escaped opening tag inside card content starts a tag, so bytes
  after it register as names the device never registered (measured: the encoder gains
  five junk entries such as `J\x8a\x8aO\x0e\n\x0c\x0browDim…`). Reads are unaffected.
  A test now asserts the gap rather than papering over it, so closing it shows up as
  a test change. Tests 250 → **251**; `fmt` and `clippy` clean.

- **2026-12-04 — the `0x0C` escape: the dictionary is solved, the nesting is not.**
  *Superseded the same day — see the entry above. The "nesting" was an artefact of
  reading `0x0C` as a closing-tag escape; it is an opening one, with its `>`
  implied. Kept because the measurements are still the evidence for the dictionary.*
  Started on "give the app a document" and stopped at the wall both halves share.
  What is now **known**, all measured on `Problem1.xml` of `session1.tns` (47 rows):

  - **A Calculator page's entries are behind `0x0C`.** The rows are
    `<sp:erow><sp:entr>…</sp:entr>…</sp:erow>`, but only the *first* row is written
    literally — every later one is abbreviated. So "open a document and see its
    entries" is not parsing on top of the reader, it is the same decoder the **writer**
    needs. One piece of work, two features.
  - **The id → name table is solved, and it has no offset.** The id is the index of
    the tag name in order of first literal appearance, counted from zero. In this file:

    | id | name | escapes |
    | --- | --- | --- |
    | 9 | `sp:erow` | 94 |
    | 10 | `sp:entr` | 94 |
    | 11 | `sp:exct` | 94 |
    | 12 | `sp:rslt` | 180 |
    | 13 | `sp:warn2` | 94 |
    | 14 | `sp:disp` | 94 |
    | 15 | `sp:full` | 78 |
    | 16 | `sp:ctxt` | 47 |

    Ids 0–8 (`prob`, `sym`, `card`, `isDummyCard`, `flag`, `wdgt`, `sp:mFlags`,
    `sp:value`, `sp:auth`) and 17 (`J`) are never escaped — they only ever appear
    literally. This is a **different scheme from Luna's** (`last_tagid`: one id per
    *opening*, which is what our own `tixc` implements for `0x0E`), and it is why
    porting Luna's model never had a chance here.
  - **The nesting is not XML nesting, and this is the open problem.** Decoding a row
    with the table above:

    ```
    ⌜12⌟  sp:rslt
      ⌜13⌟ {} ⌟13⌟      sp:warn2  … correctly closed
      ⌜14⌟ 4  ⌟14⌟      sp:disp    … correctly closed
      ⌜15⌟ 4  ⌟15⌟      sp:full    … correctly closed
      ⌜12⌟ 0x10 " ang=\"1\" …/"   an ancestor *re-opened* while still open
    ⌟9⌟                   one close, then straight into the next row
    ```

    An ancestor reappears without being closed, and a row ends with one close where
    three are missing. Under a strict stack that costs **56 mismatches and 94 tags
    left open** — every offset from −8 to +8 and both directions were swept, and
    nothing reaches zero. So this is a *path or column* encoding, where reopening a
    sibling implies closing the previous one and the closing of ancestors is elided.

  - **Correction to the previous entry.** It called this "bounded" because a
    well-formedness check would settle it. That was wrong twice: the well-formedness
    check is the wrong test (no strict-stack model can pass it), and the search space
    includes "is this a stack at all?", which the evidence now answers *no*.
  - **The right test.** Expand, then compress with our own byte-exact encoder and
    require **the exact input back**. That check is decisive and self-contained, and it
    is the one to build first — before any more models are guessed.
  - **Where to read instead of guess.** `FUN_1808e1e20` in `phoenix.dll` was already
    identified as the `TIXC` state machine that rewrites XML into this form on the way
    in; its decompilation in `.oracle/tns-functions.c` is where the nesting rule will
    be written down, and it is cheaper than sweeping models.

  Nothing in the code changed this pass. The app still has no document, and that stays
  first in Next actions with this decoder named as its blocker.

- **2026-12-04 — the responsive layout, fixed: the bug was which view was measured.**
  The previous pass blamed NSH and was wrong about the cause. `on_layout` works; what
  did not was *where it was read*. A view sized by its content reports the width of
  that content — the screen and keypad added up — so the measurement was always ~920
  and the layout always chose "wide", whatever the window did.
  - **The fix is three small things:** measure on a view with `w_full`, so the bounds
    are the window's; keep the width in a signal; and choose between the row and the
    column in a `when(...)` region, which re-makes the choice when the signal moves
    (an `if` in the content closure is decided once — the same trap as the Variables
    screen).
  - **The column layout scrolls**, because stacked the screen and keypad are taller
    than a phone. Without that the keypad would still be clipped, just vertically.
  - Verified both ways on the running app: 1180 × 700 is screen-beside-keypad, 560 ×
    900 puts the keypad underneath in a scroll view, and widening again returns to the
    row. Screenshot: `fixtures/oracle/screens/shell-narrow.png`.
  - The earlier entry's two "NSH limitations" are corrected here: `flex_wrap` is not
    needed, and `on_layout` was never at fault. Worth the correction — leaving a wrong
    cause in the plan is worse than leaving the gap.
  P6's three acceptance lines are now met. Tests stay at **250**.


- **2026-12-04 — Settings, `dy/dx`, and an honest failure on responsiveness.**
  - **Settings** (`doc` on the keypad, where the device keeps it): the four rows the
    device shows — Angle, Calculation Mode, Display Digits, Base — each cycling its
    value on a press. `Calc::cycle` and `setting_rows` are tested, including that
    cycling comes back round, and that changing the angle changes the next answer.
  - **`dy/dx`** joined the Analyze bar, reading the slope at the middle of the view.
  - **Responsive: tried twice, failed both times, and the reasons matter.**
    `on_layout` looks like the answer and is not — the content closure is built once,
    so the measured width never reaches it (the same shape as the `when` bug from the
    Variables screen). `flex_wrap` on a `w_full` root is the second attempt: it does
    not move a fixed-width child onto the next line in this build, so at 560 px the
    keypad stays beside the screen and is clipped. Both are recorded in the P6
    section rather than left as "not done", because the next person will try exactly
    these two.
  - The rest of the layout did improve: the root is `w_full`, the screen and keypad
    no longer overflow their column at desktop widths.
  Tests 247 → **250**.


- **2026-12-04 — 2D maths, the catalog, and the Analyze menu.** Three of P6's five
  remaining items, each built the same way: the shape decided in a tested module, the
  shell only drawing it.
  - **2D maths** (`mathbox.rs`): an `Expr` becomes a `MathBox` tree — stacked
    fractions, lifted exponents, radicals with a vinculum and a degree in the notch —
    and the shell turns that tree into views. Fractions are a column with a
    one-pixel rule, powers are a row whose exponent is smaller and lifted, radicals
    are the sign with a rule over the argument. Tested as a tree (10 cases), because
    "the fraction is three rows" is a fact and "the text has a slash" is not.
    The history, the entry line and the answers all use it, and a store keeps its own
    sign (`3 → x`, not the product the evaluator folds it into).
  - **The catalog** (`catalog.rs`) lists every function the engine has — from
    `study-calc-eval`'s own registry, so the menu can never offer something that
    answers `unknown function` — filtered as you type, `enter` inserting `name(`.
  - **The Analyze menu**: `trace`, `zero`, `min`, `max` under the plot, answered by
    `study-calc-graph`. A zero is found by scanning the view for a sign change and
    bisecting it, because the whole view is the bracket and a view can hold several.
  - **Two NSH lessons, both from screens that looked broken and were not:** a
    `when(...)` nested inside another's `otherwise(...)` renders nothing, so the panes
    are siblings; and `.children(rows())` is evaluated once, so a list that follows a
    filter needs `dynamic`. The blank screenshots in between were the window sitting
    behind the editor, not a bug — worth checking before believing a capture.
  Tests 226 → **247**. Screenshots: `shell-maths.png`, `shell-catalog.png`,
  `shell-graph-analysis.png`.


- **2026-12-04 — the Graphs app, and a focus trap it exposed.** v1 is Calculator
  *and* Graphs, and the shell drew no plot; it now does.
  - **`graph.rs` holds the page's state and nothing else**: the plotted `Expr`, the
    `Window`, and the pan/zoom/`ZoomFit` arithmetic. Seven tests, no window.
  - **The shell paints it with a canvas** — grid, axes and the sampled curve, with a
    **break in the path where the function has no value**, which is what stops `1/x`
    from being drawn straight through its pole.
  - **Tabs switch app** (`Calculator` | `Graphs`), which is the device's Home screen
    in miniature; typing `x^2/4` and pressing enter plots the parabola, and the
    four-way pad pans while `+`/`−` zoom.
  - **A real focus bug surfaced:** NSH gives Return and Space to whatever control has
    keyboard focus, so clicking any pad button and then pressing Enter re-pressed that
    button instead of running the calculator. Every pad button and tab now sets
    `focusable(false)` — a calculator's keys are for the pointer or the keyboard, never
    for Tab, and Return must never re-fire one.
  - Also fixed on the way: the `Graphs` pane swallowed every key it did not
    special-case, so typing a function did nothing; it now falls through to the
    keypad.
  Screenshot: `fixtures/oracle/screens/shell-graphs.png`. Tests 216 → **226**.


- **2026-12-04 — P6's parity line is met, and the check found a hole in the app.**
  Built `tests/ui_parity.rs`: every golden in `fixtures/*.toml` runs through
  [`Calc`] — the app's own model — instead of `evaluate_str`. It failed on seven
  cases immediately: `∫`, `Σ`, `∏`, `lim` and `seq` answered `unknown name: x`,
  because the app never routed commands to the algebra system. The CLI had that
  routing and the shell did not, so **calculus did not work in the app at all**.
  - Fixed at the shared layer rather than in the shell:
    `Variables::evaluate_with` takes a `Cas`, and `Calc` now discovers Giac the way
    the CLI does. `seq(k^2,k,1,5)` → `{1, 4, 9, 16, 25}` in the running app.
  - `Calc`'s equality ignores the algebra system — it is a handle to a subprocess,
    not something the screen shows — so the signal still updates on real changes.
  - The parity test is the point: it is the acceptance line turned into a check, and
    it earned its keep on the first run.
  - Also recorded honestly in the P6 section: the acceptance table shows parity
    **met**, and the phone-sized viewport line **not met** — the panes are fixed at
    430 × 560 px. P6 stays open.
  Tests 215 → **216**.


- **2026-12-04 — the variables screen.** `var` used to show `[vars not built]`; it
  now lists `a`–`z` and what they hold, in the device's own order, and picking a
  letter inserts that name and returns to the entry line — which is what the
  handheld's `var` screen is for. Screenshot:
  `fixtures/oracle/screens/shell-variables.png`.
  - **The shell had a real bug the pane exposed:** `screen()` chose its child with a
    plain `if`, so the pane was decided once when the element was built and never
    again — the status strip changed while the screen did not. It is now a
    `when(...).otherwise(...)` region, which is what makes a pane switch reactively.
    Worth recording because it is the general shape of the mistake: any decision
    that reads a signal during construction rather than inside a region will freeze.
  - Four tests cover the screen: it lists what is stored, a letter picks a variable
    that exists, a letter does **not** type the name of one that does not, and
    `esc` leaves.
  Tests 211 → **215**.


- **2026-12-04 — every key on the keypad, checked against the device.** The pad was
  a simplified subset; it now draws every physical key the CX II CAS has, laid out
  band for band from the photograph.
  - **The hand-maintained coordinate table is gone.** `Key::position()` had no
    consumer and was the thing that kept colliding, so the layout moved to
    `study-calc-ui/src/pad.rs` as a table, with the tests that make it meaningful:
    every key in `Key::ALL` appears **exactly once**, and nothing outside the matrix
    is drawn. That is the guarantee worth having — a key on the handheld the app
    does not draw is behaviour the user cannot reach.
  - **Reading the photograph corrected the matrix.** A CX II CAS has **no `2nd`
    key** — its blue legends are `ctrl`'s — so `Second`, `Clear` (the blue legend of
    `del`) and `Home` (not on this model at all) came out of `Key::ALL` and are
    documented as legends rather than keys. New keys the enum had missed went in:
    `save`, the touchpad's centre click, `π`, `?!`, the units key, the space bar, the
    templates key, and `eˣ`/`10ˣ`.
  - **`ctrl`+`var` now types `→`**, because that is where the device prints `sto→`.
    With the space bar also present, the pad alone can type `3 → x` and then `x^2`.
  - Verified on the running app: `1/3` → `1÷3 → 1/3`, `9*9` → `81`, with the whole
    pad visible. Screenshot: `fixtures/oracle/screens/shell-pad-keys.png`.
  - Not resolved, and recorded: the model reaches the blue legends through a latched
    `Second`, which a CX II does not have. The pad's `ctrl` covers the ones that
    matter today; unifying the two is a state-machine change, not a layout one.
  Tests 207 → **211**.


- **2026-12-04 — `+` could not be typed, and the reason is how NSH matches keys.**
  Reported as "+ * / - don't work". Two separate causes, found by reading the
  platform's own key mapping rather than guessing:
  - **`+` was spelled wrong and collided.** NSH matches a binding against the
    **virtual key** plus the modifiers held, so on a US layout `+` is the `=` key
    *with Shift*. The table said `plus`, which NSH resolves to the unshifted `=` —
    the same keystroke as the `=` binding — so one press ran two handlers and the
    key the user meant never matched. Fixed to `shift+=`.
  - **Numpad operators are unreachable, and that is upstream.** NSH's
    `Key::from_virtual_key` has the keypad digits but not `Multiply`/`Add`/
    `Subtract`/`Divide`, so those return `None` and no binding can ever fire.
    Recorded at the top of `keys.rs` and in the P6 section rather than left to be
    rediscovered.
  - **A test now catches the class of bug that caused it:** `no_two_spellings_mean_the_same_key`
    parses every binding with NSH's own parser and fails if two name the same
    keystroke — which is exactly the `plus`/`=` collision. A second test asserts the
    five Shift-typed operations are spelled `shift+…`, since spelling them as the
    character is the same trap.
  - Verified on the running app with **real key events** (`VK_OEM_PLUS` + Shift, not
    synthetic text): the entry line shows `1+2`. Worth recording that `SendKeys`
    cannot be trusted for this — `{+}` produced nothing while a genuine key-down did,
    so a harness result here is only meaningful if it sends virtual keys.
  Tests 205 → **207**.


- **2026-12-04 — the shell takes the real keyboard.** It was click-only; now every
  digit, operator, letter and arrow key reaches the same `Calc::press` the keypad
  buttons call, which is what makes *"keyboard + click parity"* checkable rather
  than aspirational.
  - **The mapping is a table in `src/keys.rs`, and it is tested.** NSH names keys by
    the **US layout**: a shifted character is written `shift+8` (`×`) and the plus
    key is `plus`. An unparsable spelling panics at startup, so a test parses all 60
    bindings with NSH's own parser before the app ever draws — a typo now fails
    `cargo test` instead of taking the window down.
  - **Two keys are not device keys and are honest about it.** `backspace` deletes
    backward (`Calc::backspace`, because the handheld's `del` only goes forward), and
    `space` exists because the grammar needs one: `:=x 5` is a store, `:=x5` is a
    name. Typing `:` and `=` makes the keyboard form reachable, and `shift+enter`
    types the device's own `→` so the handheld spelling works too.
  - Verified by driving the built app: `1/3` → `1÷3 → 1/3`, `3`+`shift+enter`+`x` →
    stores, `x^2` → `9`, `2×4` → `8`, `x÷2` → `3/2`. (That screenshot was replaced by
    `shell-maths.png` once the history became 2D.)
  - One harness note worth keeping: the window must be **clicked** before synthetic
    keystrokes land — Windows refuses a background process's foreground switch, so
    `SetForegroundWindow` alone types into whatever was in front.
  Tests 199 → **205**.


- **2026-12-04 — P6 started: the shell runs and evaluates.** `study-calc-ui` is a
  real crate, and `cargo run -p study-calc-app --bin study-calc-ui` opens a window
  with a screen pane and the CX II CAS keypad. Clicking `1`, `÷`, `2`, `enter` puts
  `1÷2 → 1/2` in the history; a syntax error renders in the error colour; the strip
  reads `RAD AUTO 0 var` and follows the store.
  - **The split is the point.** `src/calc.rs` holds every rule — entry line,
    history, error rows, scrolling, the store — and is tested with no window at all
    (12 tests). `src/shell.rs` only draws that and feeds it `Key`s, so there is still
    no behaviour that exists only in the UI, which is what P6's acceptance line
    demands.
  - **`2nd`+`var` types `→`**, because the device prints `sto→` above that key. That
    one addition is what makes `3 → x` typeable on the keypad, and it is a test in
    the keypad crate rather than a UI special case.
  - **Three NSH lessons, recorded so they are not re-learned:** the component and
    window wiring is not the risk — a plain `text("hello")` rendered first try; what
    collapsed the layout was `flex_1` inside content whose size the window does not
    resolve, so the screen pane now carries its own width and height; and
    `PrintWindow` cannot capture an NSH window, so verifying a frame means copying
    the real screen region.
  - **Not built, and named in the status strip rather than swallowed:** opening
    `menu`/`home`/`catalog` shows `[menu not built]`; there is no keyboard input (keys
    are clicks), the entry line is plain text rather than 2D maths, and the Graphs
    app has no on-screen plot yet even though `study-calc-graph` has all the maths.
  Tests 185 → **199**.


- **2026-12-04 — the document's variables, `SortD`, and error spans.** The last two
  engine-shaped items before the UI.
  - **`Variables`** (`study-calc-eval/src/variables.rs`) is the store. The device has
    exactly **26** variables — `a`–`z` — which is what makes this an array rather
    than a map: no allocation, no borrow trouble, and the `Scope` the evaluator wants
    can borrow the `'static` names directly. Both store forms the grammar reads are
    honoured: `3 → x` and `:=x 3`. `e`, `i` and `pi` stay constants because the
    *parser* refuses them as targets, not because the table hides them.
  - **`SortD` is done**, and it is the one function that needs the store: measured,
    the device takes a *list variable* (`SortD List1`), not a literal, and sorts it
    in place. The space-separated form reaches the parser as a juxtaposition
    (`SortD * List1`), so both shapes are recognised — and `SortD({3,1,2})` still
    fails, as the device does.
  - **The app now has one store for the session**, so `3 → x` is visible to the next
    line, `vars` lists what is bound and `clearVars` forgets it. `evaluate_input_in`
    and `evaluate_with_scope` were added to `-eval` so a typed command still goes to
    the algebra system whole while an ordinary expression sees the variables.
  - **Parse errors carry a `Span`.** `ParseError` is now a kind plus a span, with
    `span()` and `kind()`; the message text is unchanged, so nothing that printed an
    error moved. Spans are counted in **characters**, not bytes, because that is what
    a caret is drawn in — `π` is one character and two bytes. The span table is kept
    in step with the token table by construction: each lexer pass records what it
    consumed, so no push site can forget one. Six tests put a caret under the
    offending character, including a store without a name and end-of-input.
  - Fixtures unchanged at 292; tests 164 → **185**. `fmt` and `clippy` clean.


- **2026-12-04 — P5 closed: a file we write opens in the real software.** The CRC
  question was answered by experiment, not by decoding.
  - **The ZIP `crc32` is not validated.** Three probes, each byte-identical to
    `session1.tns` except the 16 CRC bytes, were opened in the Student Software:
    `crc = 0` **opens and renders**, as does `crc32(stored)`. So the field that had
    blocked the writer for two passes costs nothing.
  - **Then the real test.** `crates/study-calc-tns/examples/make-document.rs`
    rebuilds a document through our own crypto — fresh seed, fresh 21-byte key
    material, `crc32 = 0`, `uncompressed_size = 0`, our header, our container — and
    **the software opens it and renders every row identically**, under the tab
    `ours`. Screenshots: `fixtures/oracle/screens/writer-{crczero,ours}-opened.png`.
    The acceptance line *"a file saved by us opens in the real CX II software"* is
    met.
  - **Driving the app was the unlock, not more reverse engineering.** The trial
    responds to real key events: `Ctrl+O`, then paste a path into the file-name
    field and `Enter`. That is now the oracle for anything about whether the
    software *accepts* a file, which is a different question from what it *contains*.
  - **One explanation earned along the way.** The CRC never matched because it is
    computed over the *logical* document, not the stored form: the expanded `TIXC`
    text still carries binary tokens (`<swver> 0xF5 0xD4 … SE CAS Win`) that stand
    for real text, so TI's object is longer than anything we can reconstruct (1174
    against 1140 for `Document.xml`). It is not the same gap as the card escape.
  - What is left in P5 is now only about **authoring**: the 6489-byte card body
    expands cleanly but compresses to 6479, so a card written from scratch would be
    wrong; everything so far re-encodes text that came out of a real file. (Superseded
    later the same day: the cause is a name-delimiter rule, not an unknown escape —
    see the entry at the top of this log.)
  - Also recorded: `D:/Documents/Projects/intanm/TNS2XML` — a 2014 on-calc reader —
    independently confirms the container layout byte for byte and the 1024-block
    keystream cache, and settles nothing about the CRC because it never reads it.


- **2026-12-04 — P5's writer: three layers proven byte-exact, one field left.**
  The point of this pass was to stop guessing and make each layer checkable against
  a file the software actually wrote. Every layer now is, except one.
  - **The container writer is byte-identical.** Rebuilding `session1.tns` from TI's
    own entries produces **zero differing bytes across all 2227**. Getting there
    needed three facts no ZIP spec contains: a **22-byte `TIPD` trailer** after the
    central directory (a mini-EOCD: count twice, directory length, its offset);
    **the first entry's recorded offset is 0, not 10**, because the `*TIM` magic
    occupies the bytes where its signature belongs; and internal attributes `1` /
    external attributes `0x20`. The DOS date is one 4-byte field where a ZIP keeps
    two 2-byte ones, and it is the only field that differs between two saves.
  - **The `TIXC` encoder is byte-identical.** `compress` is `expand` read backwards,
    and `Document.xml` goes 687 → 1140 → **687 byte for byte**. That was the real
    blocker for writing anything: without it a document could be read but never
    produced. The self-closing-tag rule is load-bearing in both directions.
  - **The payload builds end to end** (`document.rs`): text → `TIXC` → raw deflate →
    encrypt → payload. Against the reference document the **header is
    byte-identical** and the body **inflates to the same 687 bytes**; the deflated
    stream itself is not compared byte for byte, because any conforming deflater may
    pick different block boundaries and TI's zlib does.
  - **`encrypt_body` was added beside `decrypt_body`** and both now sit on one
    `xor_keystream`, so the two directions cannot drift apart. Test: re-encrypting a
    real body with its own header reproduces TI's payload exactly.
  - **What is left is one field.** The ZIP `crc32` stores a number matching neither
    the stored bytes (`0x9D26A53D`) nor the inflated text (`0x8A5FE834`) nor the
    abbreviated form; the header claims `0x42E67477`. Seven candidate objects and a
    dozen prefix/escape combinations were tried; none match. It is content-derived
    (three files carrying the same `Document.xml` all record the same value), so it
    *is* computable — just not from the two forms visible in a file. Two ways out are
    recorded in the P5 section: measure the live reader, or follow Luna and not
    compute a CRC at all. **`write_document` therefore takes the CRC from the caller
    instead of inventing a plausible one.**
  - Also recorded, not fixed: `Problem1.xml`'s `0x0C` card escape (6489 → 6609 →
    6512, one closing tag copied in full), and that an end-to-end save against the
    real software has never been attempted.
  Tests 151 → **164**.


- **2026-12-04 — the keypad crate, P3's other half, and the store sign.**
  - **`study-calc-keypad`** is the new crate: [`key.rs`] is the matrix as data
    (which keys exist, where they sit, what they print), [`state.rs`] is the
    behaviour. 18 tests. The rules it encodes, all the device's: a modifier is
    latched for **one key** and pressing it again keeps it on; `2nd` and `ctrl`
    both change a key's meaning and are resolved before anything else; `x²` inserts
    a *template* whose cursor lands in the exponent. A key that has no action yet
    returns `Action::NotModelled("esc: cancel")` rather than nothing, so P6 finds
    the gaps instead of discovering them. Two things are deliberately not claimed:
    the physical **row/column** coordinates (recorded from the printed layout, and
    flagged in the source as the one part a capture session should confirm), and
    the `on` key's position, which is left `None` rather than guessed.
  - **The keypad immediately paid for itself** by exposing a real parser gap: the
    device's operator keys insert `×`, `÷` and `−`, and the lexer refused all
    three. A test now types `2×3`/`6÷2`/`5−2` through the keypad, parses the
    resulting line and evaluates it — so a keypress and the entry grammar can no
    longer drift apart without a failure.
  - **P3's remaining half is built**, in `study-calc-graph/src/plots.rs`:
    `Parametric`, `Polar` (honouring the document's angle unit), `Sequence` (a
    first-order recurrence with a first term), `Scatter`, `inflection` (found the
    way the device finds it: bisecting a sign change of the numerical second
    derivative), `box_zoom`, `zoom_data` (10 % padding, one-unit floor),
    `box_summary`, `histogram`, and `Relation` + `shade` for inequalities.
    **The gate is new:** `fixtures/graphs.toml` holds 19 analyses each with an
    expected value and an explicit tolerance, run by
    `crates/study-calc-app/tests/graphs.rs` — a separate harness from the display
    goldens, because these answers are floats, not strings. The display loader now
    skips that file by name instead of failing on its shape.
  - **The store sign is in the grammar.** `parse_statement` returns
    `(value, Option<name>)`, and both of the device's forms work: `:=x 3` (the
    keyboard form, sign first) and `3 → x`. A variable name is one letter and not
    one of the reserved constants. `parse` is unchanged for every existing caller:
    it answers the value and folds the store into a product.
  - Fixtures 273 → **292**; tests 119 → **151**. `cargo fmt` and
    `cargo clippy --all-targets` clean.


- **2026-12-04 — P5's cipher is solved, and the answer came from the oracle, not
  from guessing.** The plan's own next step was "writer-first or native RE";
  neither was needed. `.oracle/tns_oracle.py` already drives `phoenix.dll`'s own
  routines, so the *plaintext* was available all along. With plaintext and
  ciphertext in hand the keystream is one XOR away (`C ⊕ P`), which turns each
  candidate derivation into a single 8-byte comparison instead of a
  CRC-guessing search. The result:
  - **The body keystream is `3DES-EDE-ECB(00000000 ‖ LE32(seed + block))`.** That
    is Luna's *layout* exactly, but the three keys are the 21 bytes the header
    carries, not the published constants — which is why every attempt to decode
    a 5.4 file with Luna's scheme failed. The keys arrive in a 7-byte packed form
    (`FUN_180a86d70`, a shift-and-mask pass) that had to be reproduced bit for bit.
  - **`decrypt_body` is byte-identical to TI's own decryption** on both entries of
    `session1.tns`. The two outputs are now fixtures
    (`fixtures/oracle/tns/session1-{document,problem1}-body.bin`), so a change in
    the keystream cannot pass silently, and one test pins the packed-key unpack
    against the values the device computes.
  - **The per-save reseed is explained end to end:** a fresh seed and fresh key
    material on every save ⇒ different ciphertext for the same document. Verified
    by decrypting `same-content-a` and `same-content-b` to identical plaintext.
  - **`TIXC` text expansion** is in `study-calc-tns/src/tixc.rs`. A closing tag is
    `0x0E <id>`; ids are handed out in document order from zero; a **self-closing
    tag takes no id**; `<![CDATA[…]]>` is verbatim and the `<` inside it opens
    nothing. Against the real `Document.xml` the expander is clean: 687 → 1140
    bytes, every escape resolved, no tag left open. Five unit tests cover the
    rules — including the self-closing case, which is the one that silently
    shifts every later id.
  - **What is still not modelled, and is written down rather than guessed:**
    `Problem1.xml`'s card body carries a second, unrelated escape (`0x0C`) that
    the expander passes through, so that entry is not asserted clean. The header's
    declared size and CRC also still do not describe the inflated bytes, which is
    the one open question left in `tns-format.md`.
  Tests 101 → 119 across the workspace; `study-calc-tns` went from 4 to 18 (16 unit + 2 doc).
- **2026-12-04 — the two Q1 sub-decisions are decided and no longer pending.** The
  mathematician answered both: the sign rule (smallest positive rational scaling
  that clears the denominators, then the first non-zero component positive) and a
  defective matrix returning an error rather than the device's duplicate column
  with `1.E-15` of noise. Both were already implemented as proposed, so the work
  was to remove the `pending:` markers and record the decision — the behaviour is
  unchanged and still measured by tests: `eigVc([2,3;1,4])` → `[3, 1; -1, 1]`
  (the sign flip), `eigVc([1,1;0,1])` → `"Error: Matrix is not diagonalisable"`
  while `eigVl([1,1;0,1])` → `{1, 1}`.
- **2026-12-04 — the evaluator has a variable scope, and `Curve::at` stopped
  rebuilding the tree.** `study-calc-eval` gained `Scope` (a borrowed list of
  `(name, Number)`, with `of`/`get`/`set`/`names`) and `evaluate_in`, and
  `evaluate_exact` threads the scope through its eight recursive arms. `evaluate`
  is now a one-line wrapper, so every existing call site and test stayed put.
  What that bought: `Curve::at` used to `clone()` the whole AST and format a
  decimal literal per node for **every sample** — the `shortcut:` that made a
  60 fps trace drag wrong. It is now `Scope::of("x", …)` plus one call, with no
  tree rebuild and no allocation per sample. The `substitute` helper is deleted.
  Still to come on top of it: `SortD` (which needs `&mut Scope` for its write-back)
  and a document-wide variable store in the app.

- **2026-12-04 — P2's remaining list, matrices and primes, measured and built.**
  The item list was a guess until the device answered; eighteen queries later,
  every convention below is **M** rather than assumed:
  - **`isPrime`** answers a truth value: `isPrime(2)` → `true`, and `1`, `0`, `4`,
    `-7` → `false`. Trial division up to 10^12; past that it declines instead of
    guessing. `nextPrime` is not in the catalog, so there was nothing else in that
    family to build.
  - **Matrices**: `mRow(Expr, Matrix, Index)` scales a row; `mRowAdd` changes **i2**
    (`mRowAdd(2,[1,2;3,4],1,2)` → `[1, 2; 5, 8]`); `subMat`'s four indices are
    optional, positional, 1-based and **clamped**; `rowDim`/`colDim` answer one
    number; `rowNorm` is the largest row sum of absolute values, not the largest
    entry (`rowNorm([1,-2;3,4])` → `7`).
  - **Lists**: `sum`/`product` take a slice whose indices are **1-based and
    inclusive** (`sum({1,2,3},2)` → `5`), `cumSum({1,2,3})` → `{1, 3, 6}` (the
    catalog also carries `cumulativeSum`).
  - **A second failure style.** `sum({1,2,3},0,2)` answers
    `"Error: Domain error"`, which is *not* the `undef` the device prints for
    `1/0`. So `EvalError::DomainError` is new and the index and sub-matrix checks
    use it; the old `MathError::Domain` → `undef` mapping is untouched.
  - **`seq`/`lim` optional arguments**: `seq(k^2,k,1,5,2)` → `{1, 9, 25}` and
    `lim(sin(x)/x,x,0,-1)` → `1`. `Request` gained `step` and `direction`, and the
    entry-line path in the app was splitting arguments itself, so it needed the same
    two arms — the step had been silently dropped until then.
  Also deferred with a reason rather than skipped: `countIf`/`sumIf` need *string*
  criteria (`" >2"`) and the parser has no string literal, and `SortD` takes a list
  **variable**, which needs the store. Both are recorded in `functions.md`.
  244 → 267 fixtures, 100 → 101 tests, clippy and fmt clean.
- **2026-12-04 — the deferred pair was deferred for the wrong reason.** `countIf`
  and `sumIf` were held back because the catalog spells the second argument
  `Criteria` and the parser has no string literal. The device says otherwise:
  `countIf({1,2,3},2)` → `1`, `countIf({1,2,2},2)` → `2`,
  `sumIf({1,2,3},2,{10,20,30})` → `20`, and **every** string form — `">2"`,
  `">=2"`, `">1 and <4"` — answers `0`, because a string is never equal to a
  number. There is no criteria language to support, so both functions landed with
  equality semantics and no text type. `SortD` stays deferred: that one really does
  need the variable store.
- **2026-12-04 — the refusal edges measured, and two of them were wrong.** The
  `subMat`/`mRow` boundaries were the one thing the first pass guessed at, so the
  device was asked: a start past the matrix and a row of 0 are both
  `"Error: Domain error"` (as guessed), but **an end before its start is swapped,
  not refused** — `subMat([1,2;3,4],2,2,1,1)` answers the whole matrix. `rowAdd`'s
  out-of-range row is the same refusal, which also confirmed that the row helpers
  share one error class. Fixed both: `subMat` swaps, and `row_index` now answers
  `"Error: Domain error"` instead of `undef`.

- **2026-12-04 — P5, the cipher cracked.** Decompiled `lib/phoenix.dll` with Ghidra
  11.0.3 headless (installed for this; JDK 17 already present) and drove its own
  routines through `ctypes` as an oracle. The payload format is no longer a
  hypothesis:
  - **The 40-byte prefix is a key header**, 3DES-EDE-ECB encrypted with three fixed
    master keys (`79c4e0f4…`, `70137a57…`, `c2707cc1…`) that `FUN_180a86d40` derives
    at runtime from a constant in the binary. `E("TIEN0100") = 0FCED8D2810686 5B` is
    exactly the constant first eight bytes of every document — which is why they never
    change.
  - Decrypted, the header is `"TIEN0100"` + **1024** (keystream cache blocks) + a
    **fresh 32-bit seed** + **21 bytes of key material** (three 7-byte DES keys) + pad.
  - The body is XORed with `3DES-EDE(0000‖LE32(seed+i))`, i = 0..blocks-1. Luna's
    *structure* is right; the counter base and the keys are stored per file, which is
    why the published Luna constants cannot decode a 5.4 document.
  - Verified end to end: driving allocate → parse-header → decrypt on
    `session1.tns` yields `TIXC0100-1.0?><doc ver="1.0"><properties>…`, i.e. the
    document XML through TI's `TIXC` text format.
  Rust side landed: `study-calc-tns::payload` decrypts and parses the header, with the
  master keys, the identifier, and tests pinning the reference sample's seed and key
  material plus "the seed is fresh on every save".
  **Still open, and now precisely bounded:** the local `des_set_key` takes keys in a
  packed bit form that must be reproduced for the body keystream, and the `TIXC` text
  expansion is not implemented — the decrypted body deflates to 687 bytes where the
  ZIP header says 1174, so `uncompressed_size`/`crc32` describe the *expanded* XML.
  `luna.c` (already downloaded) is the reference for that expansion, and
  `.oracle/tns_oracle.py` is the oracle that makes both steps measurable.
- **2026-12-04 — P5, second pass: the payload is reseeded per save (measured).** The
  plan said "decide the cipher family with two saves", so that is what was done, and
  it changed the picture:
  - **The header CRC is the plaintext's.** Two saves of the same document a second
    apart (`fixtures/oracle/tns/same-content-{a,b}.tns`) agree on `Document.xml`'s
    CRC, stored size and uncompressed size while disagreeing from the ninth stored
    byte on. Identical CRC over different ciphertexts is a 2⁻³² coincidence
    otherwise — so a reader has a ready-made oracle (`crc32(inflate(payload)) ==
    header crc`) and the obfuscation is **randomised on every save**. That single
    fact explains why a faithful implementation of the published Luna scheme cannot
    work here, and it is now a test in `study-calc-tns`.
  - **The keystream implementation was never the bug.** Built Luna's own `DES.c` +
    `doccrypt` from source (`.oracle/crypt_runner.exe`, gitignored) and it produces
    `5c8a8713eb07f05d745329c3ee6a1872`, byte-identical to the Rust. Correction
    recorded: luna's embedded `default_processed_document_xml` is *not* a doccrypt
    vector, so the earlier "even luna's constant fails" clue was meaningless.
  - **The seed is not the save time.** The DOS time is the only non-payload field
    that changes between those saves; eight mappings of it (raw, seconds, Luna's
    base added/xor/subtracted, the document CRC, the size, zero) each matched 1–3
    bytes of 509 — chance.
  - **The Java layer does not implement it.** `lib/docfw.jar`, 2213 classes, has no
    document cipher; its only `javax/crypto` hits are student passwords. The
    obfuscation is native (`phoenix.dll` / the exe).
  Consequence for the plan: the remaining cheap route is **writer-first** — write a
  `.tns` ourselves (container + Luna's verified scheme + a Notes template from
  `luna.c`) and see whether the Student Software opens it. If it does, the writer is
  solved without reading 5.4's payload, and the software's own re-save of our file
  becomes the known plaintext that cracks the cipher in one division. Native RE is
  the last resort.
- **2026-12-04 — P5 started: the container reads, the payload does not (yet).** The
  trial still runs, so the first move was to make it produce a real artefact:
  `File > Save As` wrote `D:\Documents\TI-Nspire CX\Document15.tns`, now
  `fixtures/oracle/tns/session1.tns` (2227 bytes, two entries). Then the format was
  read off the bytes rather than off a manual — `docs/spec/tns-format.md` is the
  result:
  - the file opens with `*TIM` + `LP` + four ASCII version digits, and the first
    local header has no ZIP signature because the magic stands in its place;
  - entries are ordinary local headers (`method 13` = encrypted, DOS date as one
    4-byte field) and the two payloads plus the header chain account for the file
    exactly — `48..565`, `607..2089`, central directory at `2089`;
  - there is **no** end-of-central-directory record, which is why `unzip` and
    Python's `zipfile` refuse the file.
  New crate `study-calc-tns` exposes exactly that: `read` → version, names,
  methods, sizes, CRCs and payload ranges, with typed errors, four tests against
  the sample.
  **What did not land, and why it is written down instead of guessed**: the payload
  is compressed *and* transformed, and luna-nspire's published scheme does not
  decode it — it does not even decode luna's own embedded constant, so the
  mismatch is in the keystream derivation. `tns-format.md` records the two knowns
  (identical first eight bytes; a header CRC that is not the payload's) and the two
  honest routes forward: a known-plaintext derivation from a document we control,
  or reading the C reference. The writer is deliberately not started: a `.tns` the
  device cannot open is worse than a reader that stops halfway.
- **2026-12-04 — P5 started: the container reads, the payload does not (yet).** The
  trial still runs, so the first move was to make it produce a real artefact:
  `File > Save As` wrote `D:\Documents\TI-Nspire CX\Document15.tns`, now
  `fixtures/oracle/tns/session1.tns` (2227 bytes, two entries). Then the format was
  read off the bytes rather than off a manual — `docs/spec/tns-format.md` is the
  result:
  - the file opens with `*TIM` + `LP` + four ASCII version digits, and the first
    local header has no ZIP signature because the magic stands in its place;
  - entries are ordinary local headers (`method 13` = encrypted, DOS date as one
    4-byte field) and the two payloads plus the header chain account for the file
    exactly — `48..565`, `607..2089`, central directory at `2089`;
  - there is **no** end-of-central-directory record, which is why `unzip` and
    Python's `zipfile` refuse the file.
  New crate `study-calc-tns` exposes exactly that: `read` → version, names,
  methods, sizes, CRCs and payload ranges, with typed errors, four tests against
  the sample. **What did not land, and why it is written down instead of guessed**:
  the payload is compressed *and* transformed, and luna-nspire's published scheme
  does not decode it — it does not even decode luna's own embedded constant, so the
  mismatch is in the keystream derivation. `tns-format.md` records the two knowns
  (identical first eight bytes; a header CRC that is not the payload's) and the two
  honest routes forward: a known-plaintext derivation from a document we control,
  or reading the C reference. The writer is deliberately not started: a `.tns` the
  device cannot open is worse than a reader that stops halfway.
- **2026-12-04 — items 4, 5 and 6 of the decision memo, built in one pass.** The
  three that were rated "large", "medium" and "depends entirely on the large one"
  turned out to stack cleanly:
  - **Radical normal form (Q2).** `radical_parts` does `√(a/b) = (s/b)·√m` with
    `ab = s²m`, and `square_root` builds the tree from it, so `√(5/3)` prints
    `√15 / 3`, `√8` prints `2√2`, `√(4/9)` prints `2/3`. `stDevSamp({1,2,3,4})` is
    now `√15 / 3` and `stDevPop` `√5 / 2` — the last mismatch in that family, closed.
  - **Trig table (Q4).** `sin_table`/`tan_table` cover all 24 multiples of fifteen
    degrees with quadrant reduction, cos deriving from `sin(x+90°)`: `sin(15)` →
    `(√6 - √2) / 4`, `cos(15)` → `(√6 + √2) / 4`, `tan(15)` → `2 - √3`. Works in
    gradians too; a pole is still `undef`.
  - **Eigen-data (Q1 = B).** New `study-calc-eval/src/eigen.rs`: a `Surd` type
    (`p + q√m`) whose sign is decided exactly, `eigVl` → `{(5 - √33) / 2, (5 + √33) / 2}`
    and `eigVc` → `[4, 4; 3 - √33, 3 + √33]`. A 2×2 with non-integer entries, a
    larger matrix, or an unfactorable discriminant returns `Ok(None)` and still goes
    to Giac. Both Q1 sub-decisions are implemented as proposed and marked `pending:`
    in the code, one line each to flip when the answer arrives.
  Also in this pass: the glyphs `∛ ∜ ⁿ√` lex and parse (not just print), so `∛8` →
  `2`; `8^(1/3)` → exact `2` and `2^(1/3)` stays `∛2`. Three fixture *expectations*
  changed rather than being preserved — `sqrt(50)`, `stdev(...)`, `sin(45°)` — each
  now matching the device instead of our older fallback. 83 names, 244 fixtures,
  100 tests, clippy and fmt clean.

- **2026-12-04 — the five mathematical conventions are ruled on.** Written up in
  `decision.md` / `decision.id.md`, decided by the product owner:
  - **Q1 = B**: eigenvalues exact, eigenvectors unnormalised — so `(5±√33)/2` and
    `(4, 3±√33)`, which puts surd arithmetic under `eigVl`/`eigVc`. Open: the sign
    rule, and which error a defective matrix returns (the device leaks `1.E-15`).
  - **Q2 approved**: radicals are rationalised and squarefree-extracted,
    `√(a/b) = (s/b)·√m` with `ab = s²m`; like surds are **not** collected — that is
    `simplify`'s job.
  - **Q3 = glyph radicals**: `√ ∛ ∜ ⁿ√`, not the device's `2^(1/3)` power form. A
    deliberate divergence, because the physical keypad's root key is a glyph. The
    exactness rule still follows the device (`8^(1/3)` → `2`, `2^(1/3)` symbolic).
  - **Q4 = B**: exact trigonometric values for every multiple of 15°, so the user
    gets a finished answer; the golden-ratio family (18°/36°) is rejected because
    nested surds are not a finished answer.
  - **Q5 closed**: half away from zero, `round(-2.5, 0)` → `-3.`, measured on both
    signs — and already what the code does.
  Consequence for the engine: two measured defects remain to fix (`8^(1/3)` prints
  `2.`; `2^(1/3)` prints a decimal instead of staying symbolic), plus the glyph
  lexer/printer work, the 15° trig table, and surd arithmetic.
- **2026-12-04 — the skipped items, done instead of deferred.** Everything that
  needed no decision was written, and two of them were not optional:
  - **Postfix `!`** — `5!` → `120`, `2^3!` → `64` (binding tighter than `^`, **A**
    until measured). Measured on the device in the previous pass; now implemented
    in the parser as a postfix that wraps the operand in `factorial(...)`.
  - **The four constants** `_c` `_g` `_h` `_G`, as approximate values carrying SI
    units. That is what exposed a real defect: **`_h` was the hour**, so
    `60_min + 1_h` resolved Planck's constant over a second and refused to add. The
    catalog says the hour is `hr (hour)`, so the unit table now says `_hr` and `_h`
    is Planck.
  - **The device's unit formatting, measured**: value and unit are separated by
    `·` (`3.6096·_m`), negative dimensions chain as `/_kg/_s²`, and exponents are
    superscript (`_m²`). We printed `3.6096_m` and `_m*s^-1`; now we print the
    device's form, which changed nine fixtures and one test.
  82 names, 234 fixtures, 93 tests, clippy and fmt clean.
- **2026-12-04 — second session: constants, units, eigenvalues, real roots.** Two
  mechanical lessons first: `Ctrl+A`, `Backspace` clears the entry line when `Esc`
  will not, and a pasted line containing `{}` arrives **asynchronously**, so a
  second paste can land inside the first — one expression per line needs ~1.2 s,
  and `{…}` lists are the fragile case. Measured and landed:
  - **`(-8)^(1/3)` is `-2`.** A negative base with an odd denominator takes the
    real root; an even denominator stays `"Error: Non-real result"`. Implemented
    (`(-8)^(2/3)` → `4` too), which closes an item that had been sitting as
    "radical support in `power`". `8^(1/3)` still answers `2.` rather than `2`,
    because only the negative path is exact — **A**.
  - **The `▶` conversion operator exists and pastes**: `1_m▶_ft` → `3.28084_ft`,
    and `3_m+2_ft` → `3.6096_m` confirms the left unit wins, as we already do.
  - **The constants are `_c`, `_g`, `_h`** with units attached (`2.99792E8 _m/_s`,
    `9.80665 _m/_s²`, `6.62607E-34 _kg·_m²/_s`); `_G` unmeasured.
  - **`eigVl` is a list of decimals, `eigVc` a matrix with the vectors as
    columns** — not the radicals Giac gives, so that is a decision before code.
  - **The bare-list regression form stores, it does not answer**:
    `LinRegMx {1,2,3},{3,5,7}` → `Done`. Only the parenthesised form returns
    values, which is the one we implement.
  82 names, 230 fixtures, 93 tests, clippy and fmt clean.
- **2026-12-04 — the sheet's open rows, measured and landed.** Clipboard paste is
  what made the driving work: `SendKeys` per keystroke dropped symbols when the app
  was busy, and `Set-Clipboard` + `Ctrl+V` types a whole expression reliably, one
  per entry line. Eleven answers, all now in `display.md`:
  - **The TVM convention, complete**: `tvmPmt(360, 6, 200000, 0, 12, 12)` →
    `-1199.1`; cash that arrives is positive, `[PpY] [CpY] [PmtAt]` default to
    1, 1, 0, and `tvmI`/`tvmN` take `Pmt` third. All five solvers are implemented
    and invert each other to ten digits.
  - **Statistics are exact on exact input**: `varSamp({1,2,3,4})` → `5/3`,
    `varPop` → `5/4`, `stDevSamp` → `√15/3`, `stDevPop` → `√5/2`. Both variances
    are now computed over `BigRational`, so they match; the standard deviations
    still print decimals, because the device rationalises the radical and we do
    not yet — the one remaining mismatch in this family, recorded as such.
  - **`norm(Vector)` is Euclidean, `norm(Matrix)` is Frobenius, both exact**
    (`5`, `√30`); `rowAdd([1,2;3,4],1,2)` → `[1, 2; 4, 6]` (row2 ← row1 + row2),
    `rowSwap` → `[3, 4; 1, 2]`. Implemented as measured.
  - **`5!` → 120** and `_c` → `2.99792E8 · _m/_s`: factorial is an operator and the
    constant carries units, so `factorial(`/`c` are our own names.
  - **Two refusals worth keeping**: `SortA({3,1,2})` → `"Error: Argument must be a
    variable name."` — the device sorts a *list variable*, not a literal, so our
    literal-sorting `SortA` is a divergence; and `[1,2;3,4]^T` → `"Error: Invalid
    data type"`, because transpose needs the keyboard's glyph, not `^T`.
  79 names, 227 fixtures, 93 tests, clippy and fmt clean.
- **2026-12-04 — the software driven, and three answers changed the code.** The
  trial is not a screen to photograph: the window takes keystrokes
  (`SendKeys`), answers P/Invoke window capture, and one query per line with a
  400 ms gap is enough to read the result column. That produced measurements, and
  three of them contradicted what the engine did:
  - **`round` was the wrong function.** The one-argument form does not round to an
    integer, it rounds to the *display digits*: with `Float6`, `round(2.5)` → `2.5`,
    `round(1.23456789)` → `1.23457`, `round(2)` → `2.`. It is `round(2.5, 0)` that
    answers `3.`, so the arity is `Range(1,2)` and the digits argument is the
    half-away-from-zero path. Our fixture had asserted `round(5/2)` → `3`, which the
    device does not do.
  - **`floor`/`ceiling` keep the dot.** `floor(1.2)` → `1.`, `ceiling(-1.2)` → `-1.`,
    while exact input stays exact (`floor(3/2)` → `1`). The previous fix rounded the
    float but returned an exact integer, which was half right.
  - **`asin` is not a name.** The device answers `asin(1)` with `asin(1)`, unevaluated;
    `arcsin(1)` is the function and prints as `sin⁻¹(1)` → `π/2`. So our `asin`,
    `acos` and `atan` registrations were removed rather than aliased — keeping them
    meant answering where the device does not. `mod(-7,3)` → `2` confirmed on the
    device, which had been an **A**.
  Also captured: the entry line renders lists as `stDevSamp{1, 2, 3, 4}` (the
  bare-list signature in the catalog is literal, not shorthand), and a half-typed
  entry blocks submission with a modal `Error: Missing (` that keystrokes cannot
  dismiss — the mouse has to click OK. 92 tests, 219 fixtures, clippy and fmt clean;
  `display.md` carries the new measurements and the remaining **A** list is shorter.
- **2026-12-04 — the catalog, lifted out of the software.** The device's own
  function list is not a screen to read: it is a file. `res/res.zip` →
  `phoenix/ctlg/locales/en/strings.res` is a `u32` count, a `u32` offset, then
  length-prefixed UTF-8 strings, and it carries every signature verbatim. Captured
  as `fixtures/oracle/catalog.txt` — 465 names, 308 with a real `name(…)`
  signature — and diffed against `FUNCTIONS` in `docs/spec/catalog-status.md`.
  What the diff caught, none of it visible from a test:
  - **18 of our names are not the device's.** `asin`/`acos`/`atan` are
    `arcsin`/`arccos`/`arctan`; `ceil` is `ceiling`; `stdev`/`variance` are
    `stDevSamp`/`varSamp` (the population pair `stDevPop`/`varPop` is unwritten);
    `poissonPdf`/`geometricPdf` are `poissPdf`/`geomPdf`; `invT` is `invt`; `tcdf`
    is `tCdf`; `sortA` is `SortA`; `LogReg` is `LnReg`; `arg` is `angle`;
    `factorial` and `transpose` are the postfix operators `!` and `T`, not
    functions at all. The device spellings are now registered alongside ours, so
    nothing that worked stops working.
  - **`tvmPmt` is seven arguments, not six** — `(N, I, PV, FV, [PpY], [CpY],
    [PmtAt])` — and `tvmI`/`tvmN` take `Pmt` third rather than fifth. `tvmPV` and
    `tvmFV` are capitalised. `npv(interestRate, CF0, CFList [,CFFreq])` takes
    `CF0` as a scalar, so the signatures we had described were wrong in a way a
    fixture would never have caught.
  - `norm` takes one argument (so "which default order" was a non-question),
    `rowAdd`/`rowSwap` take three, `lim`'s one-sided form is a fourth argument,
    `SinReg`'s options are `Iterations` and `Period` rather than start values.
  Two guards keep the audit from rotting: every registered name must appear in
  `functions.md`, and every registered name must be either in the catalog or
  spelled out in `catalog-status.md`. Five of the aliases needed a real fix, not a
  row: `inverse_trig` dispatched on the literal `"asin"`, so `arcsin(1)` silently
  answered 45° (it had fallen through to `atan`) — the alias test caught it. The arm
  was patched, and then the class was closed: `trig`/`inverse_trig`/`exact_degrees`
  now take `Trig`/`InverseTrig` enums instead of a name string, so there is no `_`
  arm left to fall through and a mismatched alias is a compile error rather than a
  wrong number. A second defect fell
  out of the same test pass: `floor`, `ceiling` and `round` returned their argument
  unchanged when it was a decimal (`floor(1.2)` → `1.2`), because `integer_like`
  only rounded exact rationals and echoed everything else; it now rounds the float,
  and whether the device prints `1` or `1.` is **A** in `functions.md`. 75 names,
  216 fixtures, 91 tests, clippy and fmt clean.
- **2026-12-04 — P2's matrix reconciled, and the session written out.**
  `docs/spec/functions.md` now carries one status per group — done, **measure**,
  **math** or P4/P7 — so nothing is silently missing, and the two stale rows are
  gone (a duplicate Finance line that listed `npv`/`irr` as both shipped and
  pending; `sortA`/`augment` still listed as remaining after landing). The
  blocked items are no longer prose: `docs/spec/oracle-sheet.md` is 44 numbered
  entries, each with the cell to fill, ordered so one sitting covers every **A**
  mark in `functions.md` and the second display batch.
- **2026-12-02 — P0 skeleton running.** Workspace `study-calc` with
  `-value`, `-parse`, `-eval`, `-app`. 83 fixtures (70 cases + 13 error cases),
  25 unit tests, plus two property guards: 20 000 random inputs must never panic,
  and 5 000 parsed expressions must print back to the same value. `cargo fmt`
  clean, `clippy` clean, CLI works (`study-calc --deg "sin(30)"` → `1/2`).
  Two defects the property tests caught and fixed: a rational literal printing as
  `1/5` inside a power (re-read as a division, so it needed parentheses), and
  typed input like `1e999999999` / `9^9^9` hanging on big-int powers (now capped,
  with an `overflow` error). Display assumptions are still unverified against a
  device — an oracle pass is pending.
- **2026-12-03 — bases, gamma, variance, two more distributions.** Measured
  `Base = Hex` on the device (`255` → `0hFF`, `10+6` → `0h10`, `0b1010` → `0hA`,
  `1010` → `0h3F2`, `1/3` untouched) and implemented it: a `Base` setting with
  `dec`/`bin`/`oct`/`hex`, prefixed literals `0b`/`0o`/`0h`/`0x` in the lexer, and
  integer display with the device's prefix. Also added `gamma` (exact for whole
  numbers), `variance`, `poissonPdf` and `geometricPdf`.
- **2026-12-03 — measured: digits never reach exact values.** With Display
  Digits = `Fix 2` on the device, `1/3`, `1/8`, `22/7` and `π` keep their exact
  form while `2^0.5` → `1.41`, `1.0/3` → `0.33` and `0.1+0.2` → `0.30` obey it, and
  `1/3*3` → `1` proves the display never rounds the stored value. `Fix` pads to the
  digit count rather than trimming. The "Fix/Sci ignored for exact values" item was
  therefore not a defect: the engine already matched the device, and the item is
  closed with the measurement recorded in `docs/spec/display.md`.
- **2026-12-03 — P2 closed.** The last five entries landed: the `∏` product
  sign, `lim(f, x, a)` (request gained a `point`), `seq(f, k, low, high)` whose
  comma-separated reply becomes a list, `eigenvals` (our `[1,2;3,4]` rewritten to
  Giac's nested lists), and `invNorm` with a bisection inverse. `erf` moved to its
  Maclaurin series inside `|x| < 3`, so `normCdf(1.96)` → `0.975002104852` and
  `invNorm(0.975)` → `1.95996398454` are right to ten digits instead of seven.
  Remaining in the coverage matrix are conventions to verify (**A** marks) and
  two fit families, not missing machinery.
- **2026-12-03 — the calculus signs.** `∫(f, x, low, high)` and `Σ(f, k, low, high)`
  work as typed, with bounds carried on the request so Giac is asked for a definite
  integral or a range sum: `∫(x^2,x,0,1)` → `1/3`, `Σ(k,k,1,10)` → `55`,
  `Σ(k^2,k,1,4)` → `30`. The lexer maps the signs; a bare `sum(...)` is still the
  list function, and a bare name only goes to the CAS when the evaluator has no
  function of that name.
- **2026-12-03 — polar complex and CAS at the entry line.** Complex values print as
  `r·e^(θi)` in Polar format (in the document's angle unit). Typed commands go to
  the algebra system with their argument **as written**, so
  `solve(x^2-4=0)` → `{-2, 2}` and `integrate(x^2,x)` → `x ^ 3 / 3` work at the
  entry line, not only behind `--cas`.
- **2026-12-03 — regression and list operators.** `LinReg` (slope, intercept,
  r²), `QuadReg`, `ExpReg` by least squares on the normal equations, plus `sortA`
  and `augment`. `LinReg({1,2,3},{3,5,7})` → `{2., 1., 1.}`, a perfect fit.
- **2026-12-03 — distributions.** `normPdf`, `normCdf` (one arg, two args, or
  low/high/μ/σ), `binomPdf`, `chi2Cdf` and `tcdf`, on `erf` (normalised so
  `erf(0)` is exactly 0), a regularized gamma (series and continued fraction) and
  a regularized beta, each checked against published percentiles:
  `normCdf(0)` → `0.5`, `chi2Cdf(7.815, 3)` → `0.950006097025`,
  `tcdf(2.228, 10)` → `0.974994114091`, `binomPdf(3, 0.5, 5)` → `0.3125`.
- **2026-12-03 — matrices.** `Number::Matrix` with `[1, 2; 3, 4]` literals (the
  parser grew `[` `]` `;`), `det` (exact for an exact square matrix, by
  elimination), `transpose`, `identity`, `inv`, `rref` and `dim` of a matrix
  (`{2, 3}`). A singular matrix answers `undef` rather than the remains of a failed
  elimination. Five matrix functions, 171 fixtures.
- **2026-12-03 — units.** `Number::Quantity` carries seven SI dimension
  exponents, a scale and the symbol it was written with: `10_m + 5_m` → `15_m`
  exactly, `1_m + 10_ft` → `4.048_m` (the left operand's unit, as the device
  converts), `2_m * 3_s` → `6_m*s`, `10_m/(2_s)` → `5_m*s^-1`,
  `1_m + 1_s` → `incompatible units: m and s`, and `1_banana` → `unknown unit`.
  The registry is a table of 23 named units. A conversion goes through a float
  (`60_min + 1_h` → `120._min`). Matrices, distributions and regression still
  block the rest of P2.
- **2026-12-03 — complex and list values.** `Number` grew `Complex` (exact parts,
  `i^2 = -1`, `abs(3+4i) = 5`) and `List` (elementwise `+ - * /`), and the function
  library reached 39 entries with `i`, `conj`, `real`, `imag`, `arg`, `dim`, `sum`,
  `product`, `mean`, `median`, `stdev`. Real or Complex Format is now a setting and
  gates the measured behaviour: `sqrt(-1)` is an error in **Real** (as measured) and
  `i` in **Rectangular**. `solve` answers `{-2, 2}` as a list value rather than a
  symbol, and the CLI defaults the variable to `x` like the device.
  P2 is **not** complete: matrices, units, distributions and regression still need
  their value types.
- **2026-12-03 — P2's numeric library, with arity.** `study-calc-eval` grew a
  function registry (`FUNCTIONS`, `Arity::{Fixed,Range,AtLeast}`, lookup by name)
  and 25 functions: trig, inverse trig, hyperbolic, `sqrt`/`exp`/`ln`/`log(x[,b])`,
  `floor`/`ceil`/`round`/`sign`, `mod`/`gcd`/`lcm`/`factorial`/`nCr`/`nPr`,
  `min`/`max`. Exactness follows the device: `factorial(20)`, `gcd`, `nCr`, `floor`
  of a fraction stay exact; transcendentals answer decimals; `ln(e)` stays `ln(e)`
  until the CAS simplifies it, and a symbolic argument keeps any call symbolic.
  `docs/spec/functions.md` is the coverage matrix the P2 gate asks for: 25
  implemented, the rest grouped by the type that unblocks them (complex, list,
  matrix, unit). Fixtures: 140 cases.
- **2026-12-03 — graph mathematics, and CAS answers compared by meaning.**
  `study-calc-graph` lands with `Window` (validation, `standard`, scale),
  `Curve` (an expression plus the document settings, `None` where the device plots
  nothing), sampling, trace, bisected zeros, intersections, golden-section
  minima/maxima, central-difference slope, Simpson integral and `fit` (`ZoomFit`).
  Nine tests, including that `sin(x)` at 30 is `1/2` only in degrees and that
  `1/x` has no value at 0. Alongside it, `crates/study-calc-giac/tests/equivalence.rs`
  enforces the plan's CAS rule: ten answers (`factor`, `expand`, `simplify`, `diff`,
  `integrate`) are checked by `simplify(answer - expected) == 0`, so Giac's
  ordering can never fail the suite on formatting.
- **2026-12-03 — CAS end to end.** Giac's replies now go through *our* parser, so a
  symbolic answer comes back as the tree the user could have typed, and the CLI
  reaches it: `--cas simplify "1/3+1/6"` → `1/2`, `--cas factor "x^2-1"` →
  `(x - 1) * (x + 1)`, `--cas diff "x^3"` → `3 * x ^ 2`,
  `--cas solve "x^2-4=0"` → `{-2, 2}` (Giac's `list[-2,2]` rewritten to the
  device's braces), `--cas expand "(x+1)^2"` → `x ^ 2 + 2 * x + 1`. The parser grew
  list literals (`{…}`) for that; a list still has no *value*, so `evaluate` refuses
  one until P2's list type.
- **2026-12-03 — the CAS boundary works.** `study-calc-cas` (commands, `Request`,
  `Answer`, `CasError`, and `supports()` so a CAS-less build can say so) plus
  `study-calc-giac` (one `giac.exe` call per command, banner lines stripped, reply
  parsed into our values, 15 s cap). Verified against the real Xcas 1.9.0:
  `simplify(1/3+1/6)` → exact `1/2`, `approx(pi,12)` → `3.14159265359` — the same
  twelve digits the device prints. Symbolic replies (`(x-1)*(x+1)`, `list[-2,2]`,
  `3*x^2`) are still `Unparsed`: the Giac-dialect parser is the next piece, and
  until it lands nothing symbolic from Giac can reach the screen.
- **2026-12-03 — the value can hold symbols.** `Number` gained `Symbolic(Box<Expr>)`
  and the AST moved down into `study-calc-value` so the leaf crate owns it.
  Auto and Exact now print `π` and `√2` (measured), `2^0.5` in Exact is `√2`,
  `sqrt(16)` stays `4`, while Approximate still prints `3.14159265359` and
  `1.41421356237`. The printer emits `π` and `√2` and the lexer reads both back, so
  the round-trip guard still holds. Not yet: simplifying (`√8` → `2√2`,
  `π+π` → `2π`) and the radical trig values (`sin(45°)` → `√2/2`, still a decimal).
- **2026-12-03 — oracle run against the real CX II CAS (first session).** Drove
  the installed 5.4.0.259 trial by real keystrokes and read its screen; findings
  are in `docs/spec/display.md`, screenshots in `fixtures/oracle/screens/`. Four
  assumptions were wrong and the engine now follows the device:
  `Float` shows **12** significant digits (not 14, and the trial's own document
  ships `Float6`); the exponent form starts at `< 1e-3` and `>= 1e12` (not
  `1e-5`/`1e14`), with a trailing dot in a whole mantissa (`1.E-4`);
  a decimal literal is **exact only in Exact mode** (`1.5` → `1.5` in Auto,
  `3/2` in Exact, and `1.5-3/2` → `0.` vs `0`); and undefined results are values,
  not dialogs — `1/0` → `undef`, `sqrt(-1)` → `"Error: Non-real result"`. Also
  confirmed: `6/2(1+2)` → `9.`, so implied multiplication has the same precedence
  as `/`, left to right. Still unrepresentable, and now visibly so: Auto and Exact
  print `π` and `√2`, which our `Number` cannot hold — that is the P1 value-type
  decision, measured rather than guessed.
- **2026-12-02 — first review pass triaged.** Fixed from it: `tan(90°)` returned
  `1.6e16` instead of `undef` (the tangent poles are now in the degree table);
  gradians normalised onto the same table (`sin(100 grad)` → `1`); an approximate
  zero now keeps its dot (`sin(pi-pi)` → `0.`, while `sin(0)` stays exact);
  `1e9999999999` parsed silently as `1` and `1E-2147483648` overflowed `i32` —
  exponents are now `i64` with a hard bound; nesting is capped at 200 levels
  (deep parens overflowed the stack, which no handler can catch); juxtaposed
  literals are refused (`2 3`, `(1+2)3`) while `2x`, `2(3+4)` still work; the
  two domain errors collapsed into one; `--2` is an expression, not an option.
  The corpus is 103 cases and the harness now round-trips every one through its
  printed form.

## Next actions

`docs/next.md` is the working list — the open items with their sizes, in the order they
are worth taking, rewritten whenever one closes. The plan itself keeps only what is
*contentious* or *measured*, so it cannot drift out of date the way a to-do list in a
design document always does.

What is true today (2026-12-06): **every v1 app runs**, the app owns a document, the
page splits into panes, `home` is the app switcher, and a document we author — rows,
values of every kind, one to four panes — opens in the real software. Opening one shows
the history it was saved with, and a Graphs pane is saved with its window and curve.
The remaining work is small and named: a graph's third curve and computed caption
placement, the oracle sheet's leftovers (the `▶` glyph, the finance block), and three
display divergences that need a decision rather than a decode.

**P4 is not next.** v1 is Calculator + Graphs; Spreadsheet and Data & Statistics are
post-v1, and `study-calc-stats` has no crate.
