# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)) and Q16
([0002](decisions/0002-logical-functions.md)).

---

## Q17. How numbers are represented: binary64, or exact?

### 17.1 The question

The spec says every value is an IEEE 754 binary64 number (`f64`) (§3.1). `f32` is not used
anywhere. Binary64 cannot represent most decimal fractions exactly: `0.1` is stored as
0.1000000000000000055511151231257827…. It also has only about 15–17 significant digits. Should
rustcalc3 instead keep numbers exact where possible, and if so, how?

This question is about the representation behind every value. It affects §3.1 (numbers), §3.2
(formatting), §4 (every builtin), §6 (error kinds) and the core API (`f64` becomes a `Number`
type). No code exists yet, so changing it now costs only spec edits.

### 17.2 Background: what "exact" can and cannot mean

**Rationals are the exact representation.** A rational number *p*/*q*, with *p* and *q* integers of
any size, represents every terminating decimal (`0.1` = 1/10), every fraction (`1/3`) and every
integer (`171!`) exactly. Arbitrary-precision *decimal* numbers are not a separate kind of exact
representation. They are exact for `+`, `-` and `×` of decimals, but `1 ÷ 3` must still be cut off
at some number of digits. Every exact scheme for a calculator either is rational arithmetic or
contains it.

**Rationals are closed under some operations and not others.**

| Operation | Result of exact inputs |
|---|---|
| `+ - × ÷`, `%`, `^` with an integer exponent, `!` | always rational: exact |
| comparisons, `abs floor ceil trunc round sign max min`, `and or not if`, `randi` | always rational: exact |
| `sqrt`, `cbrt`, `^` with a fractional exponent | rational only for perfect powers (`sqrt 4` = 2, `8^(1/3)` = 2); otherwise irrational |
| `sin cos tan asin … exp ln log log2 hypot atan2` | irrational, except at a few special points (`sin 0`, `ln 1`, …) |
| constants `π τ e φ` | irrational |
| `randf` | an arbitrary real: approximate by nature |

An irrational number has no finite representation as digits or as a fraction. For those results
there are only three possibilities:

1. **Approximate them.** Store a rounded value: an `f64`, or a float with more digits.
2. **Compute them lazily to any precision.** A "constructive" or "recursive" real is a program that
   can produce *n* correct digits for any *n* that is asked for.
3. **Keep them symbolic.** Store `√2` as `√2`. This is computer algebra, which §1.3 lists as a
   non-goal.

**Equality of irrationals cannot be decided.** With representation 2, `sqrt(2)^2 == 2` cannot be
proved true in general: the digits can be compared only to a finite depth. Every lazy-real
system needs a policy here, for example "equal to *N* digits counts as equal" or "comparison gives
an error". This matters because `if` and the comparisons (§4.1) now exist.

### 17.3 Options

**A. Binary64 only** *(the current spec)*.
Every value is an `f64`. Simple, fast and well understood. `inf` and `NaN` exist.

**B. Arbitrary-precision decimal or binary floats.**
Every value is a big float with a fixed working precision, for example 50 significant digits.
Decimal inputs become exact for `+ - ×`, and errors become much smaller but do not go away
(`1/3 × 3` can come out as 0.99999…). Transcendental functions need an implementation at that
precision (MPFR or a pure-Rust library).

**C. Exact rationals, with approximate fallback** *(recommended)*.
Each value is either **exact** (a big rational) or **approximate** (a float). Literals are exact.
Operations that stay rational keep exactness, and any irrational result or approximate input
makes the result approximate. Scheme and Racket call this the *exactness* of a number. There
are two variants for the fallback:
- **C1:** `f64` fallback. Simplest. Approximate values have binary64 range and precision.
- **C2:** big-float fallback, for example 40–50 digits, with an exponent range far beyond
  binary64. More accurate transcendentals, and huge values like `10000!` do not become `inf`.

**D. Constructive reals (with a rational fast path).**
Each value is exact where it is rational, and otherwise a lazy real that can produce any number of
correct digits. This is how the Android calculator works (Boehm, CACM 2017). The display is
always correct to the last digit shown. Equality needs the policy described in §17.2.

**E. Symbolic.** Exact irrational values are kept as formulas (`√2`, `π/4`) and simplified.
There are two levels, explained in §17.10:
- **E1 — exact constants, without symbolic variables.** Every expression still has a concrete
  value, but recognised irrational forms stay exact. A possible later step on top of C.
- **E2 — a full computer algebra system.** Undefined variables stay as symbols. A non-goal
  (§1.3).

### 17.4 Practical effects

The *P* = 10 display of §3.2.1 is used where the display matters. The `≈` marker for approximate
values is sub-decision S4 (§17.7).

| Input | A: f64 | B: 50-digit float | C1: rational + f64 | C2: rational + big float | D: constructive |
|---|---|---|---|---|---|
| `0.1 + 0.2 == 0.3` | **0** | 1 | 1 | 1 | 1 |
| `0.1 × 3 == 0.3` | **0** | 1 | 1 | 1 | 1 |
| `floor(4.35 × 100)` (cents) | **434** (4.35×100 = 434.99999999999994) | 435 | 435 | 435 | 435 |
| `1.1 × 1.1 == 1.21` | **0** | 1 | 1 | 1 | 1 |
| `10^20 + 1 - 10^20` | **0** | 1 | 1 | 1 | 1 |
| `2^100` | 1.267650600e30 (approximate) | 1.267650600e30 | exact | exact | exact |
| `171!` | **inf** | 1.241018070e309 | exact (310 digits) | exact | exact |
| `10000!` (118,459 bits) | inf | ≈ 2.846e35659 | exact, or the size limit (S2) | exact, or the size limit (S2) | exact, or the size limit |
| `1/3` | 0.3333333333 | 0.3333333333 | exact 1/3 | exact 1/3 | exact 1/3 |
| `sqrt(2)^2 == 2` | **0** (2.0000000000000004) | 0 (depends on the last digit) | 0 (approximate) | 0 (approximate) | needs the equality policy (§17.2) |
| `sin(pi)` | 1.224646799e-16 | ≈ 1e-50 | 1.224646799e-16 | ≈ 1e-50 | 0.000000000 (correct digits; zero cannot be proved) |
| `sqrt 4` | 2 | 2 | exact 2 if S5, otherwise approximate 2 | same as C1 | exact 2 |
| `1/0` | inf | inf, or error | see S1 | see S1 | error |
| `1e400` | *number out of range* | fits | exact | exact | exact |
| speed of `$x^2 + 1` | ns | µs | µs (small rationals) | µs | µs to ms |

Values in **bold** are results people often report as calculator "bugs".

### 17.5 Applicability by use case

| Use case | What it needs | A | B | C | D |
|---|---|---|---|---|---|
| Everyday arithmetic, percentages | decimal inputs to behave like decimals | weak: display hides errors, `floor` and `==` expose them | good | **good** | good |
| Money, invoices, tax | exact decimals, exact rounding (`round`, `floor`) | **unsafe** (`floor(4.35×100)` = 434) | good | **exact** | exact |
| Integers, combinatorics, number theory (`n!`, `2^200`, `%`) | big exact integers | poor: exact only to 2⁵³, overflows at 171! | approximate past 50 digits | **exact** | exact |
| Fractions, teaching | exact fractions, optional fraction display | no | no | **yes** | yes |
| Science and engineering (trig, logs, exponentials) | about 10 good digits, speed | **good** | good | good (approximate path) | best accuracy |
| `if` with `==` / `≤` in recursive functions | comparisons that mean what they say | unreliable with fractional steps | mostly reliable | **reliable for exact values** | reliable for rationals, needs the equality policy for irrationals |
| Scripting and pipelines | predictable, fast | good | good | good, with size limits | slower; worst cases unpredictable |

### 17.6 Effort and risk

These are relative estimates for the core only. The CLI is almost unaffected.

| Option | Effort | Main work | Main risks |
|---|---|---|---|
| A | none | — | the user-visible float defects in §17.4 |
| B | medium | `Number` = big float; transcendentals at precision; formatting; a precision setting | still inexact; transcendentals are hard to get right without MPFR |
| C1 | **medium** | `Number` enum (exact/approximate) with exactness rules; rational formatting to *P* digits; exact `floor/round/%/!/^`; size limits; perfect-power detection (S5); spec §3.1, §3.2, §4, §6 | size blow-ups (S2) — `2^(10^9)` must be refused *before* computing; recursive functions whose denominators keep growing |
| C2 | medium–large | C1 plus a big-float backend and its transcendentals | as C1, plus correctness of the big-float functions |
| D | **large** | lazy-real engine (or a young crate), precision-driven evaluation, an equality policy, cancellation and time limits | evaluation that never ends (`sin(π) == 0`); hard to make predictable; little prior Rust work |
| E | very large | a computer algebra system | out of scope |

Rough size for C1: the number type, its rules and formatting come to about 1–2k lines including
tests. The builtins change from `fn(f64) -> f64` to functions that take `Number` and handle the
exact case where one exists, and otherwise fall back to `f64`.

**Size limits are required for any exact option.** Python limits integer-to-string conversion to
4300 digits by default, for this reason. Without a limit, one line (`2^2^30`, `100000!`, a
recursive function that adds fractions) can use gigabytes of memory or run for minutes. The limit
must be checked *before* an operation, from the operand sizes. Checking the result afterwards is
too late.

### 17.7 Sub-decisions (only if C or D is chosen)

- **S1 — division by zero.** Rationals have no `inf` or `NaN`.
  - **(a) `÷ 0` and `% 0` are *domain* errors whatever the exactness. Other approximate results
    keep IEEE behaviour (`exp 1000` = `inf`, `sqrt -1` = `NaN`)** *(recommended)*.
  - (b) exact `1/0` falls back to approximate `inf` (stays closest to decision Q5).
  - (c) every non-finite result is an error (reverses Q5).
- **S2 — size limit.** Recommended: exact numerators and denominators are limited to 2¹⁶ bits
  (about 19,700 digits). An operation whose result could go past that becomes **approximate**
  instead (C1: `f64`, which is often `inf`; C2: a big float). A *domain* error is the alternative.
  The limit is a setting: `:set exact_bits N`.
- **S3 — display of exact values.**
  - **Default: the result format of §3.2.1** (*P* digits), so most output does not change.
    `:set display fraction` shows exact non-integers as `p/q` and exact integers in full.
    `:set display decimal` returns to the default *(recommended)*.
  - Option: show exact integers in full up to 40 digits even in decimal mode.
- **S4 — marking approximations.** Recommended: put `≈` before any displayed value that is not
  exactly the stored value. That covers an approximate value, and an exact value cut to *P*
  digits (`1/3` → `≈ 0.3333333333`). A value with no `≈` is exact as shown.
  `[ 1 ÷ 4 ] => 0.25`, `[ √(2) ] => ≈ 1.414213562`.
- **S5 — exact roots.** Recommended: `sqrt`, `cbrt` and `^` with a rational exponent return an
  exact result when the exact answer is rational (`sqrt(9/4)` = 3/2, `8^(2/3)` = 4). This needs
  an integer *n*th-root check, which every big-integer crate below provides.
- **S6 — literals.** Recommended: a decimal literal is exact (`0.1` = 1/10). An explicit way to ask
  for approximate input is not needed; `randf` and the irrational functions produce approximate
  values.

### 17.8 Technology and crates

| Crate | Provides | License | Notes |
|---|---|---|---|
| `num-bigint` + `num-rational` | big integers, `BigRational` | MIT / Apache-2.0 | Mature, pure Rust, widely used. Slower than the others, which does not matter at calculator scale. Includes `nth_root`. |
| `dashu` (`dashu-int`, `dashu-ratio`, `dashu-float`) | big integers, rationals, big floats (binary or decimal base) | MIT / Apache-2.0 | Pure Rust and faster than `num`. One family covers C1 and C2. Still 0.x. **Recommended for C.** |
| `malachite` | very fast integers and rationals | LGPL-3.0 (verified for `malachite-base`; check the other crates) | Pure Rust. LGPL brings obligations for a statically linked binary. |
| `rug` | GMP / MPFR / MPC bindings: integers, rationals, correctly rounded big floats | LGPL-3.0 | The best numerics (MPFR rounds transcendentals correctly). Needs a C toolchain to build, cross-compiling is harder, and LGPL applies. |
| `bigdecimal` | arbitrary-precision decimal | MIT / Apache-2.0 | For option B. No transcendentals. |
| `rust_decimal` | 96-bit decimal, 28 digits | MIT | For money. Fixed size, so not exact for big values. |
| `astro-float` | pure-Rust arbitrary-precision binary floats with transcendentals | check before use | A candidate fallback for C2. |
| `realistic` | Boehm's "Towards an API for the Real Numbers" in Rust (rational + computable reals) | check before use | For option D. 0.x. Its own docs warn that some computable reals evaluate forever and provide an abort method. |
| `computable-real` | Boehm-style computable reals, based on the Android CR.java code | check before use | For option D. 0.x. |

The project has no license yet. If it might be distributed under a permissive license, avoid the
LGPL crates (`rug`, `malachite`): a statically linked Rust binary would have to meet LGPL
relinking terms.

### 17.9 How other projects handle it

| Project | Approach | Notes |
|---|---|---|
| Windows Calculator | rationals ("RatPack") for `+ - × ÷` and integer powers; about 32-digit extended precision for everything else | Close to option C. Known side effect: `sqrt(4) - 2` is not exactly 0, because roots are not exact. That is the case S5 avoids. |
| Android Calculator (since 6.0) | constructive reals, Boehm, *Small-data computing: correct calculator arithmetic*, CACM 60(8), 2017 | Option D. The display is always correct; it scrolls to more digits on request. |
| fend (Rust CLI calculator) | arbitrary-precision rationals; marks irrational results as approximate | Option C in Rust. Shows that this works in a REPL. |
| Scheme / Racket | numeric tower with *exact* and *inexact* numbers; exactness spreads through operations | The model for C's exactness rules. |
| Python | `float` by default; `fractions.Fraction` and `decimal.Decimal` must be chosen explicitly; integers are unbounded, with a 4300-digit string-conversion limit | Shows the need for size limits (S2). |
| GNU `bc` | arbitrary-precision decimal with a user-set `scale` (digits after the point) | Option B. `1/3` with `scale=0` is 0: a classic surprise. |
| Most shells, `awk`, typical CLI calculators | `f64` | Option A. |

### 17.10 Option E in detail

With option E, values are expression trees in a standard simplified form. An irrational result
stays exact as a formula, and a numeric approximation is computed only for display:

```
> sqrt 8
[ √(8) ] => 2√2 ≈ 2.828427125
> sin(pi/6)
[ sin(π ÷ 6) ] => 1/2
> sqrt(2)^2 == 2
[ √(2)^2 == 2 ] => 1
> pi/4 + pi/4
[ π ÷ 4 + π ÷ 4 ] => π/2 ≈ 1.570796327
```

**E1 — exact constants, without symbolic variables.** Every expression still evaluates to a
concrete number. Rationals are exact (as in C). A fixed set of irrational forms is also kept
exactly:
- square roots and other roots (`√n`);
- rational multiples of π;
- `eⁿ` and `ln n`;
- known exact trig values, such as `sin(π/6)` = 1/2 and `cos(π)` = −1.

A result outside these forms falls back to an approximation, as in C. The Android calculator
does something similar: Boehm's real-number API tags each value with what kind of real it is
(rational, a multiple of π, a square root, …), so values can be compared exactly as often as
possible.

**E2 — a full computer algebra system.** Variables can stay symbolic: `$x + $x` gives `2·$x` even
when `$x` is not defined. Expand, factor, solve and derivatives follow. This is the territory of
Mathematica, Maxima, SymPy and Qalculate.

| Area | E1 | E2 |
|---|---|---|
| **Meaning of expressions** | unchanged: every expression has a numeric value | changed: an undefined `$x` becomes a symbol, so *unknown variable* mostly disappears (§3.3, §6) |
| **`==`, `<` and `if`** | exact for the recognised forms; otherwise digits are compared, as in C | no general solution. Deciding whether an expression with `sin`, `exp`, `abs` and π equals zero is provably undecidable (Richardson's theorem). `if` on a symbolic condition must refuse or stay unevaluated |
| **Output** | a new display style (`2√2`, `π/2`) plus a decimal approximation, with a setting to choose | needs a rule for which form to show. "Simplest" is not well defined: `(x+1)^2` or `x^2+2x+1`? |
| **Echo and tests** | small change | results depend on the simplifier's standard form, so every simplifier change rewrites the transcripts |
| **Performance and limits** | as C, plus a few simplification rules | expressions can grow enormously and simplification can be very slow; strict size and time limits are needed |
| **Spec** | one extra chapter of rules | most chapters rewritten; the non-goal in §1.3 goes away |
| **Effort** | medium–large, on top of C | very large. SymPy and Maxima took decades of work by many contributors |
| **Units, bases, `where`** | fit (`2√2 m`) | units and bases on symbols raise new questions throughout |
| **Technology** | no suitable crate. Written by hand, with Boehm's paper and Android's open-source implementation as guides | the serious Rust option is Symbolica. Its licence is restrictive: free for hobbyists and students only, paid for commercial use, and forks may need permission. Calling SymPy would require Python, so the binary would no longer be standalone |

**Assessment.** E2 turns a calculator into a CAS. Most of the settled spec (error model, echo,
comparisons, `if`) would be redone, and the effort is beyond everything else combined: rule it
out. E1 adds exactly what C cannot do (`sin(pi)` = 0, `sqrt(2)^2 == 2`, `2√2` display). Because
`Number` is opaque in the core API, moving from C to E1 later changes results, not the language.
**E1 is a reasonable future step after C, not a first step.**

### 17.11 C2 versus D

Both keep rational results exact. They differ in what they do with irrational results:

- **C2:** an irrational result becomes a float with a fixed working precision, for example about
  60 digits. Every value is a finished number.
- **D:** an irrational result becomes a constructive real, a small program that can produce *n*
  correct digits for any *n*. Digits are computed only when they are displayed or compared.

With a 10-digit display, 60 working digits are already enough for nearly every input. **The two
give the same answers on ordinary input.** They differ in severe cancellation, in equality tests,
and in cost.

**Where the results differ:**

| Input | C2 (≈ 60-digit float) | D (constructive) |
|---|---|---|
| `sin 1`, `ln 2 + 3`, `9.81 × sqrt 2` | correct to 10 digits | correct to 10 digits |
| `(1e80 + sqrt 2) - 1e80` | **0**: √2 is lost when added to 10⁸⁰ at 60 digits | 1.414213562 |
| `exp(1e-70) - 1` | **0**: `exp` rounds to exactly 1 | 1e-70 |
| `:set precision 80`, then `pi` | digits 61–80 are **wrong**, unless the working precision follows the display precision | all 80 digits correct |
| `sin(pi)` | ≈ 1e-60 (tiny, but not zero) | shows `0.000000000`, but cannot prove it is zero |
| `sin(pi) == 0`, `sqrt(2)^2 == 2` | **0**: the sides differ in the last digits | **cannot be decided**: digits are compared forever unless a cutoff stops it |
| `1 / sin(pi)`, `tan(pi/2)` | about ±10⁶⁰, silently | does not finish without a cutoff; then an error ("cannot prove that the divisor is not zero") |

D shows only correct digits, but some questions it cannot answer at all. C2 always answers, but
can be wrong after severe cancellation. D's undecidable equality affects the comparisons and `if`
directly: a recursive function with a base case `if($x == 0, …)` can run until the cutoff. The
Android calculator reduces this by recognising exact forms (a step toward E1).

**Practical differences:**

| Area | C2 | D |
|---|---|---|
| Speed | predictable: each operation costs about the same at fixed precision | variable: displaying a result can re-evaluate the whole expression at rising precision |
| Memory | a variable holds one number | a variable holds a chain of pending calculations. Running `$x = $x + sqrt 2` 10,000 times builds a chain 10,000 steps deep, which must be evaluated without overflowing the stack |
| Limits | the size limit only (S2) | the size limit, plus a precision cutoff for comparisons and for `÷` and `%`. The cutoff must be measured in digits, not time, to keep results deterministic (G7) |
| Settings | separate working and display precision. Stored values keep the precision they were computed with | display precision only. Extra digits are computed on demand |
| Error model | unchanged | a new outcome for `==`, `<`, `if`, `÷` and `%`: *cannot decide (precision limit reached)* |
| Spec impact | moderate: §3.1, §3.2, §4 | larger: comparisons and `if` get a third outcome besides true and false |
| Testing | ordinary transcripts | also tests for the cutoff behaviour |
| Units, bases, `where` | no issues | no issues, but deep pending chains through variables and `where` bindings |

**Effort and technology:**

| | C2 | D |
|---|---|---|
| Effort | C1 plus a big-float backend: about 1.3–1.5 × C1 | about 2–3 × C1. Most of the extra work is on-demand evaluation, cutoff rules, deep chains and recognising exact forms |
| Libraries | `astro-float` (pure Rust, MIT according to lib.rs, has `sin cos tan exp`; check `ln` and the other functions). `rug`/MPFR rounds every function correctly, but is LGPL and needs a C toolchain (including `m4`) to build. `dashu-float` has no confirmed trig functions (a wrapper crate, `oxinum-float`, adds them) | `realistic` or `computable-real` (both 0.x), or a port of Android's CR / UnifiedReal Java code (check its licence) |

**Assessment.** For this calculator, **C2 is preferred over D.**
- D's benefits: every digit shown is correct, and the display precision can be raised without
  limit. These matter mainly for extreme cancellation and very high precision.
- D's costs: undecidable equality that clashes with `if`, unpredictable speed, deep chains, a new
  kind of error, two to three times the effort, and young crates.
- Moving from C1 to C2 only swaps the fallback library; the language does not change. Moving to D
  later is possible, but it *is* a language change, because comparisons gain the "cannot decide"
  outcome.

### 17.12 Four-way comparison: C2, D, E1, D + E1

E1 is not an alternative to C2 or D. It is a **layer in front of** one of them:

- C2 and D decide what happens to an irrational result that has no exact form: round it to a
  fixed-precision float (C2), or keep a program that produces any number of correct digits (D).
- E1 adds **recognised exact forms** before that fallback: a rational times a known constant
  (`√n`, `π`, `eʳ`, `ln r`), plus a table of exact trig values. Only results outside these forms
  reach the fallback.

So the real choices are **C2**, **D**, **C2 + E1** and **D + E1**. D + E1 is the model of the
Android calculator, described in Boehm's *Towards an API for the Real Numbers*. In the tables
below, "E1" means E1 on a C2 fallback.

**Where the results differ:**

| Input | C2 | D | E1 (on C2) | D + E1 |
|---|---|---|---|---|
| `sin 1`, `ln 2 + 3`, `9.81 × sqrt 2` | correct to 10 digits | same | same | same |
| `sqrt 8` | ≈ 2.828427125 | ≈ 2.828427125 | **`2√2`** ≈ 2.828427125 | **`2√2`** ≈ 2.828427125 |
| `sin(pi)` | ≈ 1e-60 | `0.000000000`, not provably zero | **exactly 0** | **exactly 0** |
| `sin(pi) == 0`, `sqrt(2)^2 == 2` | **0**, wrong | cannot decide; needs a cutoff | **1**, exact | **1**, exact |
| `exp(ln 2) == 2` | likely **0**, wrong | cannot decide | **1**, exact | **1**, exact |
| `pi == 355/113` | 0 | 0 (the digits differ early) | 0, exact | 0, exact |
| `1/sin(pi)`, `tan(pi/2)` | about ±10⁶⁰, silently | does not finish; error at the cutoff | **clear error: division by exactly 0** | **clear error: division by exactly 0** |
| `:set precision 80`, then `pi` | digits 61–80 wrong | all correct | all correct | all correct |
| `(1e80 + sqrt 2) - 1e80` | **0**, wrong | 1.414213562 | **0**, wrong (a mixed sum is not a recognised form) | **1.414213562** |
| `exp(1e-70) - 1` | **0**, wrong | 1e-70 | **0**, wrong | **1e-70** |
| `sin(pi/7)` | ≈ correct | correct | ≈ correct (no exact form, so it falls back) | correct |
| `sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)` (true) | probably 0 | cannot decide | probably 0 | **cannot decide**: a sum of roots is not a recognised form |
| `sin(pi/7)^2 + cos(pi/7)^2 == 1` (true) | 0 or 1, by luck | cannot decide | 0 or 1, by luck | **cannot decide**: E1 does not know the identity |

D + E1 is right in every row except the last two. In those it says it cannot decide; it never
gives a wrong answer.

**Properties:**

| | C2 | D | E1 (on C2) | D + E1 |
|---|---|---|---|---|
| Accuracy guarantee | about 60 correct digits, unless cancellation removes them | every digit shown is correct | exact for recognised forms; otherwise as C2 | exact for recognised forms; otherwise **every digit shown is correct** |
| Equality and `if` | always answers; can be wrong near equality | can be undecidable; needs a third outcome | exact for recognised forms; otherwise as C2. No new outcome | exact for recognised forms; otherwise can be undecidable. **The third outcome is still needed, but rarely reached** |
| Display | decimals | decimals, any number of digits | exact form plus decimals | exact form plus decimals with any number of digits |
| Speed | predictable | varies | predictable | fast for recognised forms; varies for the rest |
| Memory | one number per variable | chains of pending calculations through variables | one number or one form per variable | one form per variable, or a chain for values with no form |
| New error kinds | none | *cannot decide (precision limit)* | none; division by exactly 0 becomes clearer | *cannot decide* (rare); division by exactly 0 becomes clearer |
| Spec impact | moderate | larger: comparisons and `if` get a third outcome | moderate: C2's changes plus the rules for exact forms | **largest**: D's third outcome plus E1's rules for forms and display |
| Effort (C1 = 1×) | 1.3–1.5× | 2–3× | 2–2.5× | **3–4×** |
| Libraries | `astro-float` (MIT) or `rug` (LGPL, needs a C toolchain) | `realistic`, `computable-real` (young), or a port of Android's code | none; written by hand | **`realistic`** (implements Boehm's API, which is this combination; 0.x, and can abort evaluations that run forever), or a port of Android's CR / UnifiedReal Java code, the reference implementation |
| Predictable for users | yes | less so: some comparisons hit the cutoff | yes, but which results are exact must be learned | mostly: recognised forms behave exactly; unusual identities can still hit the cutoff |

**Summary:**

- **C2** is the cheapest improvement. The digits are better, but exact comparisons still fail
  for irrational values.
- **D** gives the strongest guarantee on digits, but makes equality (and so `if`) sometimes
  undecidable. It costs a lot, and its weakness affects the language.
- **E1 (on C2)** gives the most visible gain per unit of effort. The mistakes people notice
  (`sin(pi) ≠ 0`, `sqrt(2)^2 ≠ 2`, `tan(pi/2)` giving a huge number) disappear, results can show
  as `2√2`, and the language does not change. It does not help cancellation inside sums.
- **D + E1** is the most correct choice: exact where possible, every digit shown correct, and
  "cannot decide" instead of a wrong answer. It also has the most effort and the largest spec
  impact, and its speed is less predictable. It is a stronger case than plain D, because E1 makes
  the "cannot decide" outcome rare, and a Rust crate (`realistic`) is designed for this exact
  combination, though it is young.

The only practical difference between C2 + E1 and D + E1 is the cancellation cases
(`(1e80 + sqrt 2) - 1e80`, `exp(1e-70) - 1`). How much those matter decides between them.

### 17.13 Recommendation

**C1 now, designed so it can grow into C2:** exact rationals with an `f64` fallback, using
`dashu`, with S1 (a), S2 (2¹⁶ bits, fall back to approximate), S3 (decimal by default,
`:set display fraction`), S4 (`≈` marker), S5 (exact roots) and S6 (exact literals).

Reasons:

- It fixes every **bold** case in §17.4. Those are the failures people actually notice, and the
  ones that make `floor`, `round`, `%` and the new comparisons unreliable.
- Science and engineering use gets the same answers as today, because the approximate path is
  binary64.
- Integers and fractions become first-class: exact big factorials and fraction display.
- The effort is medium and the behaviour is predictable. Constructive reals (D) give better
  irrationals, but at a large cost and with an undecidable `==` that clashes with `if`.
- `Number` is an opaque type in the core API. Changing the fallback to big floats (C2), or
  adding recognised exact forms (E1), changes results but not the language. Moving to
  constructive reals (D) would be a language change (§17.11).

**Upgrade path:** C1 → C2 (more accurate irrationals) → E1 (exact `√`, π multiples and known
trig values). Each step is optional and can be decided later. If correctness matters more than
effort, the alternative goal is D + E1 (§17.12), probably starting from `realistic`. That is a
language change, because comparisons and `if` get the "cannot decide" outcome.

### 17.14 Spec changes if C is chosen

- §3.1: rewrite. The exact/approximate model, the exactness rules for each operation group, size
  limits.
- §3.2: rational formatting to *P* digits (correct rounding of *p*/*q*); the `≈` rule; fraction
  display mode.
- §2.2.2: remove *number out of range*; literals are exact.
- §4: each builtin states its exact behaviour. `fact` returns exact big integers (no `inf` for
  *n* > 170) up to the size limit. `÷` and `%` raise a domain error for zero.
- §3.9: the settings `display` and `exact_bits`.
- §6.1: *size limit* (if S2 chooses the error variant); division by zero under `domain`.
- Examples: about 10 transcripts change (`0.1 + 0.2 == 0.3` → 1, `171!`, `1/0`, `≈` markers).
- design/architecture.md: `Number` replaces `f64` in `Outcome` and the builtins table; add the
  `dashu` dependency.

---

## Q18. Physical units

### 18.1 The question

Should values carry physical units, so that `5 km/h × 3 h` gives `15 km`, and `60 mph to km/h`
converts? And if so, what model, which units, and what syntax?

Today every value is a plain number (§3.1). Units would change how values are represented and
displayed, and would add new error kinds and a large builtin table. They also touch Q3
(juxtaposition), Q8 (angles), Q15 (case of builtin names) and Q17 (exactness).

### 18.2 Background

A unit system has five parts:

1. **Dimensions.** A dimension is a vector of integer powers over base dimensions. SI has seven:
   length, mass, time, electric current, temperature, amount of substance, luminous intensity.
   Speed is length¹·time⁻¹. A quantity with all powers zero is **dimensionless**.
2. **Units.** A unit is a dimension plus a **scale factor** to the base unit: `km` is
   length¹ × 1000, `h` is time¹ × 3600, and `N` is mass¹·length¹·time⁻² × 1. Many factors are
   **exact by definition** (1 in = 0.0254 m, 1 lb = 0.45359237 kg, 1 mi = 1609.344 m).
3. **Arithmetic rules.** `×` and `÷` add or subtract dimension powers. `+`, `-`, comparisons,
   `max` and `min` need equal dimensions. `^` needs a dimensionless exponent. `sqrt` halves the
   powers, so they must be even. `sin`, `ln`, `exp` and similar functions need dimensionless
   input.
4. **Conversion and display.** Values with the same dimension can be converted. Something has to
   decide which unit a result is *shown* in.
5. **Special cases.**
   - **Temperatures in °C and °F** have an offset, not only a factor (0 °C = 273.15 K). Adding or
     multiplying them is ambiguous: is it a temperature, or a temperature difference?
   - **Angles.** In SI the radian is dimensionless (= 1), so `deg` is just the factor π/180.
   - **Logarithmic units** (dB) and **currencies** (rates change daily) do not fit the model.

### 18.3 Options

**A. No units** *(the current spec)*. A calculator for plain numbers. Unit conversion is done by
hand or with user functions (`#mi2km $x = $x × 1.609344`).

**B. Units as values** *(recommended)*.
Unit names become a fourth kind of builtin word, next to operators, functions and constants
(§2.2.4). Each unit evaluates to a quantity of 1 of that unit. **The existing grammar then
handles all of the notation:**

| Input | Parses as (existing rules) |
|---|---|
| `5 km` | `5 × km` (juxtaposition, §2.4.1) |
| `5 km/h` | `(5 × km) ÷ h` (same level, left to right, Q3) |
| `9.81 m/s^2` | `(9.81 × m) ÷ (s^2)` (`^` binds tighter) |
| `3 N/m × 0.5 m` | `((3 × N) ÷ m) × (0.5 × m)` |
| `sin(30 deg)` | `sin(30 × deg)`, where `deg` = π/180 |
| `$d / 2 h` | `($d ÷ 2) × h` ⚠ — must be written `$d / (2 h)` |

The only new syntax is a conversion operator, `expr to unit_expr`, at a new loosest level.
A variable can hold `5 km`, and user functions work on quantities without any change.

**C. Units as literal suffixes.**
Units can only follow a number literal (`5km`, `3 N*m^-1`). The unit list after a number is
parsed by its own small grammar. That keeps units out of the general word namespace. But
`$d / h` cannot be written (it has to be `$d / 1h`), the unit grammar copies part of the
expression grammar, and the case and namespace questions come back for the suffix grammar
anyway.

**D. Conversion functions only.**
No dimension tracking: just `km2mi(x)`-style builtins, or user functions in the RC file. Cheap,
but there is no checking (`1 m + 1 s` is silently 2), and a function is needed for each pair of
units.

### 18.4 Practical effects (option B)

```
> 5 km/h × 3 h
[ 5 km/h × 3 h ] => 15 km
> 60 mph to km/h
[ 60 mph to km/h ] => 96.56064 km/h
> 1 mi to ft
[ 1 mi to ft ] => 5280 ft                 (exact with Q17 C)
> 2 h + 30 min
[ 2 h + 30 min ] => 2.5 h
> 1 m + 1 s
error: cannot add length and time
  1 m + 1 s
  ^^^^^^^^^
> sin(30 deg)
[ sin(30 deg) ] => 0.5
> sin(10 m)
error: sin needs a dimensionless argument, got length
> #ke $m $v = $m $v^2 / 2
[ #ke($m, $v) = $m × $v^2 ÷ 2 ]
> #ke(1200 kg, 100 km/h) to kJ
[ #ke(1200 kg, 100 km/h) to kJ ] => 462.962963 kJ
```

(The echo here uses the unit rendering of sub-decision U10.)

### 18.5 Sub-decisions (only if B or C is chosen)

- **U1 — which units.** Recommended for v1:
  - SI base units (`m g s A K mol cd`; `kg` is the mass base);
  - the SI named derived units: `rad sr Hz N Pa J W C V F Ω S Wb T H lm lx Bq Gy Sv kat`
    (°C is covered by U5);
  - SI prefixes from quecto to quetta, allowed only on units marked as prefixable;
  - common non-SI units: `min h d wk yr`, `L`, `t`, `deg`/`°`, `ha`, `bar`, `eV`, `Wh`;
  - US/imperial: `in ft yd mi`, `oz lb`, `gal qt pt floz`, `mph`, `psi`;
  - information: `bit B`, with SI and binary (`Ki Mi Gi`) prefixes. This needs an
    "information" base dimension.

  Not included: currencies, dB and other logarithmic units, user-defined units (U8).
- **U2 — names, case and clashes.** Unit symbols MUST be case-sensitive (`mA` ≠ `MA`,
  `Pa` ≠ `pa`). This is an exception to Q15. Clashes are settled by a fixed table, never by
  session state (G2):
  - `min` is the minute, unless it is followed by `(`, in which case it is the function call
    `min(…)`. This is a syntactic rule, like the one in §2.3;
  - an exact unit name wins over a prefix + unit split: `h` = hour (not hecto), `d` = day,
    `Pa` = pascal (not peta-year), `cd` = candela (not centi-day). A test MUST check every
    prefix × unit pair for ambiguity at build time;
  - `C` is the coulomb. Celsius is `°C` or `degC` (U5);
  - `e` stays the constant; `in` is the inch (so `in` cannot be the conversion keyword);
  - long names (`meter`, `metre`, `meters`, `hour`, `hours`, …) ignore case, like other builtin
    words.
- **U3 — conversion syntax.** Recommended: `to` and `->`, at a new level 9 (looser than
  comparisons). The right side MUST be a unit expression: units, `×`, `÷`, `^` with integer
  exponents, and an optional leading number (`to 100 km`). Also `to base` (SI base units).
  `in` is excluded because it is the inch.
- **U4 — display unit when no `to` is given.**
  - **(a) Keep the units the user wrote** *(recommended)*. `×` and `÷` combine the operands'
    units, and units of the same dimension merge into the left one (`km × m` → `km²`). `+` and
    `-` show the result in the left operand's unit (`2 h + 30 min` → `2.5 h`). No automatic
    prefix changes: `1500 m` stays `1500 m`. Predictable, and what you write is what you see.
  - (b) Always SI base units: `5 km/h` → `1.388888889 m/s`. Simple, but surprising.
  - (c) Search for the "best" derived unit (`kg·m/s²` → `N`). Friendly, but hard to make
    predictable. Can be added later as `to best`.
- **U5 — temperature.** Recommended for v1: only `K` is a normal unit. `°C` and `°F` are allowed
  **only** as the whole value in `to` conversions (`20 °C to °F` → `68 °F`); anywhere else they
  are an error. Full support for temperature differences (`ΔC`) can come later.
- **U6 — angles.** `rad` = 1 (dimensionless), `deg` = `°` = π/180, `grad`, and `turn` = 2π. This
  gives degrees with no hidden state, which is the "explicit conversion" option of Q8, without
  reopening Q8.
- **U7 — functions on quantities.** `abs`, `max`, `min`, `+`, `-` and comparisons keep or require
  the same dimension. `sqrt` and `cbrt` need powers divisible by 2 or 3. `^` needs a
  dimensionless exponent, and the resulting powers MUST be integers. Transcendental functions
  need dimensionless input. **Rounding functions** (`floor`, `round`, …) round the number *as
  shown in the display unit* (`round(2.567 km)` → `3 km`). This is the one place where the
  display unit affects a value. The alternative is to require dimensionless input.
- **U8 — user-defined units.** Recommended: not in v1, but reserve `:unit name = expr` (for
  example `:unit furlong = 201.168 m`) for later.
- **U9 — exactness.** Store scale factors as exact rationals where the definition is exact (all
  of U1 except those that involve π, such as `deg`). This only pays off with Q17 option C.
- **U10 — echo rendering.** With plain §2.7 rules, `5 km/h` is shown as `[ 5 × km ÷ h ]`.
  Recommended: a number juxtaposed with a unit expression is rendered with a space
  (`5 km`), `÷` between units as `/` (`km/h`), and unit powers as superscripts or `^` (U11).
- **U11 — superscripts.** Accept `²` and `³` in input (`m²`) and show unit powers with
  superscripts? Recommended: accept both, and show `^2` in plain mode for ASCII-safe output.

### 18.6 Effort and technology

| Part | Work |
|---|---|
| Dimension type | a fixed-size array of 8 `i8` powers (7 SI + information), with add, subtract, scale and checks. Small. |
| Unit table | about 150 entries: symbol, long names, dimension, factor, prefixable flag. Generated from a data file at build time, with the ambiguity test from U2. Medium. |
| Quantity | `Number` (Q17) + dimension + display unit. Every builtin needs dimension rules (U7). Medium. |
| Grammar and lexer | unit words, `to`/`->` level, `°`, `Ω`, superscripts. Small. |
| Formatting and echo | U4 and U10. Medium. This is where most of the subtle cases are. |
| Diagnostics | `dimension-mismatch`, `needs-dimensionless`, `invalid-conversion`, `temperature-context`. Small. |
| Spec and tests | a new chapter (§7 Units) and a large transcript set. Medium. |

Overall: **large**. About as much as everything else in the core together, possibly more. It can
be staged: v1 with SI, prefixes, time and angles; then imperial and information; then
temperature differences and user units.

Crates and data:

| Source | Use | Notes |
|---|---|---|
| `uom`, `dimensioned` | — | Units are checked when the program is compiled. They cannot handle units typed in at runtime, so they are not suitable. |
| SI Brochure (BIPM), NIST SP 811 | unit definitions and factors | Public reference data. The recommended source for the table. |
| Rink's `definitions.units` | reference only | GPL-3.0 (Rink's code is MPL-2.0). Do not embed it unless rustcalc3 is GPL. |
| Numbat's unit prelude | reference | MIT / Apache-2.0, so it can be consulted and adapted with attribution. |

A hand-written table is the right size for this project. No runtime units crate is needed.

### 18.7 How other projects handle it

| Project | Model | Notes |
|---|---|---|
| GNU `units` | huge unit database; "You have / You want" conversion | The reference for conversions. GPL. |
| Frink | units as values in a full language | Very large database. Exact rationals. |
| Rink (Rust) | units as values, `->` conversion, GNU-style database | Arbitrary-precision rationals. MPL-2.0 code, GPL-3.0 data. |
| Numbat (Rust) | dimensions as **static types**, with annotations and inference; user-defined units | A scientific language more than a calculator. MIT / Apache-2.0. |
| fend (Rust) | units as values, `to` conversion, rationals | Closest to option B with Q17 C. |
| Qalculate | units, prefixes, currencies, symbolic algebra | Very broad. |
| Windows and Android calculators | separate converter screens, not in expressions | Option D, really. |

### 18.8 Recommendation

**B, staged.** Units as values, with `to`/`->` conversion, display units as written (U4 a),
temperature limited to `to` conversions (U5), radians dimensionless with `deg`/`°` (U6), and no
user units in v1 (U8). Decide Q17 first: units are much more pleasant with exact factors.

Reasons:

- The grammar already supports it. Juxtaposition at the `×` level (Q3) makes `5 km/h` and
  `9.81 m/s^2` parse correctly with no new rules.
- It catches real mistakes (`1 m + 1 s`), not only conversions.
- It solves degrees (Q8) without a mode setting.
- Costs: Q15 needs an exception for unit symbols, `min` gets a syntactic rule, and the echo and
  display rules grow. The feature is large, but it can be staged.

### 18.9 Spec changes if B is chosen

New chapter §7 (Units). Changes to §2.2.4 (fourth word class, case rule), §2.2.5 (`°`, `Ω`,
superscripts), §2.3 (level 9 `to`), §2.7 (U10), §3.1 (quantities), §3.2 (unit display), §4 (the
dimension rules for every builtin), §6 (new error kinds), and the architecture's value type.

---

## Q19. Number bases

### 19.1 The question

Should rustcalc3 read and write numbers in bases other than 10, such as hexadecimal or binary?

### 19.2 Options

**Input:**

- **A. Decimal only** *(the current spec)*.
- **B. The usual prefixes `0x`, `0o` and `0b`** *(recommended)*. `0xff`, `0o755`, `0b1010_0101`.
  Integers only. `_` separators allowed (Q9). Digits ignore case (`0xFF`); the prefix is
  lowercase.
- **C. Any base, with an explicit radix:** `16'ff`, `2'101`, `36'zz`, possibly with fractions
  (`2'0.1` = 0.5). General, but rarely needed. `'` is used for nothing else. Bases above 36
  need a digit alphabet beyond `0-9a-z`.

**Output:**

- **D. A conversion target** *(recommended if Q18 adds `to`)*: `255 to hex` → `0xff`, also
  `to bin`, `to oct` and `to dec`. Only the display changes; the value is the same.
- **E. A session setting** `:set base 16`. All results are then shown in that base. Convenient
  for programmers, but it is hidden state that changes what the same input displays.
- **F. Both D and E.**

### 19.3 Practical effects and rules

```
> 0xff + 1
[ 0xff + 1 ] => 256                (the echo keeps the literal as written; see below)
> 0b1010 × 3 to bin
[ 0b1010 × 3 to bin ] => 0b11110
> 0xff.8
error: malformed number `0xff.8`
> 0x1e5                            (hex digit e, not an exponent)
[ 0x1e5 ] => 485
```

Sub-decisions:

- **Echo of non-decimal literals.** Show them as written (`0xff`) *(recommended: the echo
  should not hide what was typed)*, or in decimal.
- **Non-integers in another base.** Error *(recommended)*, or show fraction digits (`0.1` in
  binary repeats forever, so it needs a digit limit).
- **Negative numbers.** `-0xff` is the prefix minus applied to 255. `-255 to hex` shows `-0xff`
  (sign and magnitude), not two's complement.
- **Large integers.** Without Q17 C, integers above 2⁵³ are not exact, so `0xffffffffffffffff`
  cannot be stored exactly. With Q17 C, any size is exact.
- **Lexing.** `0x` must be checked before juxtaposition: `0xff` is one literal, not `0 × xff`.
  `0b` with no digits is a malformed number.
- **Related, not decided here: bitwise operators** (`&`, `|`, `xor`, `<<`, `>>`, `~`). Once
  hex and binary exist, programmers will want them. `and`/`or` are already the logical functions
  (Q16), so bitwise operations would need symbols or other names (`band`, `bor`, `bxor`,
  `shl`, `shr`). This could be a later question.

### 19.4 Effort, technology and comparisons

- **Effort: small.** A lexer rule, an output formatter for integers in base 2/8/16, a few error
  cases and transcripts. Big-integer crates (Q17) already provide `to_str_radix`/`from_str_radix`.
- **Comparisons:**
  - C, Rust, Python and JavaScript use `0x`/`0o`/`0b` literals.
  - Python has `hex()`/`bin()`, which return strings.
  - GNU `bc` uses `ibase`/`obase` settings (option E). A common trap: after setting `ibase=16`,
    `obase=10` means 16.
  - fend uses `0xff` and `to hex`.
  - Qalculate uses `0x` and display settings.
  - Windows Calculator has a separate "Programmer" mode.

### 19.5 Recommendation

B + D: `0x`/`0o`/`0b` integer literals, shown as written in the echo, and `to hex`/`to oct`/
`to bin`/`to dec` for output (with the `to` operator from Q18; if Q18 is rejected, add `to` just
for this). Non-integers are an error. No base setting. Bitwise operators are a separate question.

---

## Q20. Function bodies with more than one step

### 20.1 The question

A function body is one expression (§3.6). Should a body be able to have several steps, such as
local helper values or several statements?

### 20.2 Why it comes up

- **Repeated subexpressions.** In `#hyp $a $b = sqrt($a^2 + $b^2) / ($a^2 + $b^2)`, the same
  value is written and computed twice.
- **Readability.** Long formulas are easier to read as named steps.
- **Randomness.** `randf(0, 1) + randf(0, 1)` makes two draws. There is no way to use *one* draw
  twice inside a function.
- **Long definitions** are hard to write on one line, especially in the RC file.

### 20.3 Options

**A. Single-expression bodies only** *(the current spec)*. Helper values become helper
functions with extra parameters (`#hyp2 $s = sqrt($s) / $s`, `#hyp $a $b = #hyp2($a^2 + $b^2)`).
This works today, but it is clumsy.

**B. A `where` clause** *(recommended)*. Local, immutable bindings at the end of a statement:

```
> #hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2
> #roll = $r + $r where $r = randi(1, 6)
> $area = pi $r^2 where $r = 2.5
```

- Several bindings are separated by commas and evaluated left to right. Each one can use the
  parameters and the bindings before it.
- Bindings hide session variables with the same name, like parameters do (§3.6.3), and disappear
  when the statement ends.
- `where` is only allowed at the top of a statement: in a function body, in the right side of an
  assignment, or in an expression statement. It cannot be nested.
- The language stays one line per statement, with no mutation.

**C. A `let` function** in the style of a spreadsheet: `let($s, $a^2 + $b^2, sqrt($s) / $s)`.
It needs no new statement syntax, but `$s` in the first argument is a *binding*, not a use,
which no other function does. Hard to read when nested.

**D. Block bodies with statements:** `#f $a = { $t = $a × 2; $u = $t + 1; $u^2 }`, possibly over
several lines. The most familiar form for programmers, but it is a big change:

- assignments inside blocks raise the question of whether they can change session variables.
  That breaks function purity (Q1) and statement atomicity (§3.3);
- multi-line input needs continuation prompts in the REPL and changes "one line = one
  statement" (§2.1) everywhere: scripts, RC file, history, error line numbers;
- it moves rustcalc3 toward a general programming language (a non-goal, §1.3).

**Separate sub-question: line continuation.** Independently of B–D, a line ending in `\` could
continue on the next line. This applies in scripts and the RC file only, or also in the REPL
with a `…` prompt. Recommended: scripts and RC file only, for long definitions.

### 20.4 Effort, technology and comparisons

| Option | Effort |
|---|---|
| A | none |
| B | small–medium: grammar (lowest level, top of statement only), a local scope frame between parameters and session variables, echo rendering, about 3 new error cases (duplicate binding, `where` in a nested position, unknown variable in a binding) |
| C | small, but awkward |
| D | large: statements inside expressions, block scoping rules, multi-line input in every mode |

Comparisons:

- Haskell's `where`, and mathematical writing ("…, where *s* = *a*² + *b*²"): option B.
- Excel and Google Sheets added `LET(name, value, calculation)`: option C. Spreadsheets reached
  the same need, and solved it without statements.
- GNU `bc` has `define f(x) { auto t; t = …; return … }`: option D. A full small language.
- Most calculator REPLs, like Qalculate, allow single-expression functions only: option A.

### 20.5 Recommendation

**B**, a `where` clause with immutable local bindings, plus `\` line continuation in scripts and
the RC file. This removes repeated subexpressions and makes the single-draw random case possible.
It keeps functions pure, statements atomic and the language one statement per line. Revisit D
only if real use shows a need for statements.
