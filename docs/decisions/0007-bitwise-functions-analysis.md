# 0007 (analysis) — Bitwise operations: options considered

This is the analysis written while Q21 was open. It is kept for reference. The decision is in
[0007-bitwise-functions.md](0007-bitwise-functions.md).

## Q21 (closed). Bitwise operations

### 21.1 The question

Numbers can now be typed and shown in hex, octal and binary (§2.2.2, §3.2.3). Programmers will
want bitwise operations on integers: AND, OR, XOR, NOT, and shifts. Should rustcalc3 have them,
and how are they written?

### 21.2 Constraints

- `and`, `or` and `not` are already the logical functions (decision 0002).
- `!` is the factorial, `^` is the power, and `%` is the remainder, so the C symbols for NOT and
  XOR are taken.
- `<` and `>` are comparisons. `<<` and `>>` are free, but `a << b` next to `a < b` is easy to
  misread.
- Values are exact integers of any size, and negative numbers are sign and magnitude (§3.2.3), so
  NOT and negative operands need a rule (for example, infinite two's complement, as in Python).

### 21.3 Options

- **A. None.**
- **B. Functions only:** `band(a, b)`, `bor`, `bxor`, `bnot`, `shl(a, n)`, `shr(a, n)`. No new
  syntax. Two-argument functions need parentheses: `band(0xff, 0x0f)`.
- **C. Symbols:** `&`, `|`, `<<`, `>>`, plus word operators `xor` and `bnot`. Needs new precedence
  levels (C puts `&` below comparisons, a common source of bugs; Python puts it above them).
- **D. B now, C later.**

### 21.4 Recommendation

Not yet written.
