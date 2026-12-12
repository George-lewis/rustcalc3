# Architecture

This document describes the planned implementation. It is guidance, not normative. The spec in
`spec/` is normative.

## 1. Package layout

There is one Cargo package, `rustcalc3`. It has a library target (the core) and a binary target
(the CLI). The core MUST NOT depend on terminal, file system or line-editor crates. This rule is
enforced by module boundaries and checked in review. If the boundary is hard to keep, split into
a workspace (`rustcalc3-core`, `rustcalc3-cli`).

```
src/
  lib.rs              public API: Session, Outcome, Diagnostic, Config, re-exports
  syntax/
    mod.rs
    span.rs           Span { start, end } (byte offsets) + char/column conversion
    token.rs          Token, TokenKind
    lexer.rs          &str → Vec<Token>; context-free (§2.2)
    command.rs        `:` command line parsing (§2.5.1)
    ast.rs            Stmt, Expr, CallStyle, MulStyle; every node carries a Span
    parser.rs         recursive descent / Pratt (§2.3–2.5), depth-limited
    render.rs         AST → Vec<Segment { role, text }> (§2.7)
  builtins/
    mod.rs            one static table: names, kind, arity, level, impl fn
    functions.rs      fact, randf, randi, … (domain checks)
  eval/
    mod.rs            tree-walking evaluator
    env.rs            Variables (BTreeMap<String, f64>), Functions (BTreeMap<String, Rc<FuncDef>>)
    scope.rs          parameter frame + session-variable lookup (§3.6.3)
  number.rs           result format and literal format (§3.2)
  diag.rs             Diagnostic, Kind, Hint, Frame
  main.rs             CLI entry point
  cli/
    args.rs           clap definitions (§5.1–5.2)
    repl.rs           line-editor loop, Ctrl-C/Ctrl-D, history (§5.3)
    script.rs         script and one-shot modes (§5.4, §5.6)
    rc.rs             RC file discovery and silent run (§5.5)
    paths.rs          XDG and platform paths (§5.9)
    style.rs          role → colour; NO_COLOR, tty checks (§5.7)
    report.rs         Diagnostic → text with carets (§6.3)
tests/
  spec/*.txt          transcript conformance tests (see testing.md)
  spec_runner.rs
  cli.rs              process-level tests (exit codes, files, env)
```

## 2. Pipeline

```
line ─▶ lexer ─▶ tokens ─▶ parser ─▶ Stmt (AST, spans) ─▶ Session::execute ─▶ Outcome | Diagnostic
                                                            │
                                                            ├─ evaluator (Expr → f64, with Env + call stack)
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
  enforces `max_depth` and gives the trace for diagnostics. Native stack use is bounded:
  - parse depth ≤ 256 limits recursion inside one expression;
  - `max_depth` limits nesting of user calls.

  Their product must fit in the stack. The CLI runs the session on a thread with an explicit
  stack size (for example 64 MiB) that is sized for the limits. A test checks the worst case.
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
    pub precision: u8,      // 1..=17, default 10
    pub max_depth: u32,     // default 256
    pub seed: Option<u64>,
}

impl Session {
    pub fn new(config: Config) -> Self;
    pub fn execute(&mut self, line: &str) -> Result<Outcome, Diagnostic>;
    pub fn variables(&self) -> impl Iterator<Item = (&str, f64)>;
    pub fn functions(&self) -> impl Iterator<Item = FunctionInfo<'_>>;
    pub fn format_value(&self, value: f64) -> String;     // result format, §3.2.1
}

pub enum Outcome {
    Empty,
    Value     { echo: Rendered, value: f64 },
    Assigned  { name: String, echo: Rendered, value: f64 },
    Defined   { signature: Rendered, body: Rendered },
    Variables (Vec<(String, f64)>),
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
| Line editing, history | `rustyline` | `reedline` is the alternative; choose when the REPL is built |
| Argument parsing | `clap` (derive) | |
| Platform directories | `directories` | gives XDG config and state dirs, and macOS/Windows equivalents |
| Colour | `anstream` + `anstyle` | handles `NO_COLOR` and terminal detection |
| Identifiers | `unicode-ident` | XID_Start / XID_Continue (§2.2.3) |
| Display width | `unicode-width` | caret alignment (§6.3) |
| RNG | `rand` + `rand_chacha` | seeded, reproducible |
| Tests | `proptest`, `assert_cmd`, `predicates` | |

Number formatting (§3.2) needs correct rounding to *P* significant digits. Rust's `format!("{:.*e}")`
rounds correctly. Write `number.rs` on top of it; do not add a crate for this.

The core's dependencies are `unicode-ident` and `rand` only.

## 5. Toolchain and quality gates

- Rust stable (currently 1.100), edition 2024. Set `rust-version` in `Cargo.toml`.
- `#![forbid(unsafe_code)]` in the core.
- CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and a
  short `cargo fuzz` or proptest no-panic run.
- Clippy lints: `pedantic` as warnings. `unwrap_used`, `expect_used` and `panic` are denied in the
  core, outside tests.
