# 6. Diagnostics

Every failure in the core is a **diagnostic**, never a panic. A diagnostic has:

- a **kind** (§6.1) — a stable identifier that tests and API users can match on;
- a **message** — one line of text for people; its wording is not stable;
- a **primary span** — where the problem is, in a **source**: the input statement, or the body
  of a user function;
- zero or more **hints**;
- a **trace** — the chain of user-function calls, for errors raised inside a function (§6.2).

## 6.1 Kinds

| Kind | Raised by | Span | Message (example) | Hints |
|---|---|---|---|---|
| `unexpected-character` | lexer | the character, or `@` and the word after it | ``unexpected character `@` ``, `` `@x` is not a statement number; write `@` and digits, as `@5` `` | |
| `malformed-number` | lexer | the whole run | ``malformed number `1.2.3` `` | |
| `size-limit` | lexer or evaluator | the literal or operation | ``the result would have about 31682 digits, more than limits.exact_digits allows (19728)`` | how to raise the limit (§3.1): `9000! with exact_digits 32000, or :set exact_digits 32000` |
| `unknown-name` | parser | the word | ``unknown name `pie` `` | `did you mean `pi`?` (a builtin or unit word within edit distance 2); ``write `0xFF` `` after `0XFF` (§2.2.2) |
| `unexpected-token` | parser | the token | ``unexpected `)` `` | expected tokens, if few; after a `to` target, to put the conversion in parentheses (§7.7); at a `;` or line break after a complete statement, that only one statement runs at a time, showing the input as a block `{ …; … }` if that is valid |
| `expected-expression` | parser | the token where an expression was expected, or the end of the statement | `expected an expression` | |
| `unclosed-paren` | parser | the `(` that is not closed | ``this `(` is never closed`` | |
| `unmatched-paren` | parser | the extra `)` | ``unmatched `)` `` | |
| `invalid-parameter` | parser | the parameter | `parameters must be variables` | ``write `$x` `` |
| `duplicate-parameter` | parser | the second use | ``parameter `$a` is listed twice`` | |
| `reserved-name` | parser | the target | ```$ans` cannot be assigned`` | |
| `too-deep` | parser | the token at which the limit was passed | `expression is nested too deeply (limit 256)` | |
| `input-too-long` | lexer | the whole statement | `input is longer than 64 KiB` | |
| `unknown-command` | parser | the command name | ``unknown command `:frobnicate` `` | a close command name |
| `invalid-argument` | parser or session | the argument, or the end of the line if one is missing | ``precision must be between 1 and 1000, got 0`` | |
| `arity` | parser (builtins), evaluator (user functions) | the call | ``#hyp takes 2 arguments, got 1`` | ``write `#hyp(a, b)` `` when a paren-less form was used |
| `unknown-variable` | evaluator | the variable, `_N` or `@N` | ``unknown variable `$y` ``, ``no result `_5` ``, ``no result `@5` `` (§3.5) | `no result yet` (for `$ans` or `_N` before any result); for `_N`: how many results there are, that only the last 1000 are kept, or for `_0` that `_1` is the last; for `@N`: that statement N has no result, the number of the current statement, that only the last 1000 are kept, which `:reset` forgot it, or for `@0` that statements are numbered from 1; a close variable name |
| `unknown-function` | evaluator | the function name | ``unknown function `#tx` `` | when the name is a builtin: `` `randint` is a builtin function: write it without `#`, as `randint(…)` `` (or the same for a builtin constant); otherwise a close function name |
| `domain` | evaluator | the call or operator | ``division by zero``, ``sqrt needs a non-negative argument, got -4``, ``factorial needs a non-negative integer, got 2.5``, ``band needs integers, got 2.5``, ``complex numbers have no order`` | when the divisor only agrees with 0 to `compare_digits` digits: `the divisor agrees with 0 to 100 digits`; for a real function outside its real domain with `complex off`: `:set complex on, or with complex on, for a complex result` (§3.10.3) |
| `undecidable` | evaluator, only with `compare strict` | the comparison or call | ``cannot decide whether the two sides are equal (they agree to 100 digits)`` | ``:set compare tolerant, or --compare tolerant, to accept an approximate decision`` |
| `dimension-mismatch` | evaluator | the operator or call | ``cannot add length and time`` | ``give the number a unit, such as 1 m`` (§7.10) |
| `needs-dimensionless` | evaluator | the call | ``sin needs a dimensionless argument, got length`` | |
| `invalid-power` | evaluator | the operator or call | ``sqrt needs even powers, got m¹`` | |
| `invalid-conversion` | parser or evaluator | the whole conversion | ``cannot convert length to time``, ``cannot show a value with units in another base`` | ``m means meter; s means second`` (§7.10) |
| `temperature-context` | parser | the temperature literal | ``°C is a temperature scale, not a unit, so it cannot be used in a calculation`` | ``convert it to kelvin first: (20 °C to K)`` |
| `unclosed-block` | parser | the `{` that is never closed | ``this `{` is never closed`` | |
| `block-needs-result` | parser | the block | `a block must end with an expression` | |
| `duplicate-binding` | parser | the second binding's name | ```$s` is bound twice``, ``` `$x` is already a parameter``` | |
| `used-before-bound` | parser | the use | ``local `$b` is used before it is bound`` | `move the binding of $b earlier` |
| `too-complex` | evaluator | the operation | `this value is too complex to compute: it nests more than 10000 operations deep (limits.real_depth)` | how to raise the limit (§3.1) |
| `interrupted` | evaluator, REPL only | the whole statement | `interrupted` | |
| `recursion-limit` | evaluator | the call that passed the limit | `recursion limit reached (256 calls deep, limits.call_depth)` | `check that the recursion stops`, then how to raise the limit (§3.1) |
| `load-failed` | CLI (`:load`, §5.11) | the path | ``cannot read lib.calc: No such file or directory``, ``lib.calc is already being loaded``, ``files are loaded too deeply (limit 16)`` | for a loop: `a file cannot load itself, directly or through other files` |

Builtin arity is known in advance, so arity errors for builtins MUST be reported before
evaluation starts.

Only one diagnostic is reported per statement: the first one found, in source order. (Reporting
several errors at once can be added later; the API returns a list; see design/architecture.md.)

## 6.2 Trace

When an error is raised inside a user function, the trace lists each active call, innermost
first. Each frame has the function's name, its body source and the span of the call inside that
body. The outermost frame is the input statement.

If there are more than 8 frames, only the first 3 and the last 3 are shown. Between them is the
line `  … N more calls …`.

## 6.3 Rendering

Plain text form:

```
error: <message>
  <source>
  <carets>
  hint: <hint>
```

- `<source>` is the input line. Inside a function, it is `in #name: <body source>`.
- If the source has several lines (a block, §2.5.2), only the line that holds the start of the
  span is shown, and the carets stop at the end of that line.
- `<carets>` is a row of `^` under the span, one for each display column of the span. A span that
  is empty (at the end of the line) is shown as a single `^` after the last character.
- Each trace frame after the first adds a source line and a caret line:
  `called from #name: <body>` or `called from input: <line>`.
- In script and RC mode, `FILE:LINE: ` (or `rc:LINE: `) comes before `error:`.
- Tab characters in a source line are shown as one space each, so that the carets stay aligned.
- Caret positions use display width (wide CJK characters count as 2) when it can be known.
  Otherwise they use one column per `char`.

With colour on: `error` is bold red, the carets are red, and `hint` is bold cyan.

### Examples

```
> 1 + 2 +
error: expected an expression
  1 + 2 +
         ^
> (1 + 2
error: this `(` is never closed
  (1 + 2
  ^
> 1 + 2)
error: unmatched `)`
  1 + 2)
       ^
> 2 × pie
error: unknown name `pie`
  2 × pie
      ^^^
  hint: did you mean `pi`?
> 1.2.3 + 1
error: malformed number `1.2.3`
  1.2.3 + 1
  ^^^^^
> sin(1, 2)
error: sin takes 1 argument, got 2
  sin(1, 2)
  ^^^^^^^^^
> 1 < 2 < 3
error: unexpected `<`
  1 < 2 < 3
        ^
  hint: comparisons cannot be chained
> #f x = x
error: parameters must be variables
  #f x = x
     ^
  hint: write `$x`
> $ans
error: unknown variable `$ans`
  $ans
  ^^^^
  hint: no result yet
```

## 6.4 Notes

A **note** is not an error. It is printed after a successful result, to stderr, when the result
is marked approximately decided (§3.1.3):

```
> sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)
[ √(2) + √(3) == √(5 + 2√(6)) ] => ≈ 1
  note: decided by comparing 100 digits
```

- Only one note is printed per statement, even if several decisions were approximate.
- In script and RC mode, the `FILE:LINE: ` prefix comes before `note:`. The RC file is silent, so
  its notes are not shown.
- In one-shot mode the note goes to stderr, and the exit code is still 0.
