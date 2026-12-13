# 0007 — Bitwise operations as functions

- **Status:** accepted
- **Date:** 2026-12-13
- **Analysis:** [0007-bitwise-functions-analysis.md](0007-bitwise-functions-analysis.md)
- **Spec:** §4.2.6

## Context

Hex, octal and binary input and output (decision 0005) make bitwise operations an obvious need.
`and`, `or` and `not` are already the logical functions (decision 0002), and `!`, `^` and `%`
are taken, so the C operator symbols do not fit directly.

## Decision

**Option D: functions now, symbols possibly later.**

- New builtin functions: `band`, `bor`, `bxor` (2 or more arguments), `bnot`, `shl`, `shr`.
- They work on integers of any size. Negative integers behave as two's complement of unlimited
  width (as in Python), so `bnot(a)` = −*a* − 1 and `shr` rounds toward −∞.
- Non-integers, negative shift counts and dimensioned values are errors. Results obey the size
  limit.
- No new syntax.

## Consequences

- The function names are reserved builtin words (§2.2.4).
- Output in a base is unchanged: sign and magnitude (`bnot 0 to hex` → `-0x1`).
- A later decision can add symbol operators (`&`, `|`, `<<`, `>>`, a word `xor`) with their own
  precedence levels. That needs care: C puts `&` below the comparisons, a common source of bugs.
