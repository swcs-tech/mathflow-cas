# Function coverage

The P2 gate is a matrix of what the device documents against what we implement.
This is the honest state: it lists what exists, what is measured, and what is not
there yet. Nothing here is silently missing — an unimplemented name answers
`unknown function: <name>`.

Measured conventions are marked **M** (checked on the device, see
`display.md`); **A** means "assumed, needs an oracle pass". Names and arities come
from the device's own catalog (`catalog-status.md`), which is where a name that
neither document lists is a bug rather than an omission.

## Implemented (75 + entry commands)

Where the catalog spells a name differently, both spellings work: the device's is
primary, ours stays as an alias. `catalog-status.md` lists all 18 such pairs.

| Family | Names | Exactness |
| --- | --- | --- |
| Trigonometry | `sin` `cos` `tan` | exact rationals at the measured degree/gradian values, decimal otherwise |
| Inverse trigonometry | `arcsin` `arccos` `arctan` | decimal, in the document's angle unit **A** (Radian `arcsin(1)` → `π/2` is **M**; degrees and gradians are open). Measured: `asin` is **not** a device name — it echoes unevaluated |
| Hyperbolic | `sinh` `cosh` `tanh` | decimal |
| Powers and roots | `sqrt` | exact when it comes out even, `√n` symbolically otherwise **M** |
| Logarithms | `ln` `log(x)` (base 10) `log(x,b)` `exp` | decimal; `ln(e)` stays symbolic until the CAS simplifies it |
| Bases | Base = `dec`/`bin`/`oct`/`hex`; literals `0b1010`, `0o17`, `0hFF` | measured: with Base = Hex, `255` → `0hFF`, `10+6` → `0h10`, `0b1010` → `0hA`, `1010` → `0h3F2`, and a fraction keeps its form |
| Rounding | `floor` `ceiling` (alias `ceil`) `round` `sign` | **M**: exact input stays exact (`floor(3/2)` → `1`), approximate input keeps its dot (`floor(1.2)` → `1.`); `round(x)` rounds to the **display digits** and is always approximate (`round(2.5)` → `2.5`, `round(2)` → `2.`), while `round(x, n)` rounds to `n` decimals half away from zero (`round(2.5,0)` → `3.`) |
| Number theory | `mod` `gcd` `lcm` `factorial` `nCr` `nPr` | exact integers; `mod` is the non-negative remainder **M** (`mod(-7,3)` → `2`) |
| Aggregates | `min` `max` (variadic) | keeps the winning argument's exactness |
| Statistics | `mean` `median` `stDevSamp` (alias `stdev`) `varSamp` (alias `variance`) | sample conventions; `stDevPop`/`varPop` are the population forms and are not written yet |
| Complex | `i` `conj` `real` `imag` `angle` (alias `arg`) `abs` | exact parts (`i^2` is `-1`, `abs(3+4i)` is `5`); only where Complex Format allows it **M** |
| Lists | `dim` `sum` `product` `mean` `median` `stdev`, and `{…}` literals | elementwise `+ - * /` on equal lengths; `mean`/`median` of exact input stay exact |
| CAS signs | `∫(f, x, low, high)`, `Σ(f, k, low, high)`, `∏(f, k, low, high)`, `lim(f, x, a)`, `seq(f, k, low, high)`, `eigenvals(matrix)` typed with the device's own signs; `Σ` with four arguments is the sum sign, a bare `sum(...)` stays the list function |
| CAS entry | `simplify(...)` `expand(...)` `factor(...)` `solve(eq[, x])` `diff(expr[, x])` `integrate(expr[, x])` `approx(...)` as typed | routed to the algebra system with the argument **as written**, so `solve(x^2-4=0, x)` keeps its `=` |
| Regression | `LinReg` `QuadReg` `ExpReg` `LnReg` (alias `LogReg`) `PowerReg` | least squares on the normal equations; `LinReg` also reports `r²` |
| List operators | `SortA` (alias `sortA`) `augment` | — |
| Distributions | `normPdf` `normCdf` `invNorm` `binomPdf` `chi2Cdf` `tCdf` (alias `tcdf`) `invt` (alias `invT`) `invChi2` `poissPdf` (alias `poissonPdf`) `geomPdf` (alias `geometricPdf`) | decimals; `erf` (A&S 7.1.26, normalised so `erf(0)` is 0), regularized gamma and beta by series/continued fraction; `binomPdf` is exact in its combinatorics |
| Matrices | `[1, 2; 3, 4]` literals, `det` `transpose` `identity` `inv` `rref` | `det` is exact when every entry is exact; `inv`/`rref` eliminate over floats and say `undef` for a singular matrix |
| Units | `_m _s _kg _A _K _mol _cd _g _Hz _N _J _W _C _V _Pa _min _h _ft _in _yd _mi _lb` | seven SI dimensions plus a scale; `+`/`-` convert into the left operand's unit and refuse unlike dimensions, `*`/`/` combine dimensions |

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
| Finance | `npv` `irr` | done |
| Finance | `tvmPmt` `tvmI` `tvmPV` `tvmFV` `tvmN` | **math + measure**: signatures known — seven arguments, the last three optional, and `tvmI`/`tvmN` take `Pmt` earlier than the others — so only the PpY/CpY and cash-flow signs are left |
| Units | `convert` is the `▶` operator, not a function; constants `_c` `_g` `_h` `_G` | **measure**: the catalog shows the values (`c` = 2.99792458⁸ `_m/_s`) but the typed names are glyphs |
| Regression | `SinReg X, Y [,Iterations] [,Period]` | **math + measure**: no start values, and the device's own iteration is unverified |
| Matrices | `rowAdd` `rowSwap` (three arguments, no scalar), `mRow` `mRowAdd`, `norm(Matrix)`, `eigVc`, `SortD`, `stDevPop`, `varPop` | **math**: names and arities settled; the arithmetic is linear algebra and the statistics divisor |
| Complex | complex `exp`/`ln`, `solve` over complex roots | **math**: `Complex` holds the arithmetics; the choice of polar vs rectangular follows the `Real or Complex Format` setting |
| Operators | postfix `!` (factorial) and `T` (transpose) — the catalog lists them as operators, so `factorial(`/`transpose(` are our own names | **math**: lexer and printer work |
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
