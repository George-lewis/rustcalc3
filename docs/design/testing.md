# Testing strategy

The spec is normative, so the tests are built from it.

## 1. Transcript conformance tests

Every fenced block in `spec/` and in `README.md` whose first line starts with `> ` is a
**transcript**. The test
`crates/rustcalc3-core/tests/spec_transcripts.rs` reads the transcripts **straight from the Markdown**, so there is one
copy and the docs and the tests cannot drift apart.

Rules:

- A transcript's id is `<file> §<section> #<n>`: the *n*-th transcript under that section heading,
  for example `03-semantics.md §3.6.5 #1`. README headings have no numbers, so there the section
  is the heading text: `README.md §"Complex numbers" #1`.
- A block directly after the line `<!-- not tested -->` is not a transcript. Use it only for an
  example that needs the terminal program, such as `:load` of a file.
- Each transcript runs in a **new session**: default config, no RC file, seed 0, no colour.
- A line that starts with `> ` is input. Lines right after it that start with `... ` are more input
  for the same statement (a block, §2.5.2), as the REPL shows them. The lines after that, up to
  the next `> ` or the end of the block, are the expected output: stdout and stderr together, in
  the order they were written.
- Comparison is exact, character for character. The output text comes from `rustcalc3_core::text`,
  the same functions the CLI uses.
- Transcripts that a later stage of the implementation plan will make pass are listed in
  `crates/rustcalc3-core/tests/spec/pending.txt` with that stage. The test fails if a transcript fails and is not
  pending, if a pending transcript passes, or if the list names a transcript that does not exist.
- Every MUST in the spec SHOULD have at least one transcript or unit test. Put the spec section in
  a comment.

Other spec-derived checks are in `crates/rustcalc3-core/tests/spec_tables.rs`: for example, the diagnostic kinds in the
code must match the table in §6.1.

## 2. Unit tests

- **Lexer:** token kinds and spans for each rule in §2.2, including the number/exponent table and
  malformed numbers.
- **Parser:** the precedence tables in §2.3.1, given as `(input, fully parenthesized rendering)`
  pairs.
- **number/:** the tables in §3.1.1, §3.1.2 and §3.2.1. Edge cases: powers of ten at the
  fixed/scientific thresholds, values at a rounding boundary, the size limit (just under and just
  over), and form display (coefficients 1, −1, fractions, letters needing a space).
- **Decisions (§3.1.3):** exact decisions on rationals and forms; computed reals that differ only
  past digit 50; identities that are true but not recognised (tolerant gives `≈ 1` and a note;
  strict gives an error); propagation of the mark through `if`, `and`, `or` and arithmetic.
- **Digit correctness:** for each function, compare displayed digits with reference values
  generated offline at high precision (for example with mpmath), and stored as fixtures.
- **Builtins:** every row in §4, including every domain error.
- **Bases (§2.2.2, §3.2.3):** every malformed-number example; digits for every base 2–36;
  terminating and non-terminating fractions; rounding at *P* digits in base *N*; read-back of every
  output form; which operations keep, set and drop a value's base, and its priority
  over the `base` setting.
- **Local bindings (§2.5.2, §3.6.5):** `where` and the equivalent block give the same tree; every
  binding error; bindings evaluated once and in order (checked with a seeded `randi`); multi-line
  blocks in the REPL, scripts (line numbers), the RC file and history.
- **Units (chapter 7):** the ambiguity test over every prefix × unit pair (§7.2.3); every unit
  factor against a reference table; the merge rules of `written` display; `best` prefix choice at
  the 1 and 1000 boundaries; spelled-out names reading back as the same value; each unit error.

## 3. Property tests (proptest)

| Property | Generator |
|---|---|
| The lexer, parser and `Session::execute` never panic | arbitrary Unicode strings, and strings drawn from the token alphabet |
| Round trip: `parse(render(s)) ≅ s` (§2.7) | random ASTs from the grammar |
| A failed statement leaves the session unchanged (§3.3) | random sessions plus statements that fail |
| Formatting: `parse(literal_format(x)) == x` for every literal; a displayed form reads back as the same value | arbitrary decimal literals and forms |
| Exact arithmetic laws hold on rationals (associativity, distributivity, `(a ÷ b) × b == a`) | arbitrary rationals |
| Depth limits give an error, not a stack overflow | nesting up to and past 256, recursion past `limits.call_depth` |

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
