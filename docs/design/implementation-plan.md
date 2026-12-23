# Implementation plan

This document plans how rustcalc3 is built from the spec. It is guidance, not normative: the spec
in `spec/` is normative, and [architecture.md](architecture.md) and [testing.md](testing.md)
describe the target structure and the tests. Where this plan and the spec disagree, the spec wins
and this plan is corrected.

**Status:** draft, written 2026-12-13. No decisions are pending.

**Progress:**

| Stage | State | Notes |
|---|---|---|
| 0 | done | Workspace split into `rustcalc3-core` (library) and `rustcalc3` (CLI). 23 transcripts found, all pending (stage 4: 15, stage 5: 5, stage 6: 3). Dev-dependencies (`proptest`, `assert_cmd`) are added by the first stage that uses them |
| 1 | done | Lexer with char spans; numbers in all bases; word classification with the `min` rule; name tables for builtins (`builtins`) and units/prefixes (`units::table`). Tests: one per §2.2 table, the unit ambiguity and clash tests (§7.2.3), and proptest no-panic runs. `Session::is_incomplete` uses the lexer. `proptest` added here |
| 2 | done | Parser, commands and echo with roles; public `echo()`. Flat chains keep the tree shallow; the nesting limit is checked on a 64 MiB thread (debug builds need about 6 MiB for 256 levels). The round-trip proptest (2000 cases) found three echo bugs, now fixed. The spec-echo test checks 126 echoes and 14 syntax errors from the spec. Spec fixes: a sign starts a builtin's argument (§2.3); `#f($a, $b) =` is a valid definition (§2.5); every power spelling works in unit powers (§7.3.2); §3.6.5 transcript corrected. `num-bigint` and `num-traits` added here, for the literal format |
| 3 | done | Number engine in `number/`: size-checked rationals, forms with every §3.1.1 rule, computed reals, decisions and the result format. Computed reals use **ball arithmetic** (midpoint and proven error bound, evaluated bottom-up in a loop at one working precision, doubled until the result is precise enough) instead of Boehm's top-down requests: `sin` nested 10,000 deep takes 0.06 s for 10 digits, where the request design took 354 s. With that, the limits of decision 0008 bound the time and no work budget is needed. Tests: §3.1.1, §3.1.2, §3.2.1 and the chapter 4 examples; 28 functions against mpmath to 1000 digits (`tests/fixtures`); `realistic` as an oracle on random expressions; every work limit at its boundary. Spec fixes: a form's coefficient is an integer or a fraction, never a decimal (`π/2`, not `0.5π`, §3.2.1), and so is the exponent of `e^r` (`e^(1/2)`, not `e^0.5`, §3.1.2). `num-rational` and `num-integer` added here, `realistic` as a dev-dependency |
| 4 | done | Evaluator in `eval/`: each statement is compiled to a flat instruction list and run by a loop with its own value and call stacks, so neither deep expressions nor recursion to `max_depth` 10,000 use the native stack. `if`, `and` and `or` compile to jumps, so the branch that is not taken is never evaluated. Parameters and locals are resolved when compiling; session variables and functions are resolved when they are reached (late binding). A session owns one evaluation thread with a 64 MiB stack, because parsing, echo and compiling recurse once per level of nesting; the session state never leaves that thread. Statements are atomic: nothing is stored until the statement succeeds. Diagnostics carry the call trace (§6.2), shortened to 3 + 3 frames past 8. `randf`/`randi` use ChaCha8 seeded from `seed`. The bitwise functions (§4.2.6) work on integers here; their §4.2.6 transcript waits for base output in stage 6. Tests: all 15 stage 4 transcripts, and 19 evaluator tests for atomicity, `$ans`, laziness, arity hints, late binding, traces, the recursion limit, the seed, `:unset` and settings |
| 5 | done | Quantities in `units/quantity.rs`: the value in SI base units, eight integer dimension powers, and a display: the written unit list (merged by dimension, §7.5.2) and an optional pin set by `to` (target units, a multiple such as `30 min`, `written`/`best`/`base`, or a temperature scale). The pin wins over the `units` setting and is kept by `+`, `-` and the other operations that take the left operand's display; `×` and `÷` join the two lists and drop it. Exact factors for every unit of §7.2.1, including π for angles, so `sin(30°)` is exactly 0.5. Display in `units/display.rs`; `best` chooses the prefix after rounding: SI prefixes from the shown exponent, and binary prefixes for information (`KiB`, `MiB`, …; a spec change asked for in review). When a power does not divide the display units (`sqrt(4 ha)`), the base units are shown. Tests: the 5 chapter 7 transcripts (with §3.6.5), 12 unit tests for the rules of §7.3–§7.10, and a property test that every exact displayed quantity reads back as the same value (300 random quantities in all three displays, decimal and fraction). That test led to a spec change: a fraction before a unit is parenthesized, `(25π/4) m`, because `25π/4 m` reads back as 25π ÷ (4 m) (§7.5.3, §3.6.5). Spec fix: `999.9996 m to best` at P = 4 is `≈ 1 km` (§7.5.2) |
| 6 | done | Base-*N* output in `number/radix.rs`: integers exactly with all their digits; a value that terminates within *P* significant base-*N* digits exactly; anything else rounded correctly to *P* digits (ties to even, the same enclose-and-round method as decimal output, so `π` and `exp(1000)` work), trailing zeros removed, marked `≈`. Values carry an output base, set by based literals and `to hex/oct/bin/dec/radix N`, kept by the operations of §3.2.3 (the first operand that has one) and dropped by the rest; the `base` setting covers values without one; values with units are always decimal. The bitwise functions came in stage 4; here they gained bases. Tests: the 3 remaining transcripts, so every spec transcript now passes and the pending list is empty; base tests for the table, rounding (carry, ties, more digits than *P*), propagation and the setting; a property test that base output reads back (exactly, or within one unit in the last place if rounded) |
| 7 | done | The `rustcalc3` program: `cli.rs` (options, with `clap`), `run.rs` (script mode and the RC file: lines are joined while `Session::is_incomplete`, errors get `FILE:LINE:` from the start of the span or of the input frame of the trace), `repl.rs` (the loop works on a line-reader trait, so it is tested with scripted input; `rustyline` supplies the editor and the history file, which keeps a block as one entry), `rc.rs` (paths with `directories`, `--init-rc`) and `style.rs` (colour). Colour uses hand-written ANSI codes instead of `anstream` and `anstyle`: the rules of §5.7 are a few lines, and the codes are only added to text that the core already formats, so with colour off the output is exactly the plain text. Ctrl-C while a statement runs sets a flag (`Session::interrupter`) that the evaluation loop and the real-number evaluation check; the statement fails with `interrupted` and the session is unchanged. Carets use display width (`unicode-width`). An expression argument may start with a negative number (`rustcalc3 -5 + 1`); anything else that starts with `-` goes after `--`. Tests: 10 unit tests for the REPL loop (prompts, blocks, Ctrl-C, Ctrl-D, history entries), script output and colour, and 7 process tests with `assert_cmd` for every mode, option, exit code and RC rule of chapter 5, in a temporary home directory |
| 8 | not started | |

## 1. Principles

1. **The spec examples are the acceptance tests.** Stage 0 builds the transcript runner first.
   Every later stage is "done" when a named set of spec examples passes.
2. **Every stage ends green.** `cargo fmt --check`, `cargo clippy -- -D warnings` and
   `cargo test --workspace` pass at the end of each stage, and the stage is one or more commits on `main`.
3. **Examples that belong to a later stage are listed as pending,** not deleted or skipped
   silently. The runner fails if a pending example **passes**, so the list cannot go stale (§4).
4. **No behaviour without a spec line.** If the code needs a rule the spec does not give, the rule
   goes into the spec first (as a fix, or as an open question). §6 lists the gaps found so far.
5. **The core never panics and never overflows the stack** (G5). From stage 1, each stage adds
   its inputs to a no-panic property test.

## 2. Number engine: findings and recommendation

Decision 0003 named the `realistic` crate as the first candidate. It was checked on
2026-12-13 (version 0.8.2, Apache-2.0, depends on `num`), with a throwaway program outside the
repo.

### 2.1 What works

- The model matches decision 0003: a rational × one recognised constant, plus a computed real.
  Most exact results of §3.1.1 come out right: `√8` = 2√2, `√2 × √2` = 2, `√2 × √3` = √6,
  `τ ÷ π` = 2, `sin(π/6)` = 1/2, `cos(π/4)` = √2/2, `tan(π/3)` = √3, `sin π` = 0,
  `exp(ln 2)` = 2, `ln 4` = 2 ln 2, `0.1 + 0.2` = 3/10.
- Speed is fine for interactive use (release build):

  | Work | Time |
  |---|---|
  | `171!` as a rational | 26 µs |
  | `10000!` as a rational (118,459 bits) | 6.7 ms |
  | π / √2 / *e* / sin 1 / ln 3 to 1000 digits | 0.7 / 0.02 / 0.3 / 1.5 / 4.1 ms |

- The computed-real core (`Computable`) has the right low-level API: `approx(p)` returns an
  integer within 1 of *x*·2<sup>−*p*</sup>, with a per-node cache. That is what correct
  rounding (§3.2.1) and digit-bounded decisions (§3.1.3) need.

### 2.2 What does not fit

| Problem | Effect on the spec |
|---|---|
| The high-level type `Real` keeps its constant (`Class`) private. Its kinds differ from §3.1.2 (it has `log10`, `sin(rπ)`, `tan(rπ)`, and `√` of rationals: `√(9/2)` is `3√(1/2)`). `8^(2/3)` is not exact. | The form display (§3.2.1) and the exactness table (§3.1.1) cannot be built on `Real` without forking it |
| `PartialEq` on `Real` means "provably equal"; `Computable::compare_to` **panics** when the values are equal | Decisions (§3.1.3) must be written by us, on `approx` |
| Dividing by a computed real that equals 0 **hangs** (`1 / (√2 + √3 − √(5 + 2√6))` did not finish in 20 s) | Every operation that can fail on zero needs a digit-bounded zero check first; the engine cannot be trusted to stop |
| Evaluation is **recursive**. A chain of 100,000 additions overflowed the stack; 10,000 took 0.58 s | Breaks G5. The architecture already requires an explicit work stack |
| Nesting `sin` 256 deep took 0.32 s; 400 deep did not finish in 60 s | Breaks G5 ("no hang"). A recursive user function can build such values (`max_depth` 256) |

### 2.3 Recommendation

**Write our own `number/` module**, as architecture.md already allows:

- **Rationals:** `num-bigint` + `num-rational` (MIT / Apache-2.0; the same `num` that `realistic`
  uses). Size checks before each operation (§3.1). Replaced by `dashu-int` + `dashu-ratio`
  (MIT / Apache-2.0) on 2026-12-23, for their faster GCD: see [performance.md](../performance.md).
- **Forms and exactness rules:** our own code, written directly from §3.1.1–§3.1.2.
- **Computed reals:** port the approximation algorithms from `realistic`'s `Computable` (itself a
  port of Boehm's `CR`), and change two things: evaluate with an explicit work stack instead of
  recursion, and count work against the limits of §3.1 (decision 0008). `realistic` is
  Apache-2.0, so the port keeps its copyright and license notice and states what was
  changed. The project is MIT OR Apache-2.0, which is compatible.

  *Outcome (stage 3):* nothing was ported. The top-down request design needs a few more bits at
  every level, so deep values became very slow (`sin` nested 10,000 deep: 354 s). Stage 3 uses
  ball arithmetic instead, with its own fixed-point kernels for π, ln 2, exp, ln, sin/cos and
  atan; see the stage 3 row of the progress table.
- Keep `realistic` as a **test oracle**: a dev-dependency whose results the property tests
  compare against for values where both should agree.

The alternative, depending on `realistic` and wrapping it, was rejected: the private `Class`, the
hangs and the stack overflows would all need upstream changes.

## 3. Stages

Each stage lists its spec sections, what it delivers, and when it is done. Sizes are relative
(S, M, L, XL), not time estimates.

### Stage 0 — Project skeleton and test harness (S)

- Workspace layout from architecture.md §1: the library crate `rustcalc3-core` and the binary
  crate `rustcalc3`, with the module folders as listed, empty.
- `Cargo.toml`: `rust-version`, edition 2024, lints from architecture.md §5,
  `#![forbid(unsafe_code)]`.
- CI (GitHub Actions): fmt, clippy, test.
- **Transcript runner** (testing.md §1): reads every transcript straight from `docs/spec/*.md`
  (one copy), runs each in a new session, compares output exactly. Handles `... ` continuation
  lines (blocks), stderr notes, and `:set` lines.
- **Pending list** `crates/rustcalc3-core/tests/spec/pending.txt`: every transcript ID, each tagged with the stage that
  will make it pass (§4).
- `Session::execute` exists and returns a "not implemented" diagnostic.

**Done when:** CI is green, the runner finds every transcript, and every transcript is pending.

### Stage 1 — Lexer (M)

- Spec: §2.1, §2.2 (all), §7.3.3, §7.4; unit and prefix tables from §7.2 (needed to classify
  words); keywords and target words.
- Span type with char positions (§2.1).
- Number literals: decimal with `_` and exponents, `0x`/`0o`/`0b`, `R'digits`, malformed runs.
- Word classification in the order of §2.2.4, including the `min` rule and case rules.
- **The unit ambiguity test** (§7.2.3): every prefix × unit pair resolves to one unit, and no
  unit word clashes with another builtin word.
- Multi-line input: detection of an open `{` (`Session::is_incomplete`, architecture.md §3).

**Done when:** lexer unit tests cover every table in §2.2; the ambiguity test passes; a
no-panic property test runs on random Unicode.

### Stage 2 — Parser and echo (L)

- Spec: §2.3–§2.7, §7.3.1–§7.3.2, §7.5.4, §7.7 (grammar only), §7.9 (where °C may appear).
- Pratt parser with the 9 levels of §2.3.1; paren-less application; bare calls; juxtaposition;
  quantity literals; `to` targets; statements; `where` clauses and blocks with all their parse
  errors (§2.5.2); commands (§2.5.1).
- Depth limit without stack overflow (§2.6).
- Renderer with roles (§2.7), including unit-style echo and the `2^3 × m` exception.
- Parse-time errors of §6.1, with spans.

**Done when:** every precedence table row parses as stated; the round-trip property
(`parse(render(s))`, §2.7) holds on random trees; every echo in the spec matches when the
expected value is ignored.

### Stage 3 — Number engine (XL)

- Spec: §3.1 (all), §3.2.1–§3.2.2, §4 (numeric definitions), decision 0003.
- `number/rational.rs`: exact rationals, size limit checked first.
- `number/form.rs`: the recognised constants and every row of §3.1.1.
- `number/real.rs`: computed reals, iterative, with caching and the work limits of §3.1
  (decision 0008). Built with ball arithmetic (§2.3, outcome).
- `number/decide.rs`: comparisons, truth, rounding functions, integer checks, domain checks, all
  bounded by `compare_digits`; tolerant marking and strict errors (§3.1.3).
- `number/format.rs`: result format, forms, fraction display, literal format.
- Builtin numeric functions (§4.2.2–§4.2.5) on numbers.

**Done when:** the §3.1 and §3.2 tables pass as unit tests; digits for each function match
reference fixtures to 1000 digits (testing.md §2); `realistic` agrees as an oracle on random
values; values at the work limits of §3.1 (100,000 nodes, depth 10,000) neither overflow nor
hang, and one step past them gives *too complex*.

### Stage 4 — Evaluator and session (L)

- Spec: §3.3–§3.9, §4 (all, without units and bases), §6.1–§6.2 (evaluation errors and traces).
- Tree-walking evaluator (explicit stack or bounded recursion within `max_depth`), name
  resolution with parameters, locals and session variables, late-bound functions, `$ans`,
  atomic statements (work on a copy, commit on success), lazy `if`/`and`/`or`, seeded RNG.
- Commands and settings (§3.9).
- Diagnostics with traces.

**Done when:** all transcripts in chapters 1–4 and §6 that do not use units or bases pass.

### Stage 5 — Units (XL)

- Spec: chapter 7.
- `units/table.rs`, `units/quantity.rs`, `units/display.rs`: dimensions, exact factors, merge
  rules of `written`, `best` with prefix choice and spelled-out names, `base`, superscripts,
  temperature conversions, angles, the rules of §7.6 for each builtin, `units` setting.
- Unit errors (§7.10).

**Done when:** all chapter 7 transcripts pass; a property test checks that every displayed
quantity reads back as the same value.

### Stage 6 — Number bases and bitwise functions (M)

- Spec: §3.2.3, §4.2.6, decision 0005.
- Base-*N* formatter (integers, fractions with correct rounding), the output base carried by
  values and its propagation rules, the `base` setting, bitwise functions.

**Done when:** all §3.2.3 and §4.2.6 transcripts pass; every base output reads back as the same
value.

### Stage 7 — CLI (L)

- Spec: chapter 5, §6.3–§6.4.
- Argument parsing, the three modes, RC file, history (multi-line entries), REPL with `... ` prompt,
  Ctrl-C/Ctrl-D, colour by role, error rendering with carets and display width, notes, exit codes.
- Process-level tests with `assert_cmd` (testing.md §4).

**Done when:** all chapter 5 and §6.3 examples pass, the pending list is empty, and the CLI tests
pass on Linux (macOS and Windows in CI if available).

### Stage 8 — Hardening and release check (M)

- `cargo fuzz` target on `Session::execute`; long proptest runs.
- Review every MUST in the spec against a test (testing.md §1).
- Performance smoke tests for the slow cases in §2.1.
- README for users; `--help` text (§5.6 requires the quoting advice).

**Done when:** fuzzing for a fixed time finds nothing; every MUST has a test; version 0.1.0 is
tagged.

### Order and overlap

Stages 0–4 are strictly in order. Stage 3 can start in parallel with stage 2 once stage 0 is
done, because the number engine does not depend on the parser. Stages 5 and 6 depend on 4. Stage
7 can start after stage 4 if a usable calculator without units is wanted sooner; it is placed
after 5 and 6 so that the REPL is built once against the final output formats.

## 4. Tracking progress

- `crates/rustcalc3-core/tests/spec/pending.txt` holds `<stage> <transcript id>` lines. A transcript id is
  `<file> §<section> #<n>` (testing.md §1), which does not change when lines move.
- A transcript is a whole fenced block, because its statements share a session. There are 23
  blocks with 160 statements in all.
- The runner reports, per stage: passing, pending, and failing-but-not-pending (a bug).
- A stage's last commit removes its lines from the pending list.

## 5. Dependencies to confirm at the start of each stage

These are proposals from architecture.md §4; each is confirmed (version, license, maintenance)
when its stage starts.

| Stage | Crates |
|---|---|
| 0 | `proptest`, `assert_cmd`, `predicates` (dev) |
| 1 | `unicode-ident` |
| 2 | `num-bigint`, `num-traits` |
| 3 | `num-rational`, `num-integer`; `realistic` (dev, oracle) |

`num-bigint` and `num-rational` were replaced by `dashu-int` and `dashu-ratio` on 2026-12-23.
| 4 | `rand`, `rand_chacha` |
| 7 | `clap`, `rustyline`, `directories`, `ctrlc`, `unicode-width`; dev: `assert_cmd`, `tempfile` |

## 6. Gaps found while planning

All six were settled on 2026-12-13.

| # | Gap | Outcome |
|---|---|---|
| G1 | No work limit for computed reals; deep nesting could run for minutes (G5) | Decision [0008](../decisions/0008-work-limit.md): node, depth and precision limits; *too complex* error; Ctrl-C in the REPL. Stage 3 must confirm the limits bound the slow cases |
| G2 | The project had no license; porting Apache-2.0 code needs one | MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`, `Cargo.toml`). No code was ported in the end (§2.3, outcome) |
| G3 | `best` near a prefix boundary (`999.9996 m`, *P* = 4) | Prefix chosen after rounding: `1 km` (§7.5.2) |
| G4 | History file format for multi-line statements | Internal and unspecified (§5.3.1); may be specified later |
| G5 | Transcript format for blocks | `... ` lines after a `> ` line are more input (testing.md §1) |
| G6 | testing.md showed a pre-0003 result | Fixed |

## 7. Not in this plan

- Features the spec reserves for later (§7.11, bitwise symbols, temperature differences).
- Packaging and distribution (crates.io, binaries, installers).
- Any time estimates.
