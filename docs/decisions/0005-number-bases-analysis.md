# 0005 (analysis) — Number bases: options considered

This is the analysis written while Q19 was open. It is kept for reference. The decision is in
[0005-number-bases.md](0005-number-bases.md). Where this analysis and the decision differ, the
decision applies.

## Q19 (closed). Number bases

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

- **D. A conversion target** *(recommended; uses the `to` operator from §7.7)*: `255 to hex` → `0xff`, also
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
- **Large integers.** Numbers are exact (decision 0003), so `0xffffffffffffffff` and larger are
  stored exactly, up to the size limit.
- **Lexing.** `0x` must be checked before juxtaposition: `0xff` is one literal, not `0 × xff`.
  `0b` with no digits is a malformed number.
- **Related, not decided here: bitwise operators** (`&`, `|`, `xor`, `<<`, `>>`, `~`). Once
  hex and binary exist, programmers will want them. `and`/`or` are already the logical functions
  (Q16), so bitwise operations would need symbols or other names (`band`, `bor`, `bxor`,
  `shl`, `shr`). This could be a later question.

### 19.4 Effort, technology and comparisons

- **Effort: small.** A lexer rule, an output formatter for integers in base 2/8/16, a few error
  cases and transcripts. Big-integer crates (§3.1) already provide `to_str_radix`/`from_str_radix`.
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
`to bin`/`to dec` for output (with the `to` operator, §7.7). Non-integers are an error. No base setting. Bitwise operators are a separate question.
