# 0005 — Number bases

- **Status:** accepted
- **Date:** 2026-12-12
- **Analysis:** [0005-number-bases-analysis.md](0005-number-bases-analysis.md)
- **Spec:** §2.2.2 (input), §3.2.3 (output), §7.7 (`to` targets)

## Context

Programmers often need hexadecimal, octal and binary. Numbers are exact (decision 0003), so large
integers such as `0xffffffffffffffff` are exact, and the `to` operator (decision 0004) gives a
natural place for output conversion.

## Decision

| | Decision |
|---|---|
| Input | `0x`, `0o`, `0b` prefixes for integers, **and** an explicit radix `R'digits` for any base 2–36, with an optional fraction (`2'0.1` = 0.5). Digits ignore case; prefixes are lowercase; `_` separators allowed; no exponent |
| Output | Per result, with `to hex`, `to oct`, `to bin`, `to dec`, and `to radix N` for any base 2–36. A session setting `base` (default `dec`) sets the default output base for dimensionless results; `to dec` overrides it. Input is never affected by the setting |
| Base of a value | *(Amended after review.)* A dimensionless value carries an output base, like a display unit. Based literals (`0xff`, `16'ff`) and `to hex/oct/bin/dec/radix N` set it; arithmetic, rounding and bitwise functions keep the base of the first operand that has one (`0xff + 1` → `0x100`); comparisons, logical functions and functions that need a plain number drop it; values with units have none. A value's own base wins over the session setting |
| Output format | `0x`/`0o`/`0b` for integers in bases 16/8/2; `N'digits` otherwise. Every output reads back as the same value |
| Non-integers | Shown with fraction digits: exact if the value terminates within *P* digits, otherwise rounded to *P* significant digits and marked `≈` |
| Echo | Based literals are shown as written (minus `_`) |
| Negatives | Sign and magnitude: `-0xff`. No two's complement |
| Units | Base output needs a dimensionless value |
| Bitwise operators | Not decided here: open question Q21, settled by [0007](0007-bitwise-functions.md) |

## Consequences

- `'` becomes part of number syntax. `hex`, `oct`, `bin`, `dec` and `radix` are reserved as `to`
  targets.
- `to base` keeps meaning SI base units; `to radix N` is the arbitrary-base form.
- Effort is small: a lexer rule and a base-*N* formatter on top of the number engine's digit
  generation.
