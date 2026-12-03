Here's the memo, written for a mathematician to decide rather than for a coder to implement.

---

# Open mathematical conventions — five decisions

**Context.** This is a calculator engine that reproduces the behaviour of the TI-Nspire CX II CAS. The reference implementation's answers are the specification: where the device has been measured, its output wins over mathematical tidiness. Five questions remain that are genuinely mathematical rather than mechanical. Each needs a ruling; the rest of the work is already scheduled.

---

## Q1. Eigen-data — **DECIDED: B (exact radicals)**

**Measured (device, `[1 2; 3 4]`):**

```
eigVl → {-0.372281, 5.37228}
eigVc → [ -0.824565  -0.415974 ]
        [  0.565767  -0.909377 ]
```

**Also measured (same device, real mode, follow-up session):**

```
eigVl([1,1;0,2]) → {1., 2.}                     ascending; integer eigenvalues still carry the dot
eigVc([1,1;0,2]) → [1. 0.707107; 0. 0.707107]   integer eigenvectors (1,0),(1,1), unit-normalised
eigVl([1,1;0,1]) → {1., 1.}                     defective: repeated root, no error
eigVc([1,1;0,1]) → [1. -1.; 0. 1.E-15]          second column = same direction + 10⁻¹⁵ of noise
eigVl([0,-1;1,0]) → "Error: Non-real result"     complex spectra are refused in real mode
approx((5+√33)/2) → 5.37228   approx((5−√33)/2) → −0.372281   the eigVl digits are these numbers
```

**Ruling: B — exact eigenvalues, unnormalised eigenvectors.**

Eigenvalues print as exact algebraic numbers; eigenvectors are not normalised.

**Output for the reference matrix**, whose characteristic polynomial is λ² − 5λ − 2, so the
spectrum is {(5 − √33)/2, (5 + √33)/2}:

```
eigVl → {(5 − √33)/2, (5 + √33)/2}
eigVc → ( 4        4      )
        ( 3−√33    3+√33  )
```

The derivation: eigenvectors satisfy y = ((λ−1)/2)·x. For λ₊ = (5+√33)/2, (λ₊−1)/2 = (3+√33)/4,
so with x = 4 we get y = 3+√33; for λ₋ = (5−√33)/2 we get y = 3−√33.

**Correction to the earlier memo.** Under B the eigenvectors are **not integers** — they are
elements of ℚ(√33), here (4, 3±√33). So B is not "tidy integer vectors"; it is surd arithmetic,
arithmetic over the quadratic extension ℚ(√m).

**Why B also settles the normalisation question.** Unit 2-norm is incompatible with exactness
here: for (4, 3+√33) the squared norm is 16 + (3+√33)² = 58 + 6√33, irrational, so a unit vector
needs the nested radical √(58+6√33). Unnormalised is the only form in which B stays clean — the
two decisions support each other rather than conflict.

**Two sub-decisions still open.**

1. **Sign.** (4, 3+√33) and (−4, −(3+√33)) are the same eigenvector. Under A the device's choice
   was arbitrary; under B a rule has to be written down. Proposal: first non-zero component positive,
   after the smallest positive rational scaling that clears denominators.
2. **Defective and complex spectra.** Both are now measured, and the measurement argues against
   fidelity: complex spectra already error (`"Error: Non-real result"`), but a defective matrix
   silently returns duplicate columns plus `1.E-15` of noise. **Proposal: make it an error**, because
   `1.E-15` is a floating-point artefact, not an answer. The error to return has to be chosen, and
   whether generalised (Jordan-chain) eigenvectors are out of scope.

**Ordering** follows the device: numerically ascending. With exact values the order is the same,
(5−√33)/2 < (5+√33)/2.

---

## Q2. Radical normal form — the rule as used (**APPROVED**)

**Status: approved in full, with the conditions written in this section** — including that like
surds are not collected (that is `simplify`'s job, not the display's) and that the sign never enters
the radical.

**Measured.** The sample variance of {1,2,3,4} is 5/3 and the device prints the sample standard
deviation as **√15/3**. Population: 5/4 and **√5/2**. So the device rationalises the denominator.

**The earlier wording was ambiguous** — it mixed two different radicands (`n` and `a/b`). Here every
symbol is defined.

**Symbols.**

| Symbol | Meaning | Constraint |
|---|---|---|
| `a` | numerator of the radicand, before rationalising | integer, `a > 0` (the sign is handled outside the radical) |
| `b` | denominator of the radicand | integer, `b > 0` |
| `a/b` | the radicand | already **in lowest terms**: gcd(a, b) = 1 |
| `m` | the **squarefree part** of the product `a·b` | integer, `m ≥ 1`, no prime divides it twice |
| `s` | the **square part** of the same product | integer, `s ≥ 1` |
| `ab = s²·m` | the factorisation defining `s` and `m` | unique for each `ab > 0` |

**The rule, in three steps.**

1. **Rationalise** — remove the denominator from under the root: √(a/b) = √(ab)/b. This step needs
   only `b > 0`, and it is why the denominator reappears outside.
2. **Split** `ab` into its square part and its squarefree part: `ab = s²·m`, so √(ab) = s·√m.
3. **Collect** — the result is **√(a/b) = (s/b)·√m**.

**Worked examples.**

| Radicand `a/b` | `a` | `b` | `ab = s²m` | `s` | `m` | Output `(s/b)·√m` |
|---|---|---|---|---|---|---|
| 5/3 | 5 | 3 | 15 = 1²·15 | 1 | 15 | √15/3 |
| 1/2 | 1 | 2 | 2 = 1²·2 | 1 | 2 | √2/2 |
| 8 (= 8/1) | 8 | 1 | 8 = 2²·2 | 2 | 2 | 2√2 |
| 2/3 | 2 | 3 | 6 = 1²·6 | 1 | 6 | √6/3 |
| 4/9 | 4 | 9 | 36 = 6²·1 | 6 | 1 | 2/3 ← `m = 1`, no radical survives |
| 33 (= 33/1) | 33 | 1 | 33 = 1²·33 | 1 | 33 | √33 (needed by Q1) |

**Two corollaries, stated so there is no ambiguity.**

1. **When the radical collapses.** If `m = 1` the answer is the rational `s/b` — no radical is
   printed. This is √(4/9) = 2/3, and it is why √16 prints as `4`.
2. **Negative radicands.** `a < 0` is not covered above: in Real format it is an error
   (`"Error: Non-real result"`, measured), and in Complex format it leaves real arithmetic entirely.
   The sign never enters the radical.

**One thing the rule deliberately does not do: collect like surds.** Under this rule `√2 + √8` is
`√2 + 2√2`, not `3√2`. Collecting is algebraic simplification and belongs to the CAS (`simplify`),
not to the display formatter. If the display must collect, that is a separate ruling and a different
piece of machinery (a surd-normalising arithmetic over ℚ(√m)).

**Note on priority.** Since Q1 = B depends on ℚ(√33)-valued output, Q2 is no longer only a
formatting question for standard deviations — it is the arithmetic foundation Q1 now rests on. The
rule chosen here has to hold for `√33` inside an eigenvector as well as for `√15/3` beside a
standard deviation.

---

## Q3. Radical notation — **DECIDED: glyph radicals, nth root (deliberate divergence from the device)**

**Measured (device, Auto mode).**

```
8^(1/3)     → 2         exact, no dot
8^(2/3)     → 4         exact
2^(1/3)     → 2^(1/3)   stays symbolic, printed as a power with a stacked fraction exponent
(-8)^(1/3)  → −2        negative base, odd denominator → the real root
(-8)^(1/2)  → "Error: Non-real result"
```

**Ruling.** The engine writes roots with a **glyph**, not as a power:

| Degree | Form | Note |
|---|---|---|
| 2 | `√x` | already there |
| 3 | `∛x` | new |
| 4 | `∜x` | new |
| n ≥ 5 | `ⁿ√x` | the degree as a small index in the radical's notch |

The reason is ergonomic, not mathematical: **the physical keypad has a root glyph button**, so users
type roots with the glyph, and the output has to read back as the same glyph. Input/output consistency
outweighs print fidelity here.

**A deliberate divergence, recorded so it is not later filed as a bug.** The device prints `2^(1/3)` —
a power with a stacked fraction — **not** `∛2`. Ours will print `∛2`. This is the only place where a
product decision overrides a measurement, and the reason is on record: the button is a glyph.

**What does not change: exactness still follows the device.** `8^(1/3)` → `2` (exact, no dot),
`8^(2/3)` → `4`, `(-8)^(1/3)` → `−2`, `(-8)^(1/2)` → non-real error. So the rule stays "exact for a
perfect q-th power"; only the notation differs.

**Defects to fix regardless of notation:**

| Expression | Device | Our engine now |
|---|---|---|
| `8^(1/3)` | `2` | `2.` ← wrong |
| `2^(1/3)` | symbolic | `1.25992104989` ← wrong, must stay symbolic (`∛2`) |

---

## Q4. Exact trigonometric values — **DECIDED: B (multiples of 15°)**

**Measured.** Radian `arcsin(1)` → π/2. Degree and gradian are unmeasured; degree `sin(30)` is 1/2 in our engine (matched to the device's table so far).

**The mathematics.** Exact values exist for angles that are multiples of 15° (from √2, √3, √6) and, separately, of 18° (from the golden ratio: sin 18° = (√5−1)/4). Our degree table currently holds the quarter-turn family only (0°, 30°, 45°, 60°, 90° and reflections), which covers sin/cos/tan of multiples of 30° and 45°.

**The question.** Which family should be exact?

| Scope | Adds | Cost |
|---|---|---|
| **A. As now** | multiples of 30° and 45° | none |
| **B. Multiples of 15°** | sin 15° = (√6−√2)/4, etc. | a 24-entry table per function, signs by quadrant |
| **C. Also multiples of 18°/36°** | sin 18° = (√5−1)/4, pentagon geometry | the golden-ratio family, 20 more entries, and the values are nested surds |

**Ruling: B — multiples of 15°.**

The reason is user-facing: **the user must get the finished answer.** Option C (18°/36°, the golden-ratio
family) produces nested surds such as √(58−18√5)/4, which no longer read as a final answer — to use one,
the user has to simplify it themselves, which is exactly the step-by-step work a calculator is supposed
to remove. Option A is too narrow: `sin(15°)` would come out decimal even though its value is exact.

**Scope:** exact sin/cos/tan for every multiple of 15° from 0° to 360°, signs by quadrant, expressed in
the radical form of Q2. Reference values: sin 15° = (√6−√2)/4, cos 15° = (√6+√2)/4, tan 15° = 2−√3,
plus the quarter-turn values already present.

**Out of scope:** multiples of 18°/36° (rejected), and exact radians for these angles (`sin(π/12)`),
since the device is unmeasured there.

---

## Q5. Rounding: is half-up correct for negatives?

**Measured.** `round(2.5, 0)` → `3.` and **`round(-2.5, 0)` → `-3.`** — both signs are measured, so the rule is no longer a guess: **half away from zero**. `floor(1.2)` → `1.`, `ceiling(-1.2)` → `-1.`, both keeping the "approximate" marker; exact inputs stay exact.

**The mathematics.** "Half away from zero" gives round(−2.5) = −3; "half to even" (banker's) gives −2; "half up" (toward +∞) also gives −2. The positive case cannot distinguish these three, so the tie-breaking rule for the whole engine is undetermined.

**Ruling: the school standard — `round(-2.5, 0)` → `-3.`**, matching the device. Our engine already
behaves that way (`round_rational`), so no work remains.

**One naming note, so it is not implemented wrongly later:** the answer `-3` is **half away from zero**.
"Round half up" literally means toward +∞, which would give `-2`. What is used here — and what matches
the device — is away from zero, and that is what the code says.

---

## Q6. Two items with no mathematical content

- **The `▶` conversion operator.** `1_m▶_ft` → 3.28084·_ft. Units are already modelled dimensionally; this is only an operator to parse. **No decision needed**; it is scheduled as ordinary work.
- **The `T` transpose suffix.** `[1,2;3,4]^T` produces "Invalid data type"; the working keystroke is unmeasured. **Needs one catalog click, not a ruling.**

---

## Summary of what is being asked

| # | Question | Blocks |
|---|---|---|
| 1 | **Decided: B** — exact, unnormalised. Remaining: the sign rule, and which error a defective matrix returns — **both pending the mathematician's answer (asked 2026-12-03)** | `eigVl`, `eigVc` |
| 2 | **Approved** — rule complete with every symbol defined, no collecting of like surds | `stDevSamp`, `stDevPop`, √ display, and Q1 |
| 3 | **Decided: glyph radicals `√ ∛ ∜ ⁿ√`** (deliberate divergence — the keypad button is a glyph). Exactness still follows the device | rational exponents, parser, printer |
| 4 | **Decided: B** — exact for every multiple of 15°, so the user gets the finished answer | degree/gradian mode |
| 5 | **Closed**: half away from zero, measured on both signs | — |
| 6 | — none — | `▶` (writable), `T` (needs measuring) |

Everything else in the library is settled and shipped: 82 functions, 234 golden fixtures, 93 tests, with names and arities taken from the device's own catalog rather than guessed.

---

## After these rulings — what is open, and in what order

Q2, Q3, Q4 and Q5 are closed; what remains is no longer a mathematical question but work — **except two
sub-items of Q1 that still need a decision**.

**The work, by dependency and cost.**

| # | Work | From | Cost |
|---|---|---|---|
| 1 | `8^(1/3)` → exact `2`, and `2^(1/3)` staying symbolic | Q3 (measured) | **done** — `power` takes a perfect q-th root exactly and keeps the rest as `Expr::nth_root`; `∛ ∜ ⁿ√` printing came along with it |
| 2 | A naming comment on `round`: half **away from zero**, not "half up" | Q5 | **done** — `round_rational` already said so; oracle rows 1–3 filled instead |
| 3 | Lexer + printer for the glyphs `∛ ∜ ⁿ√` | Q3 (ruling) | **done** — the printer and the lexer both read and write `∛ ∜ ⁿ√`, and `∛8` evaluates exactly |
| 4 | Surd arithmetic over ℚ(√m) + the radical normal form `√(a/b) = (s/b)·√m` | Q2 (approved) | **done for what was needed** — the normal form is in `radical_parts`, and `√(5/3)` prints `√15 / 3`. A general multi-term surd type was **not** built: the trigonometric values are constructed directly, and a 2×2 eigenvalue only ever needs `p + q√m` (see `eigen.rs`) |
| 5 | Exact trigonometric table for every multiple of 15°, signs by quadrant | Q4 (ruling) | **done** — 24 multiples of 15° in degrees and gradians, `sin(15)` → `(√6 - √2) / 4`, `tan(15)` → `2 - √3` |
| 6 | `eigVl` / `eigVc` exact, unnormalised vectors | Q1 = B | **done for 2×2 with whole-number entries** — larger matrices and non-integer entries still go to the algebra system. The two pending sub-decisions are implemented as recorded, each marked `pending:` in the code |

**Recommended order: 1 → 2 → 3 → 4 → 5 → 6 — all six are now in.** Items 4, 5 and 6 landed
as one pass: the radical normal form underneath, the fifteen-degree table on top of it, and the 2×2
eigen-data last. What is *not* built, and why, is recorded per row above.

**Two sub-items of Q1 still needing a mathematical decision — PENDING, asked 2026-12-03, answer
expected tomorrow.**

Neither one blocks items 3–5; both block only item 6 (`eigVl`/`eigVc`), which item 4 blocks anyway.

1. **Sign rule for eigenvectors.** (4, 3+√33) and (−4, −(3+√33)) are equally valid. The proposal in Q1:
   first non-zero component positive, after the smallest positive rational scaling that clears
   denominators.
2. **Which error a defective matrix returns.** The device silently returns duplicate columns plus
   `1.E-15` of noise, which is a floating-point artefact rather than an answer. The error has to be
   chosen, and generalised (Jordan-chain) eigenvectors declared in or out of scope. The proposal:
   `"Error: Matrix is not diagonalisable"` from `eigVc`, while `eigVl` still answers the repeated list.

**Still unmeasured (not a decision):** the real `T` (transpose) keystroke, and `convert()` in function
form — both wait on one catalog session.