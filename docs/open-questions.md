# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)), Q17
([0003](decisions/0003-number-representation.md)) and Q18 ([0004](decisions/0004-units.md)).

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
