# Oracle capture sheet

What the **catalog** already answered — every name, every arity, and 18 spelling
corrections — is in `catalog-status.md`; do not re-read those off the screen. What is
left is arithmetic and output shape, which the catalog does not carry.

One session against **TI-Nspire CX CAS Student Software** closes the rest. Type the
entry, read the result column, write it in the empty cell. Nothing here is a test
until the result cell is filled.

Rules for the session:

- Change **one** Document Setting at a time, and write the setting above its block.
- Record the answer **verbatim**, including the trailing dot and any error wording.
  The dot is a measured fact (`display.md`).
- Screenshot only error dialogs and menu-inserted glyphs; the rest is text.
- Save the document at the end (`File > Save As`, a `.tns`), so the session is
  replayable and the file doubles as the P5 sample.

## 1. Conventions (no setting change)

Rows **1–20** are measured — see the blocks in `display.md`. Still open: 15 (the
`convert()` function form), the finance block (21–28), and what the bare-list
regressions store. `SortA`/`SortD` row 12 turned out to need a *variable name*, which is a
variables feature, not a sort.

| # | Entry | Result | What it decides |
| --- | --- | --- | --- |
| 1 | `round(2.5)` | `2.5` | the one-argument form is display rounding, so no tie is broken |
| 2 | `round(-2.5, 0)` | `-3.` | half away from zero, negative side — the side that decides it |
| 3 | `round(1.5, 0)` | | confirms 2 against 3 (not yet typed) |
| 4 | `mod(-7,3)` | | non-negative remainder (our fixture assumes `2`) |
| 5 | `mod(7,-3)` | | sign follows divisor or dividend |
| 6 | `(-8)^(1/3)` | | odd rational roots: `-2` or a principal complex root |
| 7 | `norm([3,4])` | | vector norm |
| 8 | `norm([1,2;3,4])` | | which matrix norm the one-argument form means |
| 9 | `eigVc([1,2;3,4])` | `[-0.824565 -0.415974; 0.565767 -0.909377]` | vector output shape: columns, unit 2-norm, decimals |
| 10 | `eigVl([1,2;3,4])` | `{-0.372281, 5.37228}` | confirms the name we route to Giac; ascending, decimals |
| 11 | `5!` | | that factorial is an operator, and how it prints |
| 12 | `[1,2;3,4]^T` | | the transpose operator, as typed |
| 13 | `rowAdd([1,2;3,4],1,2)` | | whether row2 is added to row1 in place |
| 14 | `rowSwap([1,2;3,4],1,2)` | | same question for the swap |
| 15 | `1_m ▶ _ft` | | the conversion operator as typed (the menu inserts the glyph) |

## 2. Angle setting

**Angle = Degree**, then:

| # | Entry | Result |
| --- | --- | --- |
| 16 | `arcsin(1)` | `90` |
| 17 | `sin(45)` | `√2/2` (stacked) |

Also 2026-12-05: `sin(15)` → `(√3−1)·√2/4` (printed unexpanded), `arcsin(0.5)` → `30.`
(the dot is the approximate literal, not the angle).

**Angle = Gradian**, then:

| # | Entry | Result |
| --- | --- | --- |
| 18 | `arcsin(1)` | `100` |
| 19 | `sin(100)` | `1` |

Also `sin(50)` → `√2/2`, as a right angle in gradians.

**Angle = Radian** (back to the default), then:

| # | Entry | Result |
| --- | --- | --- |
| 20 | `arcsin(1)` | `π/2` (stacked) |

Also `sin(π/12)` → `(√3−1)·√2/4`, so the exact table is not degrees-only.

## 3. Finance (the signs are the whole question)

Real signature, from the catalog: `tvmPmt(N, I, PV, FV, [PpY], [CpY], [PmtAt])`.
One canonical loan — 30 years, 6% nominal, monthly, present value 200 000, no
future value — typed six ways:

| # | Entry | Result |
| --- | --- | --- |
| 21 | `tvmPmt(360, 6, 200000, 0, 12, 12)` | `-1199.1` |
| 22 | `tvmPmt(360, 6, -200000, 0, 12, 12)` | `1199.1` — the sign flips with `PV` |
| 23 | `tvmPmt(360, 6, 200000, 0, 12, 12, 1)` | `-1193.14` — `PmtAt` = 1 pays at the beginning |
| 24 | `tvmFV(360, 6, -200000, tvmPmt(360, 6, -200000, 0, 12, 12), 12, 12)` | `5.E-9` — the pmt put back in, and the float noise with it |
| 25 | `tvmI(360, 200000, tvmPmt(360, 6, 200000, 0, 12, 12), 0, 12, 12)` | `6.` |
| 26 | `tvmPV(360, 6, tvmPmt(360, 6, 200000, 0, 12, 12), 0, 12, 12)` | `200000.` |
| 27 | `tvmN(6, 200000, tvmPmt(360, 6, 200000, 0, 12, 12), 0, 12, 12)` | `360.` |
| 28 | `tvmI(360, 200000, 0, 0, 12, 12)` | `"Error: No sign change."` — a named failure, not `undef` |

## 4. Constants and units

The catalog gives each constant's value and unit but not the typed name; the
software inserts them from a menu glyph.

| # | Entry | Result |
| --- | --- | --- |
| 29 | `_c` | exact or decimal, and its unit |
| 30 | `_g` | |
| 31 | `_h` | |
| 32 | `_G` | |
| 33 | `convert(1_m, _ft)` | **echoed, unevaluated** (`convert(1.·_m, 0.3048·_m)`): there is no `convert` function, only the `▶` operator. It also shows `_ft` = `0.3048·_m` |
| 34 | `3_m + 2_ft` | which side's unit wins — measured: `3.6096·_m`, the left one |

And `irr`, from the same session (catalog: `irr(CF0, CFList [,CFFreq])`):

| Entry | Result |
| --- | --- |
| `irr(-100,110)` | `"Error: Argument must be a list"` |
| `irr(-100,{110})` | `10.` — a **percent** per period, and the flows are a list |
| `irr(-100,{110},1)` | `"Error: Argument must be a list"` — `CFFreq` is a list too |

## 5. Number formats (the second batch `PLAN.md` asks for)

For each block: set **Display Digits**, then enter these five once — five, because
exact and approximate display differently (`display.md`).

`1/3` · `22/7` · `2^0.5` · `123456789` · `0.000123456`

| # | Display Digits | `1/3` | `22/7` | `2^0.5` | `123456789` | `0.000123456` |
| --- | --- | --- | --- | --- | --- | --- |
| 35 | Float 2 | `1/3` | `22/7` | `1.4` | `123456789` | `1.2E-4` |
| — | Float 6 | `1/3` | `22/7` | `1.41421` | `123456789` | `0.000123` |
| 36 | Float 12 | `1/3` | `22/7` | `1.41421356237` | `123456789` | `0.000123456` |
| 37 | Fix 0 | `1/3` | `22/7` | `1.` | `123456789` | `1.E-4` |
| — | Fix 3 | `1/3` | `22/7` | `1.414` | `123456789` | `1.235E-4` |
| 38 | Fix 12 | `1/3` | `22/7` | `1.41421356237` | `123456789` | `0.000123456000` |

Exponential Format, Display Digits back to **Float 6** (the `2^0.5` and `1.5` columns
were probed too, because Normal and Scientific are indistinguishable on a large
approximate value):

| # | Exponential Format | `123456789.0` | `0.000123456` | `1.5` | `2^0.5` |
| --- | --- | --- | --- | --- | --- |
| 39 | Scientific | `1.23457E8` | `1.23456E-4` | `1.5E0` | `1.41421E0` |
| 40 | Engineering | `123.457E6` | `123.456E-6` | `1.5E0` | `1.41421E0` |
| — | Normal | `1.23457E8` | `0.000123` | `1.5` | `1.41421` |

## 6. Regression shapes

`SinReg X, Y [,Iterations] [,Period]` — bare lists, no parentheses, no start values.

| # | Entry | Result |
| --- | --- | --- |
| 41 | `SinReg {1,2,3,4,5,6},{0.5,0.9,0.5,-0.5,-0.9,-0.5}` | the answer shape, and its default iterations |
| 42 | `SinReg {1,2,3,4,5,6},{0.5,0.9,0.5,-0.5,-0.9,-0.5}, 3, 6.3` | what Iterations and Period change |
| 43 | `LinRegMx {1,2,3},{3,5,7}` | the shape our `LinReg` claims: `{2., 1., 1.}` |
| 44 | `LinRegBx {1,2,3},{3,5,7}` | whether it differs from `LinRegMx`, and how |

## Turning this into fixtures

Each filled row becomes one of:

- a `[[case]]` in `fixtures/functions.toml` (`input`, `expected`), for values;
- a row in `docs/spec/display.md`, for anything that changes with a setting;
- a line in the `Progress log` of `PLAN.md`, for a convention that explains a code
  change. Name the measurement, not the intention.
