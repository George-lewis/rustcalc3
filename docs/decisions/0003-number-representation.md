# 0003 — Number representation: exact reals (D + E1) with tolerant, flagged decisions

- **Status:** accepted
- **Date:** 2026-12-12
- **Supersedes:** the Q5 entry of [0001](0001-initial-language-decisions.md). Extends its Q6 entry.
- **Analysis:** [0003-number-representation-analysis.md](0003-number-representation-analysis.md)

## Context

The first spec used IEEE 754 binary64 for every value. With binary64, `0.1 + 0.2 == 0.3` is false,
`floor(4.35 × 100)` is 434, `171!` is `inf` and `sin(pi)` is not 0. Those flaws are visible to users
and make `floor`, `round`, `%` and the comparisons (and so `if`) unreliable. The options were:
binary64 (A), big floats (B), exact rationals with a float fallback (C1/C2), constructive reals
(D), and symbolic forms (E1 recognised exact constants; E2 full computer algebra). They are
compared in the analysis document.

## Decision

**D + E1, with tolerant, flagged decisions.**

1. **Three kinds of value** (§3.1):
   - exact rationals of any size;
   - **forms**: a rational times one recognised constant (π, √n, e^r, ln n);
   - **computed reals**, which produce as many correct digits as are asked for.

   Every operation yields the most exact kind possible (§3.1.1).
2. **No `inf` or `NaN`.** Division by zero, `sqrt` of a negative, `ln` of a value ≤ 0,
   `tan(π/2)` and similar are **domain errors**.
3. **Decisions** (comparisons, truth in `if`/`and`/`or`/`not`, rounding functions, domain checks)
   are exact for rationals and forms. For computed reals, digits are computed up to
   `compare_digits` (default 100). If the two sides still agree:
   - **tolerant** (default): they are treated as equal. The result is **marked**: shown with `≈`
     and a note. The mark spreads to everything computed from it;
   - **strict** (`:set compare strict`, `--strict`): an *undecidable* error.

   Limits are counted in digits, never in time, so results stay deterministic.
4. **Display** (§3.2): a value without `≈` is exactly what is shown. Forms are shown with a
   decimal approximation (`2√2 ≈ 2.828427125`). Other non-terminating values are shown as
   `≈ <P digits>`. `:set display fraction` shows rationals as `p/q`. The display precision *P*
   goes from 1 to 1000 digits, and every digit shown is correct.
5. **Size limit:** exact numerators and denominators are limited to `exact_bits` (default 65,536
   bits). The limit is checked **before** computing. Going past it is a *size limit* error.
6. **Literals are exact** (`0.1` = 1/10); *number out of range* no longer exists.

## Consequences

- Spec changes: §1.3 (non-goal is now computer algebra only), §2.2.2 (exact literals), §2.7
  (literal format), §3.1–§3.2 (rewritten), §3.9 (settings `display`, `compare`, `compare_digits`,
  `exact_bits`; precision up to 1000), §4 (domain errors in place of IEEE values; exact behaviour
  of each builtin), §5 (`--strict`), §6 (`size-limit`, `undecidable`, notes in §6.4).
- The core needs a real-number engine. Evaluate `realistic` first; the alternative is to write
  our own on `num`/`dashu`, porting Android's CR / UnifiedReal algorithms (design/architecture.md).
- Speed is less predictable than with floats. Displaying or comparing a computed real can mean
  re-evaluating it at a higher precision. Deep chains of computation must be evaluated without
  native recursion.
- True identities that the exact rules do not recognise (for example `√2 + √3 == √(5 + 2√6)`)
  give `≈ 1` with a note, never a silent guess.
- The exact-form table (§3.1.1) can grow in later versions without changing any value, only
  making more results exact.
