# Implementation plan

This document plans how rustcalc3 is built from the spec. It is guidance, not normative: the spec
in `spec/` is normative, and [architecture.md](architecture.md) and [testing.md](testing.md)
describe the target structure and the tests. Where this plan and the spec disagree, the spec wins
and this plan is corrected.

**Status:** draft, written 2026-12-13. Two decisions are needed before stage 3 starts (§2.3, §6).

## 1. Principles

1. **The spec examples are the acceptance tests.** Stage 0 builds the transcript runner first.
   Every later stage is "done" when a named set of spec examples passes.
2. **Every stage ends green.** `cargo fmt --check`, `cargo clippy -- -D warnings` and
   `cargo test` pass at the end of each stage, and the stage is one or more commits on `main`.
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
  uses). Size checks before each operation (§3.1).
- **Forms and exactness rules:** our own code, written directly from §3.1.1–§3.1.2.
- **Computed reals:** port the approximation algorithms from `realistic`'s `Computable` (itself a
  port of Boehm's `CR`), and change two things: evaluate with an explicit work stack instead of
  recursion, and count work against a limit (§6, G1). `realistic` is Apache-2.0, so the port
  keeps its copyright and license notice and states what was changed. This needs the project's
  own license to be chosen first (§6, G2).
- Keep `realistic` as a **test oracle**: a dev-dependency whose results the property tests
  compare against for values where both should agree.

The alternative, depending on `realistic` and wrapping it, was rejected: the private `Class`, the
hangs and the stack overflows would all need upstream changes.

## 3. Stages

Each stage lists its spec sections, what it delivers, and when it is done. Sizes are relative
(S, M, L, XL), not time estimates.

### Stage 0 — Project skeleton and test harness (S)

- Package layout from architecture.md §1: library + binary in one package, `src/` folders as
  listed, empty modules.
- `Cargo.toml`: `rust-version`, edition 2024, lints from architecture.md §5,
  `#![forbid(unsafe_code)]`.
- CI (GitHub Actions): fmt, clippy, test.
- **Transcript runner** (testing.md §1): extracts every transcript from `docs/spec/*.md`
  (generating `tests/spec/` from the Markdown, so there is one copy), runs each in a new session,
  compares output exactly. Handles `… ` continuation lines (blocks), stderr notes, and
  `:set` lines.
- **Pending list** `tests/spec/pending.txt`: every transcript ID, each tagged with the stage that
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
- `number/real.rs`: computed reals ported from `realistic` (§2.3), iterative, with caching and
  the work limit of §6 G1.
- `number/decide.rs`: comparisons, truth, rounding functions, integer checks, domain checks, all
  bounded by `compare_digits`; tolerant marking and strict errors (§3.1.3).
- `number/format.rs`: result format, forms, fraction display, literal format.
- Builtin numeric functions (§4.2.2–§4.2.5) on numbers.

**Done when:** the §3.1 and §3.2 tables pass as unit tests; digits for each function match
reference fixtures to 1000 digits (testing.md §2); `realistic` agrees as an oracle on random
values; chains of 100,000 operations and nesting 10,000 deep neither overflow nor hang.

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
- Argument parsing, the three modes, RC file, history (multi-line entries), REPL with `… ` prompt,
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

- `tests/spec/pending.txt` holds `<transcript id> <stage>` lines. A transcript id is the spec file
  and the line of its first `> `.
- The runner reports, per stage: passing, pending, and failing-but-not-pending (a bug).
- A stage's last commit removes its lines from the pending list.

## 5. Dependencies to confirm at the start of each stage

These are proposals from architecture.md §4; each is confirmed (version, license, maintenance)
when its stage starts.

| Stage | Crates |
|---|---|
| 0 | `proptest`, `assert_cmd`, `predicates` (dev) |
| 1 | `unicode-ident` |
| 3 | `num-bigint`, `num-rational`, `num-integer`, `num-traits`; `realistic` (dev, oracle) |
| 4 | `rand`, `rand_chacha` |
| 7 | `clap`, `rustyline` or `reedline`, `directories`, `anstream` + `anstyle`, `unicode-width` |

## 6. Gaps found while planning

These need a decision before the stage named. They are recorded in
[open-questions.md](../open-questions.md) when they become questions.

| # | Gap | Needed by | Proposal |
|---|---|---|---|
| G1 | **No work limit for computed reals.** The spec limits decisions by digits (§3.1.3) but not the work needed to get those digits. Deep nesting (`sin` 400 deep) can run for minutes, which breaks G5 | Stage 3 | Open question Q22 |
| G2 | **The project has no license.** Porting Apache-2.0 code needs one that is compatible, and the notice must be kept | Stage 3 | MIT OR Apache-2.0, the Rust convention; it is compatible with the port |
| G3 | **`best` near a prefix boundary.** `999.9996 m` with *P* = 4 rounds to `1000 m`; §7.5.2 should say whether to choose the prefix after rounding (`1 km`) | Stage 5 | Choose the prefix after rounding; add one sentence and an example to §7.5.2 |
| G4 | **History file format for multi-line statements** (§5.3.1) is not specified, and line editors store one line per entry | Stage 7 | Store a block as one entry with its newlines escaped; the format is internal and not part of the spec |
| G5 | **Transcript format for blocks.** testing.md shows only one-line inputs; the spec examples use `… ` lines | Stage 0 | Treat `… ` lines after a `> ` line as more input for the same statement; add this to testing.md |
| G6 | testing.md §1 still shows `2 pi` → `6.283185307`, from before decision 0003 | Stage 0 | Fix to `2π ≈ 6.283185307` (done with this plan) |

## 7. Not in this plan

- Features the spec reserves for later (§7.11, bitwise symbols, temperature differences).
- Packaging and distribution (crates.io, binaries, installers).
- Any time estimates.
