# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)), Q17
([0003](decisions/0003-number-representation.md)), Q18 ([0004](decisions/0004-units.md)) and Q19
([0005](decisions/0005-number-bases.md)).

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

---

## Q21. Bitwise operations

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

Not yet written. Decide after Q20.

