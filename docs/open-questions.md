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

**E. Symbolic.** `√2`, `π/4` and similar forms are kept and simplified. A non-goal (§1.3); listed
only for completeness.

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

### 17.10 Recommendation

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
- `Number` is an opaque type in the core API. Changing the fallback to big floats (C2), or even
  adding constructive reals later, does not change the language.

### 17.11 Spec changes if C is chosen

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
