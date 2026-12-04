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
  study-calc-parse/   lexer + parser: TI precedence, implicit multiplication, 2D templates
  study-calc-cas/     `Cas` trait: simplify expand factor solve diff integrate lim sum prod matrix
  study-calc-giac/    Cas impl over one `giac.exe` call per command
  study-calc-eval/    evaluated function library, dispatch, settings, variable store
  study-calc-graph/   window math, sampling, trace/analysis, plot types, regression (pure, no drawing)
  study-calc-stats/   lists, spreadsheets, distributions, regressions  (post-v1, no crate yet)
  study-calc-keypad/  key matrix -> actions state machine (fully headless, testable)  [done]
  study-calc-tns/     .tns read + write: container, 3DES payload, TIXC text, document builder
  study-calc-ui/      NSH desktop shell: screen, keypad, home, app frames  (publish = false)
  study-calc-app/     binary `study-calc`                                (publish = false)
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
opens in the real TI software** · P6's keypad crate done, the shell not started ·
P4 and P7 deferred past v1. 164 tests, 292 fixture cases.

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

### P5 — `.tns` documents — **done: our files open in the real software**

- Reader: zip inflate + DES decrypt → `Document.xml` / `ProblemN.xml`.
- Writer: reuse `luna-nspire` (MPL-1.1) for byte-identical output; own XML
  serialiser for the Calculator and Graphs page payloads.
- Round-trip tests against files saved by the real software.

Accept: open/save round-trip loses nothing; a file saved by us opens in the real
CX II software; a file saved by the real software opens in ours.

#### State of knowledge — 2026-12-04 (read this before touching P5)

Full detail and every measurement is in **`docs/spec/tns-format.md`**; this is the
summary that decides what is work and what is still unknown.

**Every layer is byte-verified against a file the software wrote**, with one
exception — the ZIP `crc32` — which is stated at the end and is the only thing
between here and a usable writer.

| Layer | Module | Verified how |
| --- | --- | --- |
| Container: `*TIM`+`LP`+version, header chain, central directory, `TIPD` trailer | `write.rs` | rebuilt `session1.tns` from TI's own entries: **0 differing bytes of 2227** |
| Key header: 40 bytes, 3DES-EDE-ECB under three master keys, seed + 21-byte key material | `payload.rs` | decrypts every sample; `encrypt_header` re-encrypts to the same bytes |
| Body keystream | `payload.rs` | **byte-identical to TI's own `FUN_180a867a0`** on both entries |
| `TIXC` text: expand **and** compress | `tixc.rs` | `Document.xml` 687 → 1140 → **687**, byte for byte |
| Whole payload: text in, encrypted payload out | `document.rs` | header byte-identical; body inflates to the same content |

Three container facts that are not in any ZIP spec and cost real time to find:

1. **A 22-byte `TIPD` trailer** ends the file, after the central directory. Not a
   ZIP EOCD (`PK\x05\x06`), not ZIP64: `TIPD`, a zero word, the entry count twice,
   the directory's length, its offset, a zero word. Decodes correctly on all four
   samples (`0x0829` = 2089 = exactly where the directory starts).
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

**What is left — and the blocker is gone.**

**The ZIP `crc32` is not validated by the reader, and that is now measured, not
assumed.** Three probe files were built, each byte-identical to `session1.tns`
except for the CRC fields (16 bytes across two local headers and two central
entries), and opened in the Student Software:

| Probe | Difference | Result |
| --- | --- | --- |
| `probe-control.tns` | none | opens (control) |
| `probe-crc-zero.tns` | both CRCs `0` | **opens and renders** |
| `probe-crc-of-stored.tns` | `crc32(stored payload)` | works too |

Then the real test: `cargo run --example make-document` rebuilds a document through
**our own crypto** — fresh seed, fresh 21-byte key material, `crc32 = 0`,
`uncompressed_size = 0`, our header, our container — and **the software opens it and
renders every row identically**. Screenshots:
`fixtures/oracle/screens/writer-{crczero,ours}-opened.png`.

So the acceptance line *"a file saved by us opens in the real CX II software"* is
**met**. What remains is smaller than what was already done:

1. **`Problem1.xml`'s `0x0C` card escape** still does not round-trip (6489 stored →
   6609 expanded → 6512 compressed). It did not stop the document from opening, but
   it means a document we *author* from scratch cannot yet build a valid card body.
   This is now the top P5 item, and the only one that touches authored content.
2. **A document written from new content** (not from a re-encoded existing one) has
   not been tried. Everything so far rewrites text that came out of a real file.
3. **The `0x0C`/binary-token question also explains the CRC**, which is why the
   measured number never matched: TI computes it over the *logical* document, whose
   binary tokens (`<swver> 0xF5 0xD4 0xD0 0xD2 0x59 0xA2 0xFF SE CAS Win`) expand to real text.
   Not needed for writing, but it is what the field means.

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

**Tooling, already in place.** Ghidra 11.0.3 at `D:/tools/ghidra_11.0.3_PUBLIC`.
The analysed `phoenix.dll` database is `.oracle/ghidra-proj` (502 MB, gitignored) —
re-running the decompiler needs no download. Decompiled sources:
`.oracle/tns-{functions,payload,crypto,kdf}.c`. **The oracle is
`.oracle/tns_oracle.py`**: it drives the DLL's own allocate → parse-header → decrypt
through `ctypes`. Its real value turned out to be the **plaintext**, because with
`C ⊕ P` in hand the keystream is a known value and every candidate is decided by one
8-byte comparison instead of a CRC-guessing search. Use it that way first.


### P6 — NSH desktop shell — **not started; the keypad crate is done**

- Keypad views bound to `study-calc-keypad` actions (every key present, 2nd/ctrl layers),
  screen pane, history/scrolling, Home/Scratchpad, app switcher, page layouts
  (1–4 panes), catalog/vars/templates, Settings dialog.
- Screen text and maths drawn with NSH's canvas + text so the entry line can carry
  fractions, radicals and superscripts (our own layout, driven by the AST).

Accept: keyboard + click parity with P0/P1 goldens; no behaviour that exists only
in the UI; the window scales to a phone-sized viewport with the same keypad.

**Status: the first prerequisite is done; the shell is not started.**
`study-calc-keypad` exists and is green (18 tests): the key matrix as data, and the
headless state machine that turns a press into an action — modifier latching
(`2nd`/`ctrl`/`shift`, one key at a time, pressing again keeps it latched),
templates (`x²` → `^` with the cursor in the exponent), the cursor and deletion
rules, and the store the app needs. It depends on nothing, so the key rules are
provable without a window, which is what the acceptance line
("no behaviour that exists only in the UI") demands.

Two things are deliberately not claimed by that crate: the **physical
row/column coordinates** (recorded from the printed layout, and the one part a
capture session should confirm — `study-calc-keypad/src/key.rs` says so), and any
**unmodelled key**, which returns `Action::NotModelled("esc: cancel")` rather than
doing nothing silently. `study-calc-ui` does not exist yet; `study-calc-stats`
does not either, and nothing in v1 needs it.

The NSH spike (`ui-spike/`) already proved the widget set works from Rust; what is
missing is the content behind the screen, not the shell.

### P7 — deferred past v1: remaining apps — **deferred**

Geometry, Notes, Program Editor with the Nspire Lua API (`mlua`), Python
(restricted subset), DataQuest, exam mode, localisation. `study-calc-parse`/`study-calc-value`
keep the holes they need (strings, lists) but nothing is built for them now.

## Fidelity strategy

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
| `.tns` per-app XML undocumented (Luna covers only Notes/Lua/Python) | save/load of Calculator and Graphs pages | **closed 2026-12-04**: container, cipher and `TIXC` all byte-verified, the CRC is not validated, and a file written by us opens in the Student Software. Left: the `0x0C` card escape for authoring new content |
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
| errors carry `String`, no source span | P6's entry line needs a caret: typed tokens + `Span` |
| 8 fixtures of the 300 the gate wants (292 today) | the remaining capture batches: `Float1..12`/`Fix` rounding, Scientific/Engineering formats, Degree/Gradian, `.tns` — every query is written out in `docs/spec/oracle-sheet.md` |
| **financial** is in; what is left from that row is `convert()` in function form, `SinReg`'s output shape, and the `T` transpose keystroke | signatures are in `catalog-status.md`; the numbers are in `display.md`. The rest is one catalog session — rows 15 and 44 of the sheet |
| `SortD` needs a *list variable*, and complex `exp`/`ln` need the complex functions | `SortD` has both halves of its unblock (`Scope::get`/`set` and the store sign) and needs only the function itself once the app holds a `Scope`; complex `exp`/`ln` still need arithmetic on `Complex`. (`countIf`/`sumIf` turned out **not** to need strings: the device filters by equality — measured, see `display.md`.) |
| the app has no document-wide variable store: `Scope` and `parse_statement` exist, nothing joins them | a `Variables` layer in `study-calc-app` holding one `Scope` and applying each parsed store to it, plus `SortD` reading and writing through the same one |
| **the ZIP `crc32` field is the one blocker for P5's writer** | one measurement, not a decode: drive the software's own reader over a file it saved and watch what it compares, or follow Luna and write no CRC at all. Everything else in the writer is byte-verified |
| `Problem1.xml`'s card body carries a second escape (`0x0C`) the expander passes through | a second scoped pass for both expand *and* compress. `Document.xml` round-trips without it, and a Calculator document needs only `Document.xml`, so this blocks P5 completeness rather than P5 start |
| exact `eigVl`/`eigVc` beyond a 2×2 with whole-number entries | a general surd type for larger matrices. **Q1 is now fully decided** — both sub-items (sign rule, defective-matrix error) were answered on 2026-12-04 and the `pending:` markers are gone |
| `sin(15°)` is exact but `sin(π/12)` is not | the radian half of the trigonometry table, unmeasured on the device |

## Progress log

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
    for real text, so TI's object is longer than anything we can reconstruct. That
    also means the `0x0C` card escape and this are the same underlying gap.
  - What is left in P5 is now only about **authoring**: `Problem1.xml`'s `0x0C`
    escape does not round-trip (6489 → 6609 → 6512), so a card body written from
    scratch would be wrong; everything so far re-encodes text that came out of a
    real file. Recorded as the top P5 follow-up rather than left implicit.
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

P0, P1, P2, P3 and P5 are done. What is left is P6 and the small P5 authoring gap.

1. **P5: author a document from scratch.** The `0x0C` card escape is the last piece:
   `Problem1.xml` expands to something that re-compresses 23 bytes off. Until it is
   modelled, a document built from new content cannot be written — only re-encoded.
   Do this before P7's apps, since every app needs its own payload.
2. **The app's variable store** — `Scope` exists, `parse_statement` reads the store
   sign, and `SortD` still needs wiring. One document-wide `Scope` in
   `study-calc-app` plus the `→` / `:=` path into it. The last engine-shaped piece
   before the UI.
3. **`study-calc-ui`** — the NSH shell on the keypad's actions: screen pane, history,
   app switcher, page layouts, the entry line's own maths layout, and the table view
   P3 left here. `fixtures/oracle/screens/keypad-cx2-cas.png` is a photograph of the
   real CX II CAS keypad, taken from the emulator, which is what the keypad crate's
   recorded coordinates should be checked against.
4. **`Span` on errors**, which the entry line needs for a caret under the offending
   token.
5. **Fixture batches to 300** (292 today): `Float1..12` and `Fix` rounding,
   Scientific/Engineering formats, Degree/Gradian. Capture work, not design work.

**P4 is not next.** v1 is Calculator + Graphs; Spreadsheet and Data & Statistics are
post-v1, and `study-calc-stats` has no crate. Distributions and regression already
live in `-eval`/`-value`, which is all Graphs needs from P4.
