# Catalog status — the device's own function list, diffed

`fixtures/oracle/catalog.txt` is the calculator's catalog, lifted out of the
installed software rather than read off a screen: `res/res.zip` →
`phoenix/ctlg/locales/en/strings.res`, a `u32` count and a `u32` offset followed by
length-prefixed UTF-8 strings. Every entry that looks like a signature is kept
verbatim.

That makes names and arities **measured**, not guessed — which matters, because
seven of the names in this library turned out to be spelled differently from the
device's, and one of them (`tvmPmt`) has an argument list we had described wrong.

Captured from **TI-Nspire CX CAS Student Software 5.4.0.259** (trial), English
locale. Re-capture after an OS change; the numbers below are tied to this build.

## What it documents

| Count | What |
| --- | --- |
| 465 | named entries in the catalog |
| 308 | of those carry a real `name(…)` signature |
| 157 | are menu captions or bare-list forms (`SinReg X, Y […]`, `SortA ListName1`) |
| 82 | names this library implements |
| 408 | documented names still unimplemented |

The 408 are not all P2 holes: the list includes every unit and conversion
(`_m`, `acre`, `mmHg`), the statistics-page-only helpers, the Program Editor
(`If`, `While`, `Local`), string functions, and geometry labels. `catalog.txt` is
the authority; the P2-relevant gaps are the families named below.

## Names we ship that the device does not

`action` is what happened, not a plan.

| Ours | The catalog says | Action |
| --- | --- | --- |
| `asin` `acos` `atan` | `arcsin` `arccos` `arctan` — and measured, the short forms are **not** even evaluated: the device answers `asin(1)` with `asin(1)` | removed: `arcsin`/`arccos`/`arctan` only, since the engine now matches the device |
| `ceil` | `ceiling` | alias added |
| `factorial` | `Factorial (!)` — a postfix operator, `factorial(` is not catalogued | todo: `!` in the lexer |
| `gamma` | nothing; `psi`, `polyGamma` are catalogued | kept, **A**: may be ours alone |
| `variance` | `varSamp` / `varPop` | `varSamp` alias added; `varPop` todo |
| `stdev` | `stDevSamp` / `stDevPop` | `stDevSamp` alias added; `stDevPop` todo |
| `poissonPdf` | `poissPdf` | alias added |
| `geometricPdf` | `geomPdf` | alias added |
| `invT` | `invt` | alias added |
| `tcdf` | `tCdf` | alias added |
| `sortA` | `SortA` | alias added (`SortD` is the other direction, todo) |
| `LogReg` | `LnReg`; there is no `LogReg` (`Logistic` is a different fit) | `LnReg` alias added |
| `arg` | `angle(Expr)` | alias added |
| `transpose` | the `T` superscript suffix, not a function | todo: postfix operator |
| `inv` | nothing; the menu inserts `^-1` | kept, **A** |
| `LinReg` | `LinRegMx` / `LinRegBx` / `LinRegtTest` / `Median-median` | **measure**: which shape each returns |
| `eigenvals` | `eigVl` / `eigVc` | **measure**: ours routes to Giac under `eigenvals` |

Two of these are the same defect twice: the device writes a lowercase
prefix-capitalised pair (`tvmPV`, `poissPdf`, `stDevSamp`), and we had guessed the
capitalisation. Aliases are additive — no number changes, only an extra accepted
name — so the fix cannot regress an existing fixture.

## Signatures the catalog settles

| Name | Real signature | What we had |
| --- | --- | --- |
| `tvmPmt` | `tvmPmt(N, I, PV, FV, [PpY], [CpY], [PmtAt])` | "six arguments" — it is seven, the last three optional |
| `tvmI` | `tvmI(N, PV, Pmt, FV, [PpY], [CpY], [PmtAt])` | `Pmt` sits third, not fifth |
| `tvmN` | `tvmN(I, PV, Pmt, FV, …)` | same reordering |
| `tvmPV` `tvmFV` | capitalised `PV`/`FV`, not `tvmPv`/`tvmFv` | wrong case |
| `npv` | `npv(interestRate, CF0, CFList [,CFFreq])` | `CF0` is a scalar argument, not the list's first element |
| `irr` | `irr(CF0, CFList [,CFFreq])` | same |
| `SinReg` | `SinReg X, Y [,Iterations] [,Period] [,Category, Include]` | "needs start values" — they are iterations and a period |
| `rowAdd` | `rowAdd(Matrix, rIndex1, rIndex2)` | no scalar multiplier |
| `rowSwap` | `rowSwap(Matrix, rIndex1, rIndex2)` | — |
| `norm` | `norm(Matrix)` / `norm(Vector)` | no order argument, so "default order" was a non-question |
| `lim` | `lim(Expr, Var, Value [,Direction])` | the one-sided form is a fourth argument, not a glyph |
| `seq` | `seq(Expr, Var, Low, High [,Step])` | matches |
| `det` `rref` | `det(squareMatrix [,Tol])`, `rref(Matrix [,Tol])` | ours take one argument |
| `median` `mean` | `median(List [,freqList])`, `mean(List [,freqList])` | no frequency list |
| `nthRoot` | — **not in the catalog** | ours alone: the call the glyphs `∛` `∜` `ⁿ√` parse to, because the device has glyphs and no name. Both `∛8` and `nthRoot(3, 8)` reach it, so a printed radical round-trips |

## Naming rules worth keeping

- A glyph and its ASCII spelling are **both** catalogued (`χ²Cdf` and `chi2Cdf`,
  `∏` and `product`). Aliases are the device's own habit, not a concession.
- Options are square-bracketed and trailing: `[,Tol]`, `[PpY]`. An arity is
  therefore a range, never a fixed count, wherever the catalog shows brackets.
- The list argument form dominates: most numeric names accept `(List)` and
  `(Matrix)` too (`gcd(List1, List2)`, `mod(Matrix1, Matrix2)`). Elementwise
  list/matrix support is a property of the *whole* library, not of 40 functions.
- Bare-list signatures exist when the argument is a data column (`SinReg X, Y`,
  `SortA ListName1`). Those are not typed with parentheses on the device.

## Regenerating

Extract, then diff:

```text
python - <<'EOF'
import re, struct, zipfile
p = r'C:\Program Files\TI Education\TI-Nspire CX CAS Student Software\res\res.zip'
d = zipfile.ZipFile(p).read('phoenix/ctlg/locales/en/strings.res')
i, out = 8, []
while i + 4 <= len(d):
    n = struct.unpack_from('<I', d, i)[0]
    if n > 100000 or i + 4 + n > len(d): break
    i += 4; out.append(d[i:i+n].decode('utf-8', 'replace')); i += n
# keep entries that look like a signature, thin spaces to plain
EOF
```

The diff is the set of names in `FUNCTIONS` (`study-calc-eval`) minus the first
column of `fixtures/oracle/catalog.txt`, plus the reverse.
