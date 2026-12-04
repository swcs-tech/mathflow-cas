# Function coverage

The P2 gate is a matrix of what the device documents against what we implement.
This is the honest state: it lists what exists, what is measured, and what is not
there yet. Nothing here is silently missing — an unimplemented name answers
`unknown function: <name>`.

Measured conventions are marked **M** (checked on the device, see
`display.md`); **A** means "assumed, needs an oracle pass". Names and arities come
from the device's own catalog (`catalog-status.md`), which is where a name that
neither document lists is a bug rather than an omission.

## Implemented (82 + entry commands, `!` postfix, four constants)

Where the catalog spells a name differently, both spellings work: the device's is
primary, ours stays as an alias. `catalog-status.md` lists all 18 spelling
corrections, including the three the device rejects outright (`asin` and friends,
which it echoes unevaluated, and which we removed rather than alias).

| Family | Names | Exactness |
| --- | --- | --- |
| Trigonometry | `sin` `cos` `tan` | exact at **every** multiple of fifteen degrees in degrees and gradians, from Q4's table: rationals (`sin 30` → `1/2`) and radicals (`sin 15` → `(√6 - √2) / 4`, `cos 15` → `(√6 + √2) / 4`, `tan 15` → `2 - √3`), signs by quadrant; every other angle is a decimal. Radian multiples of π are still open (unmeasured on the device) |
| Inverse trigonometry | `arcsin` `arccos` `arctan` | decimal, in the document's angle unit **A** (Radian `arcsin(1)` → `π/2` is **M**; degrees and gradians are open). Measured: `asin` is **not** a device name — it echoes unevaluated |
| Hyperbolic | `sinh` `cosh` `tanh` | decimal |
| Powers and roots | `sqrt` (`√`), glyph radicals `∛ ∜ ⁿ√` (internal call `nthRoot`), `^` with rational exponents | `√n` symbolically **M**; a negative base with an odd denominator takes the real root **M** (`(-8)^(1/3)` → `-2`, `(-8)^(2/3)` → `4`), while an even denominator stays `"Error: Non-real result"` **M**; `8^(1/3)` → exact `2` and `2^(1/3)` stays symbolic **M** — the defect the memo recorded is fixed, and the glyphs now lex, parse and print. Printing `∛2` where the device prints `2^(1/3)` is the **decided divergence** (`decision.md`, Q3) |
| Logarithms | `ln` `log` (`log(x)` is base 10, `log(x,b)` takes a base) `exp` | decimal; `ln(e)` stays symbolic until the CAS simplifies it |
| Bases | Base = `dec`/`bin`/`oct`/`hex`; literals `0b1010`, `0o17`, `0hFF` | measured: with Base = Hex, `255` → `0hFF`, `10+6` → `0h10`, `0b1010` → `0hA`, `1010` → `0h3F2`, and a fraction keeps its form |
| Rounding | `floor` `ceiling` (alias `ceil`) `round` `sign` | **M**: exact input stays exact (`floor(3/2)` → `1`), approximate input keeps its dot (`floor(1.2)` → `1.`); `round(x)` rounds to the **display digits** and is always approximate (`round(2.5)` → `2.5`, `round(2)` → `2.`), while `round(x, n)` rounds to `n` decimals half away from zero (`round(2.5,0)` → `3.`) |
| Number theory | `mod` `gcd` `lcm` `factorial` `gamma` `nCr` `nPr` `isPrime` | exact integers, and `gamma` is exact on a whole number (`gamma(5)` → `24`) while a fractional argument is a decimal; `mod` is the non-negative remainder **M** (`mod(-7,3)` → `2`); `isPrime` answers a **truth value** **M** (`isPrime(2)` → `true`, and `isPrime(1)`, `isPrime(0)`, `isPrime(-7)` → `false`), by trial division up to 10^12 and a domain error past that |
| Aggregates | `min` `max` (variadic) | keeps the winning argument's exactness |
| Statistics | `mean` `median` `stDevSamp` (alias `stdev`) `stDevPop` `varSamp` (alias `variance`) `varPop` | **M**: the variance is exact on exact input (`varSamp({1,2,3,4})` → `5/3`, `varPop` → `5/4`), and the deviations take the root of that exact variance, so `stDevSamp` prints `√15 / 3` and `stDevPop` `√5 / 2` — Q2's normal form, matching the device up to the stacked fraction |
| Complex | `i` `conj` `real` `imag` `angle` (alias `arg`) `abs` | exact parts (`i^2` is `-1`, `abs(3+4i)` is `5`); only where Complex Format allows it **M** |
| Lists | `dim` `sum` `product` `cumSum` (alias `cumulativeSum`) `countIf` `sumIf` `mean` `median` `stdev`, and `{…}` literals | elementwise `+ - * /` on equal lengths; `mean`/`median` of exact input stay exact. **M**: `sum`/`product` take an optional slice whose indices are **1-based and inclusive** (`sum({1,2,3},2)` → `5`, `sum({1,2,3},0,2)` → `"Error: Domain error"`), and `cumSum({1,2,3})` → `{1, 3, 6}`. `countIf`/`sumIf` filter by **equality**, not by a criteria language: `countIf({1,2,3},2)` → `1`, `sumIf({1,2,3},2,{10,20,30})` → `20`, and every string form answers `0` **M** |
| CAS signs | `∫(f, x, low, high)`, `Σ(f, k, low, high)`, `∏(f, k, low, high)`, `lim(f, x, a)`, `seq(f, k, low, high)`, `eigenvals(matrix)` typed with the device's own signs; `Σ` with four arguments is the sum sign, a bare `sum(...)` stays the list function |
| CAS entry | `simplify(...)` `expand(...)` `factor(...)` `solve(eq[, x])` `diff(expr[, x])` `integrate(expr[, x])` `approx(...)` as typed | routed to the algebra system with the argument **as written**, so `solve(x^2-4=0, x)` keeps its `=` |
| Regression | `LinReg` `QuadReg` `ExpReg` `LnReg` (alias `LogReg`) `PowerReg` | least squares on the normal equations; `LinReg` also reports `r²` |
| List operators | `SortA` (alias `sortA`) `augment` | — |
| Distributions | `normPdf` `normCdf` `invNorm` `binomPdf` `chi2Cdf` `tCdf` (alias `tcdf`) `invt` (alias `invT`) `invChi2` `poissPdf` (alias `poissonPdf`) `geomPdf` (alias `geometricPdf`) | decimals; `erf` (A&S 7.1.26, normalised so `erf(0)` is 0), regularized gamma and beta by series/continued fraction; `binomPdf` is exact in its combinatorics |
| Finance | `npv` `irr` `tvmPmt` `tvmI` `tvmPV` `tvmFV` `tvmN` | **M**: `tvmPmt(360, 6, 200000, 0, 12, 12)` → `-1199.1`; cash in is positive, `[PpY] [CpY] [PmtAt]` default to 1, 1, 0, and the five solvers invert each other |
| Matrices | `[1, 2; 3, 4]` literals, `det` `transpose` `identity` `inv` `rref` `rowAdd` `rowSwap` `mRow` `mRowAdd` `subMat` `rowDim` `colDim` `rowNorm` `norm` | `det` is exact when every entry is exact; `rowAdd([1,2;3,4],1,2)` → `[1, 2; 4, 6]` **M**; `norm` is Euclidean for a vector, Frobenius for a matrix, and exact (`√30`) **M**; `inv`/`rref` eliminate over floats and say `undef` for a singular matrix. **M**: `mRow(2,[1,2;3,4],1)` → `[2, 4; 3, 4]`, `mRowAdd(2,[1,2;3,4],1,2)` → `[1, 2; 5, 8]` (row **i2** changes), `subMat`'s four indices are optional, positional and clamped (`subMat([1,2;3,4;5,6],2)` → `[3, 4; 5, 6]`), `rowDim`/`colDim` answer one, and `rowNorm` is the largest row sum of absolute values (`rowNorm([1,-2;3,4])` → `7`) |
| Units | `_m _s _kg _A _K _mol _cd _g _Hz _N _J _W _C _V _Pa _min _hr _ft _in _yd _mi _lb`; `3_m+2_ft` → `3.6096·_m` **M** | seven SI dimensions plus a scale; `+`/`-` convert into the left operand's unit and refuse unlike dimensions, `*`/`/` combine them; the device separates value and unit with `·` and chains negative powers as `/_kg/_s²`, both **M** |
| Constants | `_c` `_g` `_h` `_G` | **M**: approximate values carrying units — `_c` → `2.99792E8·_m/_s` at `Float6`, `_g` → `9.80665·_m/_s²`; the hour is `_hr`, because `_h` is Planck |
| Operators | postfix `!` | **M**: `5!` → `120`, `2^3!` → `64` (it binds tighter than `^`, **A**), and `factorial(x)` stays as our alias |

Every entry carries its arity (`Fixed`, `Range`, `AtLeast`), so `max(1,2,3)` and
`log(8,2)` report a real arity error rather than a wrong answer.

## Remaining, by the device's own menus

**Status** is one of:

- **measure** — the number is not yet read off the device. The query is in
  `oracle-sheet.md`; do not guess it, a plausible guess is a wrong answer with a
  confident face. The *name and arity* are not in this bucket any more: those come
  from the catalog (`catalog-status.md`).
- **math** — the convention is known, the arithmetic is missing. Writable today.
- **P4/P7** — out of scope for v1 by `PLAN.md`, listed so it is not silently absent.

| Group | Names | Status |
| --- | --- | --- |
| Regression | `SinReg X, Y [,Iterations] [,Period]` | **math + measure**: no start values, and the device's own iteration is unverified |
| Units, remaining | the `▶` conversion operator (`1_m▶_ft` → `3.28084·_ft` **M**) | **math**: the unit type is in, the operator is not |
| Matrices, remaining | `eigVl` (list of eigenvalues), `eigVc` (columns), `SortD` | **M + decided** for the eigen pair: a **2×2 with whole-number entries** is answered exactly here — `eigVl([1,2;3,4])` → `{(5 - √33) / 2, (5 + √33) / 2}`, `eigVc` → unnormalised columns `[4, 4; 3 - √33, 3 + √33]` — which is Q1 = B and therefore **not** the device's decimals and unit norms. A negative discriminant is `"Error: Non-real result"` **M**; a defective matrix is `"Error: Matrix is not diagonalisable"` (**decided** 2026-12-04, Q1 — the device answers a duplicate column with `1.E-15` of noise, which is not an answer). Larger matrices, or non-integer entries, still go to the algebra system. `SortD` is **unblocked but unbuilt**: measured, it takes a *list variable* (`SortD List1`), not a literal; `study-calc-eval`'s `Scope` provides the read and the write, and `parse_statement` now reads the store sign (`:=x …` and `… → x`), so what is left is the app holding one `Scope` |
| Complex | complex `exp`/`ln`, `solve` over complex roots | **math**: `Complex` holds the arithmetics; the choice of polar vs rectangular follows the `Real or Complex Format` setting |
| Operators, remaining | postfix `T` (transpose) — `[1,2;3,4]^T` is `"Error: Invalid data type"` **M**, so the real key is still unmeasured | **measure** |
| Lists | `Σ`/`∏` over a list, `sum(List, Start, End)`, `cumSum`, `sumIf`, `countIf` | **math** |
| CAS entry | `seq(…[,Step])`, `lim(…[,Direction])` | **math**: the extra argument is now known to be an argument |
| Programming | `If` `For` `While`, `Local`, `Define` | P7: Program Editor |
| Spreadsheet, Data & Statistics | cells, column formulas, stat plots, the `*Reg` families with `Freq`/`Category` | P4 |

Every name in the **measure** rows is a numbered query in `oracle-sheet.md`. When
an answer comes back, it lands in `fixtures/functions.toml` (or `display.md`, if it
is a settings question), its row here moves to done, and the **A** marks in the
table above become **M**.

### The documented-function gate

P2's accept line is "every documented device function → status", and that gap is
now closed as data rather than as prose: `fixtures/oracle/catalog.txt` holds all
465 catalogued names with their syntax, `catalog-status.md` holds the diff against
`FUNCTIONS` and the 18 spelling corrections it produced. A name that is in neither
the catalog nor this file is the remaining hole, and it shows up as
`unknown function: <name>` rather than as silence.

## How to grow this

1. Add the entry to `FUNCTIONS` in `study-calc-eval` with its real arity.
2. Add golden cases to `fixtures/functions.toml` — exact ones for exact outputs.
3. If the device's convention is guessed, mark it **A** here and capture it in the
   next oracle batch.

The equivalence suite (`crates/study-calc-giac/tests/equivalence.rs`) covers the
symbolic side; this file covers the numeric one.
