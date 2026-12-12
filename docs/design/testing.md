# Testing strategy

The spec is normative, so the tests are built from it.

## 1. Transcript conformance tests

Every fenced example in `spec/` that starts with `> ` is a **transcript**. Transcripts are kept
as files in `tests/spec/`. Each file starts with a comment that names its spec section:

```
// spec: 02-syntax §2.4.1
> 2 pi
[ 2 × π ] => 6.283185307
> 2 -3
[ 2 - 3 ] => -1
```

Rules:

- Each file runs in a **new session**: default config, no RC file, seed 0, no colour.
- A line that starts with `> ` is input. The lines after it, up to the next `> ` or the end of the
  file, are the expected output: stdout and stderr together, in the order they were written.
- Comparison is exact, character for character.
- A test (`spec_doc_sync`) extracts the transcripts from the Markdown and checks that each one
  also exists in `tests/spec/`. Then the spec and the tests cannot drift apart. Option: generate
  `tests/spec/` from the Markdown directly, so there is only one copy.
- Every MUST in the spec SHOULD have at least one transcript or unit test. Put the spec section in
  a comment.

## 2. Unit tests

- **Lexer:** token kinds and spans for each rule in §2.2, including the number/exponent table and
  malformed numbers.
- **Parser:** the precedence tables in §2.3.1, given as `(input, fully parenthesized rendering)`
  pairs.
- **number.rs:** the table in §3.2.1, plus edge cases: powers of ten at the fixed/scientific
  thresholds, `±0`, subnormals, `f64::MAX`, `NaN`.
- **Builtins:** every row in §4, including domain errors and NaN propagation.

## 3. Property tests (proptest)

| Property | Generator |
|---|---|
| The lexer, parser and `Session::execute` never panic | arbitrary Unicode strings, and strings drawn from the token alphabet |
| Round trip: `parse(render(s)) ≅ s` (§2.7) | random ASTs from the grammar |
| A failed statement leaves the session unchanged (§3.3) | random sessions plus statements that fail |
| Formatting: `parse(literal_format(x)) == x` for every finite `x` | arbitrary `f64` |
| Depth limits give an error, not a stack overflow | nesting up to and past 256, recursion past `max_depth` |

Optional: a `cargo fuzz` target on `Session::execute`.

## 4. CLI tests (assert_cmd)

- One-shot output and exit codes 0, 1 and 2.
- Script mode: `FILE:LINE:` prefixes, continuing after errors, exit code 1.
- RC file: `--rc`, `RUSTCALC3_RC`, `--no-rc`; a missing default file is silent; a missing named
  file exits with 2; `rc:LINE:` errors.
- `--color never` and `NO_COLOR` give the exact plain text. `--color always` gives ANSI codes.
- History: entries are appended at once; history that cannot be written gives a warning and the
  REPL continues. Test this with a pseudo-terminal only if it is cheap; otherwise test the
  history module directly.

All CLI tests set `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `HOME` to a temporary directory, so they
never touch the developer's real files.
