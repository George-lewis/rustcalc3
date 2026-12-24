# Architecture

This document describes the planned implementation. It is guidance, not normative. The spec in
`spec/` is normative.

## 1. Package layout

The repository is a Cargo **workspace** with two crates:

| Crate | Kind | Contents |
|---|---|---|
| `rustcalc3-core` (`rustcalc3_core` in code) | library | the whole engine: lexer, parser, numbers, units, evaluator, session, plain-text output. Reusable by other front ends |
| `rustcalc3` | binary | the CLI (chapter 5): arguments, REPL, scripts, RC file, history, colour. `cargo install rustcalc3` installs it |

The core MUST NOT depend on terminal, file-system or line-editor crates. Cargo enforces this: such
crates are only in the binary's dependencies. Shared settings (edition, `rust-version`, license,
lints) are in the workspace `Cargo.toml` and inherited by both crates.

```
Cargo.toml              workspace: members, [workspace.package], [workspace.lints]
crates/
  rustcalc3-core/
    src/
      lib.rs              public API: Session, Outcome, Diagnostic, Config, re-exports
      syntax/
        mod.rs
        token.rs          Token, TokenKind
        lexer.rs          &str → Vec<Token>; context-free (§2.2)
        command.rs        `:` command line parsing (§2.5.1)
        ast.rs            Stmt, Body { bindings, result, style: Where | Block }, Expr, CallStyle, MulStyle;
                          every node carries a Span
        parser.rs         recursive descent / Pratt (§2.3–2.5), depth-limited
        render.rs         AST → Vec<Segment { role, text }> (§2.7)
        highlight.rs      typed line → coloured pieces and the matching bracket (§5.3)
      builtins/
        mod.rs            one static table: names, kind, arity, level, impl fn
        functions.rs      fact, randf, randi, … (domain checks)
      eval/
        mod.rs            tree-walking evaluator
        env.rs            Variables (BTreeMap<String, Quantity>), Functions (BTreeMap<String, Rc<FuncDef>>)
        scope.rs          parameter + local frame, then session-variable lookup (§3.6.3, §3.6.5)
      units/
        table.rs          the unit and prefix tables (§7.2), with the build-time ambiguity test
        quantity.rs       Quantity = Number + dimension + display unit + output base; arithmetic rules (§7.5, §3.2.3)
        display.rs        written / best / base display and unit formatting (§7.5.2–7.5.3)
      number/
        mod.rs            Number: opaque value type (§3.1) + the "approximately decided" mark
        rational.rs       exact rationals, with the size limit checked before each operation
        form.rs           rational × recognised constant (§3.1.2); the exactness rules (§3.1.1)
        real.rs           computed reals: digits on demand
        decide.rs         comparisons and other decisions, compare_digits, tolerant/strict (§3.1.3)
        format.rs         result format, forms, fraction display, literal format (§3.2)
      diag.rs             Diagnostic, Kind, Frame; Span { start, end } in char positions (§2.1)
      text.rs             plain-text output of outcomes and diagnostics (§5.6, §6.3); used by the CLI and the transcript tests
    tests/
      spec_transcripts.rs transcript conformance tests, read from docs/spec (see testing.md)
      spec/pending.txt    transcripts that a later stage will make pass
      spec_tables.rs      code tables checked against spec tables
  rustcalc3/
    src/
      main.rs             CLI entry point
      cli/
        args.rs           clap definitions (§5.1–5.2)
        repl.rs           line-editor loop, Ctrl-C/Ctrl-D, history, styled prompt, colours while typing (§5.3)
        script.rs         script and one-shot modes, and :load (§5.4, §5.6, §5.11)
        commands.rs       program commands that the session passes on: :help, :examples, :quit, :load (§3.9)
        help.rs           the :help and :examples texts; their examples run in a new session
        rc.rs             RC file discovery and silent run (§5.5)
        paths.rs          XDG and platform paths (§5.9)
        style.rs          role → colour; NO_COLOR, tty checks (§5.7)
        config.rs         the config file and --init-config (§5.10)
        prompt.rs         prompt templates (§5.10.1)
        theme.rs          themes; built-in themes in themes/*.toml (§5.10)
        report.rs         colour for diagnostics; the text itself comes from rustcalc3_core::text (§6.3)
    tests/
      cli.rs              process-level tests (exit codes, files, env)
```

## 2. Pipeline

```
line ─▶ lexer ─▶ tokens ─▶ parser ─▶ Stmt (AST, spans) ─▶ Session::execute ─▶ Outcome | Diagnostic
                                                            │
                                                            ├─ evaluator (Expr → Quantity, with Env + call stack)
                                                            └─ render (Stmt → Segments) for the echo
```

- **Lexer.** It is context-free and classifies words from the builtin table (§2.2.4). It never
  looks at the session.
- **Parser.** Recursive descent for statements. Precedence climbing for the expression levels in
  §2.3.1. Juxtaposition and paren-less application are explicit grammar rules; no tokens are
  inserted. Builtin arity is checked here. A depth counter enforces §2.6.
- **AST.** It records *how* things were written where rendering or round-trip tests need it:
  `CallStyle::{Parens, ParenLess, Bare}`, `MulStyle::{Explicit, Implicit}`,
  `Expr::Group` for parentheses the user wrote. The evaluator ignores these.
- **Evaluator.** A recursive tree walk over the AST. A `CallStack` of frames (function, call span)
  enforces `limits.call_depth` and gives the trace for diagnostics. Native stack use is bounded:
  - parse depth ≤ 256 limits recursion inside one expression;
  - `limits.call_depth` limits nesting of user calls.

  The worst case must fit in the stack. Measured, the deepest statement needs about 0.75 MiB
  in optimized builds and 5.9 MiB in unoptimized ones; user calls and computed reals do not
  add to it. `Session::new` runs statements on a thread of its own with a 64 MiB stack.
  `Session::on_this_thread` runs them on the caller's thread, which must have
  `Session::STACK_NEEDED` (2 MiB optimized, 16 MiB unoptimized). The CLI uses it when the
  main thread's stack limit (`ulimit -s`, normally 8 MiB) allows: that saves about 0.2 ms at
  start and a thread round trip per statement. Tests check the worst case on both.
- **Function storage.** Each `FuncDef { params, body: Expr, source: String }` is stored in an
  `Rc`. A call clones the `Rc` before it evaluates. Then a function that redefines something
  during the statement cannot invalidate the body being evaluated. (No such statement exists
  today, but the rule is cheap to keep.)
- **Atomicity (§3.3).** `execute` computes the result first and changes the env only on success.
  No rollback is needed.

## 3. Core API (draft)

```rust
pub struct Session { /* env, config, rng */ }

pub struct Config {
    pub precision: u16,         // display digits, 1..=1000, default 10
    pub display: Display,       // Decimal | Fraction
    pub base: u8,               // default output base, 2..=36, default 10
    pub units: UnitDisplay,     // Written | Best | Base
    pub compare: Compare,       // Tolerant | Strict
    pub compare_digits: u32,    // default 100
    pub limits: Limits,         // limits.exact_digits (19_728), call_depth (256), …
    pub seed: Option<u64>,
}

impl Session {
    pub fn new(config: Config) -> Self;
    pub fn execute(&mut self, statement: &str) -> Result<Outcome, Diagnostic>; // may hold newlines (a block)
    pub fn is_incomplete(input: &str) -> bool;  // true while a `{` is open: the CLI reads another line (§2.1)
    pub fn variables(&self) -> impl Iterator<Item = (&str, &Quantity)>;
    pub fn functions(&self) -> impl Iterator<Item = FunctionInfo<'_>>;
    pub fn format_value(&self, value: &Quantity) -> String; // result format, §3.2.1, §7.5
}

pub enum Outcome {
    Empty,
    Value     { echo: Rendered, value: Quantity, note: Option<String> },
    Assigned  { name: String, echo: Rendered, value: Quantity, note: Option<String> },
    Defined   { signature: Rendered, body: Rendered },
    Variables (Vec<(String, Quantity)>),
    Functions (Vec<(Rendered, Rendered)>),
    Message   (String),        // command output: "Removed $a", "precision = 4", …
    Quit,                      // :quit — the caller decides what that means
}

pub struct Rendered(pub Vec<Segment>);                    // plain text: concatenate .text
pub struct Segment { pub role: Role, pub text: String }

pub struct Diagnostic {
    pub kind: Kind,
    pub message: String,
    pub primary: Located,          // source id + span
    pub hints: Vec<String>,
    pub trace: Vec<Frame>,         // innermost first
}
```

The RNG is behind a small trait. Tests use a seeded generator, so random results can be compared
exactly.

## 4. Dependencies (proposed)

| Need | Crate | Notes |
|---|---|---|
| Line editing, history | `rustyline` | chosen in stage 7: its history file keeps a multi-line entry whole |
| Ctrl-C while evaluating | `ctrlc` | sets the session's interrupt flag (§5.3) |
| Argument parsing | `clap` (derive) | |
| Platform directories | `directories` | gives XDG config and state dirs, and macOS/Windows equivalents |
| Colour | none: ANSI codes in `style.rs` and `theme.rs` | the §5.7 rules (`NO_COLOR`, a terminal check per stream) are a few lines; theme styles are turned into escape codes by hand |
| Config file and themes | `toml` (parsing only, no `display`) | reads `config.toml` and theme files into a table (§5.10); no derive, so unknown keys can be reported as warnings |
| Local time in prompts | `jiff` | `{time}` and `{date}` (§5.10.1): the system time zone and `strftime` formats; tests use a fixed time |
| Identifiers | `unicode-ident` | XID_Start / XID_Continue (§2.2.3) |
| Display width | `unicode-width` | caret alignment (§6.3), the width of `{ans}` (§5.10.1) |
| RNG | `rand` + `rand_chacha` | seeded, reproducible |
| Tests | `proptest`, `assert_cmd`, `predicates` | |

### Numbers (decision 0003)

`Number` is opaque everywhere outside `number/`. The model is exact rationals + recognised forms +
computed reals, following Boehm, *Towards an API for the Real Numbers* (PLDI 2020), and Android's
open-source `CR` / `UnifiedReal` implementation.

| Option | Notes |
|---|---|
| `realistic` | Implements Boehm's API in Rust (rational + computable reals). 0.x, Apache-2.0. **Checked 2026-12-13 and not used directly** (private form class, hangs on division by a computed zero, stack overflow on long chains): see [implementation-plan.md](implementation-plan.md) §2. Its `Computable` algorithms are the basis for the port, and the crate is a test oracle |
| **Own implementation** (chosen) | Built on `dashu-int` + `dashu-ratio` (MIT / Apache-2.0; `num-bigint` + `num-rational` until 2026-12-23, see [performance.md](../performance.md)), porting the algorithms from Android's CR / UnifiedReal Java code (check its license before porting). More work, but full control over the rules in §3.1. |

Whichever is used:

- **Rationals:** before each operation, estimate the result size from the operand sizes, and
  refuse past `limits.exact_digits` (§3.1).
- **Computed reals:** evaluate with an explicit work stack, not native recursion, so that long
  chains (`$x = $x + √2` repeated 10,000 times) cannot overflow the stack. Cache the best
  approximation computed so far for each node.
- **Decisions:** all digit limits are counted in digits, never in time (G7).
- **Formatting:** correct rounding to *P* digits comes from the real-number engine itself, not
  from `f64` formatting.

The core's dependencies are `unicode-ident`, `rand`, and the number engine above.

## 5. Toolchain and quality gates

- Rust stable (currently 1.100), edition 2024. `rust-version` is set in the workspace `Cargo.toml`.
- `unsafe_code` is forbidden in both crates (workspace lint).
- CI runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, and a short `cargo fuzz` or proptest no-panic run.
- Clippy lints: `pedantic` as warnings. `unwrap_used`, `expect_used` and `panic` are denied in the
  core, outside tests.
