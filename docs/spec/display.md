# Display and modes, measured on the device

Measured on **TI-Nspire CX CAS Student Software 5.4.0.259** (trial), CX II CAS
handheld, 2026-12-03, by typing into the real calculator window and reading the
result column. Screenshots: `fixtures/oracle/screens/`. Anything not listed here
is still an assumption, not a fact.

## The settings that decide everything

`File > Settings > Document Settings…`, as the trial's own new document ships them:

| Setting | Trial default | Values seen |
| --- | --- | --- |
| Display Digits | **Float6** | `Float`, `Float1`…`Float12`, `Fix0`…`Fix12` |
| Angle | **Radian** | Radian, Degree, Gradian |
| Exponential Format | **Normal** | Normal, Scientific, Engineering |
| Real or Complex Format | **Real** | Real, Rectangular, Polar |
| Calculation Mode | **Auto** | Auto, **Exact**, **Approximate** |
| CAS Mode | On | On, Off |
| Vector Format | Rectangular | |
| Base | Decimal | |
| Unit System | SI | |

Every golden must carry these, because the same input prints differently in each
combination.

## Calculation Mode

Same expressions, three modes, typed exactly as shown:

| Input | Exact | Auto (default) | Approximate |
| --- | --- | --- | --- |
| `1.5` | `3/2` | `1.5` | `1.5` |
| `0.1+0.2` | `3/10` | `0.3` | `0.3` |
| `1.5-3/2` | `0` | `0.` | `0.` |
| `2^0.5` | `√2` | `1.41421356237` | `1.41421356237` |
| `pi` | `π` | `π` | `3.14159265359` |
| `1/3` | `1/3` | `1/3` | `0.333333333333` |
| `2*3` | `6` | `6` | `6.` |

What that means for us:

- A **decimal literal is exact only in Exact mode**. In Auto it is an approximate
  value (`1.5-3/2` → `0.`), which is why the same keystrokes print `3/2` in one
  mode and `1.5` in another.
- **Symbolic results are normal**, not an edge case: `π` and `√2` are what Auto and
  Exact print. A model that can only hold rationals and floats cannot be faithful
  here — this is the P1 value-type decision, now measured rather than assumed.
- Approximate mode approximates *everything*, including integer arithmetic
  (`2*3` → `6.`).

## Display Digits

`Float` shows **12 significant digits**, not 14:

| Expression | Float | Float6 |
| --- | --- | --- |
| `2^0.5` | `1.41421356237` | `1.41421` |
| `pi` (Approximate) | `3.14159265359` | `3.14159` |
| `1/3` (Approximate) | `0.333333333333` | `0.333333` |

So `Float` = 12 significant digits; `FloatN` = N significant digits. The trial's
own document ships `Float6`, which is why an unwary capture session records
6-digit results as if they were the device's.

## Display Digits does not reach exact values

Measured with **Display Digits = Fix 2**, **Calculation Mode = Auto**:

| Input | Result | What it shows |
| --- | --- | --- |
| `1/3` | `1/3` | an exact fraction keeps its form |
| `1/8` | `1/8` | same |
| `22/7` | `22/7` | same |
| `pi` | `π` | a symbol keeps its form |
| `2^0.5` | `1.41` | an approximate result obeys the digits setting |
| `1.0/3` | `0.33` | a decimal literal is approximate, so it obeys |
| `0.1+0.2` | `0.30` | `Fix` **pads** to the digit count, it does not trim |
| `1/3*3` | `1` | exact stays exact: the display never rounds the stored value |

So Display Digits is a presentation rule for **approximate** values only. The
value keeps its kind, and an exact answer is not silently decimalised by a
formatting setting. This is the opposite of what we assumed when the item was
opened as a defect; the engine was already right.

## When the exponent form appears

Neither threshold was what we assumed (`< 1e-5`, `>= 1e14`):

| Input | Result | Note |
| --- | --- | --- |
| `0.01` | `0.01` | decimal |
| `0.001` | `0.001` | decimal |
| `0.0001` | `1.E-4` | exponent: `\|x\| < 1e-3` — this is the plain `Float` mode; Float6 prints `0.0001` |
| `0.00001` | `1.E-5` | |
| `0.000999` | `9.99E-4` | the threshold, confirmed from the other side |
| `1.5*10^9` | `1500000000.` | 10 digits before the point |
| `1.5*10^10` | `15000000000.` | |
| `1.5*10^11` | `150000000000.` | 12 digits, still decimal |
| `1.5*10^12` | `1.5E12` | exponent: `\|x\| >= 1e12` |

Format details: `E` is uppercase with no `+` sign (`1.5E12`, `1.E-4`); a whole
mantissa keeps its **trailing dot** (`1.E-4`) because it is approximate; an
approximate whole number keeps its dot too (`1500000000.`, `6.`).

## Undefined results

Three different shapes, not one:

| Input | Result column | Shape |
| --- | --- | --- |
| `1/0` | `undef` | bare word, no quotes |
| `0^-1` | `undef` | bare word |
| `sqrt(-1)` (Real format) | `"Error: Non-real result"` | quoted text as the value |

Nothing pops a dialog; the answer is a value in the result column. Our CLI
already prints errors to stderr — the device prints `undef` on the screen, so the
UI layer must render these as values.

## Precedence, confirmed

| Input | Result | Meaning |
| --- | --- | --- |
| `6/2(1+2)` | `9.` | implied multiplication has the **same** precedence as `/`, left to right |
| `1/2*4` | `2.` | same |
| `-2^2` | `-4` | `^` binds tighter than a leading minus |
| `2^3^2` | `512` | `^` is right-associative |

(The entry line prints implied multiplication as `·`, and the space bar on the PC
keyboard types that same `·`, which is why `2 3` arrives as `2·3`.)

## Rounding, measured (2026-12-04, Float6, Radian, Auto)

The rounding family does **not** round to integers unless you ask it to, and it
keeps the dot when the argument was approximate.

| Input | Result | Meaning |
| --- | --- | --- |
| `round(2.5)` | `2.5` | the one-argument form rounds to the **display digits**, here 6 |
| `round(2.6)` | `2.6` | same |
| `round(1.23456789)` | `1.23457` | six significant digits, so `Float n` is the digit count |
| `round(2)` | `2.` | even an exact integer comes back approximate |
| `round(2.5, 0)` | `3.` | given digits, it rounds to that many decimals, half away from zero |
| `round(-2.5, 0)` | `-3.` | the negative half settles it: **away from zero**, not toward +∞ (which would give `-2`) |
| `floor(1.2)` | `1.` | rounds, keeps the dot |
| `ceiling(1.2)` | `2.` | same |
| `ceiling(-1.2)` | `-1.` | toward positive infinity |
| `floor(3/2)` | `1` | exact input, exact answer, no dot |
| `mod(-7,3)` | `2` | non-negative remainder, no dot: an exact integer |

So exactness follows the *input*, except for the one-argument `round`, which is a
display operation and always approximate. Our engine matches all ten.

## Finance, statistics, matrices: exact where the input is

Same session, same defaults. Two rules came out of it: the device returns **exact**
answers for exact input well beyond arithmetic, and the TVM solvers use one sign
convention.

| Input | Result | Meaning |
| --- | --- | --- |
| `tvmPmt(360, 6, 200000, 0, 12, 12)` | `-1199.1` | cash that arrives is positive, so a payment is negative |
| `tvmPmt(360, 6, -200000, 0, 12, 12)` | `1199.1` | the sign follows `PV` |
| `varSamp({1,2,3,4})` | `5/3` | exact fraction |
| `varPop({1,2,3,4})` | `5/4` | population divisor |
| `stDevSamp({1,2,3,4})` | `√15/3` | a radical, rationalised |
| `stDevPop({1,2,3,4})` | `√5/2` | same |
| `norm([3,4])` | `5` | vector 2-norm, exact |
| `norm([1,2;3,4])` | `√30` | matrix norm is Frobenius, exact |
| `rowAdd([1,2;3,4],1,2)` | `[1 2; 4 6]` | row2 ← row1 + row2; row1 untouched |
| `rowSwap([1,2;3,4],1,2)` | `[3 4; 1 2]` | |
| `5!` | `120` | factorial is the postfix operator |
| `_c` | `2.99792E8 · _m/_s` | the constant's name is `_c`, and it carries units |

Four things it refuses, which are as much a measurement as the answers:

| Input | Result | Meaning |
| --- | --- | --- |
| `SortA({3,1,2})` | `"Error: Argument must be a variable name."` | `SortA`/`SortD` take a *list variable*, not a literal |
| `SortD({3,1,2})` | same | |
| `[1,2;3,4]^T` | `"Error: Invalid data type"` | transpose is not typed as `^T`; it needs the keyboard's `T` glyph |

Measured again on 2026-12-05, the inversions put the device's own payment back in and
each returns its argument, all carrying the approximate dot:

| Input | Result |
| --- | --- |
| `tvmPmt(360,6,200000,0,12,12,1)` | `-1193.14` (paying at the beginning costs less) |
| `tvmI(360,200000,tvmPmt(360,6,200000,0,12,12),0,12,12)` | `6.` |
| `tvmPV(360,6,tvmPmt(360,6,200000,0,12,12),0,12,12)` | `200000.` |
| `tvmN(6,200000,tvmPmt(360,6,200000,0,12,12),0,12,12)` | `360.` |
| `tvmI(360,200000,0,0,12,12)` | `"Error: No sign change."` — named, not `undef` |
| `irr(-100,{110})` | `10.` — the flows are a **list**, and the answer is a **percent** |
| `irr(-100,110)` | `"Error: Argument must be a list"` |
| `irr(-100,{110},1)` | same: `CFFreq` is a list too |
| `convert(1_m,_ft)` | echoed, unevaluated: **`convert` is not a function**; the `▶` operator is the only form |

We match the TVM signs, `norm` (both forms, exactly), `rowAdd`, `rowSwap`,
`varSamp`, `varPop` and `5!` is still open. We do **not** yet match `stDevSamp` and
`stDevPop`, which we print as decimals rather than as the device's rationalised
radicals (`√15/3`, `√5/2`) — the variance underneath is already exact, so the gap is
in taking the root symbolically. `SortA`/`SortD` over a literal is a real divergence:
we sort, the device refuses.

## Constants, units, eigenvalues, and the bare-list regression form

| Input | Result | Meaning |
| --- | --- | --- |
| `_c` | `2.99792E8 · _m/_s` | the typed name is `_c` |
| `_g` | `9.80665 · _m/_s²` | |
| `_h` | `6.62607E-34 · _kg·_m²/_s` | |
| `_G` | not typed in this session | still open |
| `1_m▶_ft` | `3.28084 · _ft` | conversion is the `▶` operator and it **pastes**, so it is typeable text |
| `3_m+2_ft` | `3.6096 · _m` | the left operand's unit wins, which is what we do |
| `eigVl([1,2;3,4])` | `{-0.372281, 5.37228}` | eigenvalues as a **list**, decimals |
| `eigVc([1,2;3,4])` | `[-0.824565 -0.415974; 0.565767 -0.909377]` | vectors as matrix **columns**, decimals |
| `approx((5+sqrt(33))/2)` | `5.37228` | the `eigVl` digits are exactly `(5±√33)/2`, printed to 6 significant digits |
| `approx((5-sqrt(33))/2)` | `-0.372281` | same, and note the list is **ascending** |
| `eigVl([1,1;0,2])` | `{1., 2.}` | integer eigenvalues still carry the approximate dot: the list is never exact |
| `eigVc([1,1;0,2])` | `[1. 0.707107; 0. 0.707107]` | integer eigenvectors `(1,0)`,`(1,1)` come back **unit-normalised**, hence irrational |
| `eigVl([1,1;0,1])` | `{1., 1.}` | defective matrix: repeated eigenvalue, **no error** |
| `eigVc([1,1;0,1])` | `[1. -1.; 0. 1.E-15]` | second column is the *same* eigenvector plus `10⁻¹⁵` of noise — not a basis, not an error |
| `eigVl([0,-1;1,0])` | `"Error: Non-real result"` | complex spectra are **refused** in real mode |
| `LinRegMx {1,2,3},{3,5,7}` | `Done` | the bare-list form **stores** into stat variables, it does not return numbers |
| `SinReg {…},{…}` | `Done` | same |
| `stat.b` | `stat.b` | echoed, so the stored names are not `stat.b` — unmeasured |
| `8^(1/3)` | `2` | exact, no dot: a perfect q-th root of an exact base is exact |
| `8^(2/3)` | `4` | same |
| `2^(1/3)` | `2^(1/3)` | not a perfect root, so it stays **symbolic** — a power with a stacked fraction, not `∛2` |
| `(-8)^(1/3)` | `-2` | a negative base with an odd denominator takes the **real** root |
| `(-8)^(1/2)` | `"Error: Non-real result"` | confirmed again |
| `stDevSamp({1,2,3,4})` | `√15/3` | the root of the exact variance, rationalised — **Q2's normal form is what makes this match** |
| `stDevPop({1,2,3,4})` | `√5/2` | same |
| `sin(15)` | `(√6−√2)/4` | every multiple of fifteen degrees is exact (Q4) |
| `sin(45)` | `√2/2` | the device's own answer; the numeric fallback we used to record here was a gap |

## Lists, matrices, primes, and the optional arguments

One session, default settings. What it settled, all of it now implemented:

| Input | Result | Meaning |
| --- | --- | --- |
| `isPrime(2)` | `true` | a **truth value**, not `1` |
| `isPrime(1)` `isPrime(0)` `isPrime(-7)` `isPrime(4)` | `false` | one is not prime, and negatives never are |
| `mRow(2,[1,2;3,4],1)` | `[2 4; 3 4]` | the scalar is **first**, and the index is 1-based |
| `mRowAdd(2,[1,2;3,4],1,2)` | `[1 2; 5 8]` | **row 2** becomes `row2 + 2·row1`, so the second index is the row that changes |
| `subMat([1,2,3;4,5,6;7,8,9],2,2)` | `[5 6; 8 9]` | startRow, startCol, then the rest of the matrix |
| `subMat([1,2,3;4,5,6],1,2,3)` | `[2 3; 5 6]` | the third number is **endRow**, and an end past the matrix is clamped |
| `subMat([1,2;3,4;5,6],2)` | `[3 4; 5 6]` | a lone startRow means rows 2..end, not one row |
| `rowDim([1,2;3,4])` `colDim([1,2;3,4])` | `2`, `2` | one number each |
| `rowNorm([1,-2;3,4])` | `7` | the **largest row sum of absolute values** (3 vs 7), not the largest entry |
| `cumSum({1,2,3})` | `{1, 3, 6}` | running totals; the catalog also carries `cumulativeSum` |
| `sum({1,2,3},2)` | `5` | a start index means "from there to the end" |
| `sum({1,2,3},2,3)` | `5` | **1-based and inclusive** |
| `sum({1,2,3},0,2)` | `"Error: Domain error"` | an index of 0 is an **argument** error, worded differently from the `undef` of `1/0` |
| `product({1,2,3},2)` | `6` | same optional slice |
| `seq(k^2,k,1,5,2)` | `{1, 9, 25}` | the fifth argument is the **step** |
| `lim(sin(x)/x,x,0,-1)` | `1` | the entry line prints `lim(x→0⁻)`; the fourth argument is the side |

The refusal edges, measured in the same session:

| Input | Result | Meaning |
| --- | --- | --- |
| `subMat([1,2;3,4],5)` | `"Error: Domain error"` | a **start** past the matrix is refused (an end past it is clamped) |
| `subMat([1,2;3,4],0)` | `"Error: Domain error"` | indices start at one |
| `subMat([1,2;3,4],2,2,1,1)` | `[1 2; 3 4]` | an **end before its start is swapped**, not refused |
| `mRow(2,[1,2;3,4],0)` `(…]`,3)` | `"Error: Domain error"` | row 0 and a row past the matrix, the same class |
| `rowAdd([1,2;3,4],1,3)` | `"Error: Domain error"` | so the row helpers share one refusal |
| `sum({1,2,3},5)` | `"Error: Domain error"` | a start past the list, too |
| `sum({1,2,3},2,1)` | `"Error: Domain error"` | unlike `subMat`, a **list slice does not swap** its bounds - the asymmetry is measured, not a slip |

So a bad *index* is always `"Error: Domain error"` — never `undef`, and never a
dialog in the result column (the modal appears while the entry line still has
focus, and dismissing it with Enter leaves the quoted string behind).

### `countIf` / `sumIf`: equality, not a criteria language

The catalog writes `countIf(List, Criteria)`, which reads like TI's documented
comparison string. It is not one on this device:

| Input | Result | Meaning |
| --- | --- | --- |
| `countIf({1,2,3},2)` | `1` | the second argument is a **value to match** |
| `countIf({1,2,2},2)` | `2` | equality, counted |
| `sumIf({1,2,3},2)` | `2` | the matching elements, summed |
| `sumIf({1,2,3},2,{10,20,30})` | `20` | with a sum list, the matching **positions** |
| `sumIf({1,2,2},9,{10,20,30})` | `0` | no match, no sum |
| `countIf({1,2,3},">2")` | `0` | a string is never *equal* to a number |
| `countIf({1,2,3},">=2")` `(…,"<=2")` `(…,">1 and <4")` | `0` | so every comparison string answers zero |
| `countIf({1,2,3},<=2)` | syntax error | an unquoted comparison does not parse either |

That measurement is what unblocked the implementation: no text type is needed,
because there is no criteria dialect to support.

**One recorded divergence:** the device *accepts* the string form and answers `0`;
our lexer has no string literal at all, so `countIf({1,2,3},">2")` is
`syntax error: unexpected '"'`. The number that matters (a string matches nothing)
is the same, but the input is refused rather than answered. It becomes exact the day
text values arrive.

The one wording worth keeping: the device has **two** failure styles. A division by
zero is a *value*, `undef`; an argument outside its domain is `"Error: Domain error"`.
Our engine had only the first, so `EvalError::DomainError` is new and the index
checks use it.

The bare-list distinction is the important one for our regression family: with
parentheses the call returns a value, without them it computes and stores. We
implement only the value form.

## Inverse trigonometry has no short name

| Input | Result | Meaning |
| --- | --- | --- |
| `asin(1)` | `asin(1)` | **not a function**: an unknown name is echoed, unevaluated |
| `arcsin(1)` | `sin⁻¹(1)` → `π/2` | the real name; printed math, not `arcsin` |
| `acos(0)` | `acos(0)` | echoed too, so only `arccos` exists |

The entry column shows the device's printed form (`sin⁻¹(1)`, a stacked `π/2`),
which is the Textbook display mode — the answer is the same value either way.

## The page, its furniture and the drawn radical

Measured off the software's own screen at 150%, 200% and 400% zoom
(`fixtures/oracle/screens/device-page-header.png`, `device-radical.png`), and quoted
in **device pixels** — the scale the handheld's 320×240 screen is drawn at, so a
measurement at 150% zoom is divided by 1.5, at 400% by 4.

| Part | Measurement |
| --- | --- |
| Page content | 305 px wide inside a 320 px screen |
| Title bar | 23 px tall, `#363636`, spanning the page |
| Page tab | 30 px wide, white, its top 5 px below the bar's and its bottom hanging into the page, `1.1` centered on it |
| Document name | centered, near-white, prefixed `*` when unsaved |
| Angle unit | `RAD`, right of the name, before the battery |
| Battery | 9 × 13 px body behind a 1 px near-white outline, 5 × 2 nub on top, filled `#29d23a` |
| Close | a 7 px white `×` at the bar's right end |
| Row height | 32 px minimum — 41 with a radical over a raised exponent, 60 over a stacked fraction |
| Row text | 10 px cap height (a ~14 px font), vertically centered |
| Row insets | 6 px from the page's left edge, 10 px from its right |
| Row rules | none: rows are separated by shading, `#ffffff` and `#f7f7f7` |
| Entry line | the same 32 px row, its caret 6 px in |

### The radical sign

| Part | Measurement |
| --- | --- |
| `√2` | 20 px tall |
| `√(x²+2x−5)` | 27 px tall: a raised exponent grows the sign by 0.7 of a cap |
| `√(1/2)` | 45 px tall: a stacked fraction grows it by 2.5 caps — the growth is **not** linear in rows |
| Width | 6 px, from the hook's tip to the bar's left end |
| Stroke and bar | 1 px each |
| Bar to cap top | 6.5 px over `√2`, 14 px over the raised exponent: the radicand sits at the **bottom** of the sign, so the extra height is above the maths |
| Bar overhang | ~5 px left of the text, ~5 px right of it |
| Hook | 3 px across, 7.5 px down to the vertex — a fixed size, so it sits at 0.62 of the height over `√2` and 0.72 over the exponent |
| Rising stroke | 3 px across 25 px up: within 7° of vertical |
| Vertex | 3 px below the radicand's baseline |

Both are drawn that way in `shell.rs`: the sign is a canvas stroke sized from the
radicand's row count, and the history's furniture is the device's 23 px bar with its
`1.1` tab, `RAD` and battery, over 32 px rows with no rules.

## Number formats, measured 2026-12-05

One session, `Float6` / `Normal` / `Radian` / `Auto` to start, one setting changed at
a time. Every value below is the result column, verbatim.

Display Digits reaches **approximate** values only, and the trial's `Float6` is six
*significant* digits while `Fix6` is six *after the point* — the two words mean
different things:

| Display Digits | `1/3` | `22/7` | `2^0.5` | `123456789` | `0.000123456` |
| --- | --- | --- | --- | --- | --- |
| Float 2 | `1/3` | `22/7` | `1.4` | `123456789` | `1.2E-4` |
| Float 6 (default) | `1/3` | `22/7` | `1.41421` | `123456789` | `0.000123` |
| Float 12 | `1/3` | `22/7` | `1.41421356237` | `123456789` | `0.000123456` |
| Fix 0 | `1/3` | `22/7` | `1.` | `123456789` | `1.E-4` |
| Fix 3 | `1/3` | `22/7` | `1.414` | `123456789` | `1.235E-4` |
| Fix 12 | `1/3` | `22/7` | `1.41421356237` | `123456789` | `0.000123456000` |

Three rules come out of it, none of them obvious:

- **An exact value ignores every digit setting.** `1/3`, `22/7` and `123456789` print
the same at `Float2` and `Fix12`; so does `sin(45)` and `2^0.5` in Exact mode.
- **`FixN` keeps the approximate dot** (`1.`, not `1`) and **switches to E-notation**
when the decimals would not fit the value's magnitude: `0.000123456` is `1.E-4` at
`Fix0` and `1.235E-4` at `Fix3`. A `Fix` mode never prints a bare zero.
- **`Fix12` still stops at 12 significant digits**: `2^0.5` is `1.41421356237` (11
decimals), not the 12 the setting asks for. The display carries twelve digits total.

### Exponential Format

With Display Digits back to `Float6`:

| Format | `123456789.0` | `0.000123456` | `1.5` | `2^0.5` |
| --- | --- | --- | --- | --- |
| Normal | `1.23457E8` | `0.000123` | `1.5` | `1.41421` |
| Scientific | `1.23457E8` | `1.23456E-4` | `1.5E0` | `1.41421E0` |
| Engineering | `123.457E6` | `123.456E-6` | `1.5E0` | `1.41421E0` |

Scientific is *always* an exponent, even `E0`, and trims trailing zeros (`1.5E0`, not
`1.50000E0`); Engineering keeps the exponent a multiple of three. Normal prints plain
decimals while they fit and falls back to E-notation — as `1.23457E8` shows, even for a
value inside the display's width. An **exact** integer is untouched by all three:
`123456789` prints `123456789`.

### Angle

| Angle | `arcsin(1)` | `arcsin(0.5)` | `sin(45)` | `sin(50)` / `sin(100)` |
| --- | --- | --- | --- | --- |
| Radian | `π/2` | | `sin(π/4)` → `√2/2` | |
| Degree | `90` | `30.` | `√2/2` | |
| Gradian | `100` | | | `√2/2` / `1` |

Two corrections to what this file used to say:

- **The radian quarter-turn is exact.** `arcsin(1)` in Radian is `π/2`, not a decimal,
so the trigonometry table is not a degrees-only table.
- **`sin(π/12)` is exact too**, and prints as the *unexpanded* product
`(√3−1)·√2` over `4` — the same value as the `(√6−√2)/4` recorded earlier for
`sin(15)`, printed as a product of surds rather than expanded. Ours answers
`sin(π / 12)`, unevaluated, and that is now a code gap rather than an unknown.
- `arcsin(0.5)` is `30.` with the dot only because `0.5` is an **approximate literal**
in Auto; `arcsin(1)` has no dot.

### What the same session found wrong, and what closing it changed

| Case | Device | Us, before | Us, now |
| --- | --- | --- | --- |
| `2^0.5` at `Fix0` | `1.` | `1` | `1.` |
| `0.000123456` at `Fix0` | `1.E-4` | `0` | `1.E-4` |
| `0.000123456` at `Fix3` | `1.235E-4` | `0.000` | `1.235E-4` |
| `2^0.5` at `Fix12` | `1.41421356237` | `1.414213562373` | `1.41421356237` |
| `0.000123456` at `Float12` | `0.000123456` | `1.23456E-4` | `0.000123456` |
| `0.000123456` at `Float6` | `0.000123` | `1.23456E-4` | `0.000123` |
| `arcsin(1)` in Radian | `π/2` | `1.57079632679` | `π / 2` |
| `arcsin(1)` in Degree | `90` | `90.` | `90` |
| `arcsin(1)` in Gradian | `100` | `100.` | `100` |
| `sin(π/12)` | `(√3−1)·√2/4` | `sin(π / 12)` | `(√6 - √2) / 4` — same value, expanded |

The two rules behind the first six, now in `study-calc-value`:

- **`FixN`** keeps the approximate dot, **never prints a bare zero** (a value too small
  for its decimals goes to an exponent, `1.E-4`), and stops at **twelve digits in
  all**, not twelve decimals.
- **`FloatN`** shows N *decimals* below one (`0.000123` at Float6) and N *significant
  digits* from one up; it only uses an exponent when N decimals would print a zero.
  The plain **`Float`** mode (12 digits, our `Auto`) is different again: it keeps a
  fixed 1e-3 threshold, so `0.001` is decimal and `0.000999` is `9.99E-4` — measured,
  and the reason the two modes cannot share one rule.

Two divergences remain, both recorded rather than fixed:

- **The printed form of a surd product.** The device writes `(√3−1)·√2/4`; our
  normal form expands the product to `(√6 - √2) / 4`. The value matches — this is Q2's
  normal form, not the trigonometry.
- **`round`-level float noise.** `tvmFV(360, 6, -200000, tvmPmt(…) , 12, 12)` is
  `5.E-9` on the device and `0.` here: its arithmetic carries the last bits, ours
  cancels exactly. Matching it would mean emulating the device's rounding, which is a
  design decision, not a bug fix.

## Still unmeasured

- Whether `round(Expr, Digits)` keeps exactness for an exact argument: we assume it
  does, matching `floor(3/2)` → `1`.
- Complex format, units, lists, matrices, and the `.tns` page XML.
- The exact half-away-from-zero tie in `FixN` display rounding: the modes are measured
  above, the tie itself is not (`Fix2` on `1.005`).
