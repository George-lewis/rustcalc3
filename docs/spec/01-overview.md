# 1. Overview

## 1.1 Purpose

rustcalc3 is a calculator for the terminal. The user enters **statements**: expressions to
evaluate, variable assignments, function definitions and list commands. rustcalc3 evaluates them
in a **session** that remembers variables and functions until it ends.

```
> 2 + 3 × 4
[ 2 + 3 × 4 ] => 14
> $r = 2.5
[ $r = 2.5 ] => 2.5
> pi $r^2
[ π × $r² ] => 25π/4 ≈ 19.63495408
> #area $r = pi $r^2
[ #area($r) = π × $r² ]
> #area 3
[ #area(3) ] => 9π ≈ 28.27433388
```

## 1.2 Goals

- **G1 — Natural input.** Expressions are written the way people write maths: implicit
  multiplication (`2 pi`, `3(4)`), functions without parentheses (`sin pi`), word operators
  (`7 times 6`) and Unicode symbols (`×`, `÷`, `√`, `π`).
- **G2 — Predictable results.** The grammar has no ambiguity, and each rule is written down in
  this spec. The same input always parses the same way, whatever variables or functions are
  defined.
- **G3 — Clear echo.** Each result is shown with a canonical rendering of the input. The
  rendering makes implicit structure visible, so the user can see how the input was read.
- **G4 — Precise errors.** Each error names its cause and marks the exact span of the input (or
  of the function body) where it happened.
- **G5 — Robust.** No input, RC file or history file can make rustcalc3 panic, hang or overflow
  the stack.
- **G6 — Scriptable.** It is usable from a shell: one-shot evaluation, piped input, script files
  and exit codes.
- **G7 — Testable core.** The evaluation engine is a library with no terminal I/O. Its behaviour
  is deterministic, given a seeded random number generator.

## 1.3 Non-goals

- Symbolic algebra: variables as unknowns, simplifying or solving general formulas. Numbers are
  exact where possible, and some irrational values keep an exact form (§3.1), but there is no
  computer algebra.
- Vectors and matrices. (Physical units are supported: chapter 7, and complex numbers: §3.10.)
- A general programming language: no loops, strings or mutable state inside functions. The only
  control flow is the `if`, `and` and `or` functions (§4.2.1).
- Graphical or TUI interfaces beyond a line editor.

## 1.4 Terms

| Term | Meaning |
|---|---|
| **Session** | The state that persists between statements: variables, functions, settings and the random number generator. |
| **Statement** | One line of input (or several, for a block, §2.5.2): an expression, an assignment, a definition or a command. |
| **Expression** | A combination of values and operations that evaluates to one value: a number, possibly with a unit (§7.1). |
| **Builtin** | An operator, function or constant that rustcalc3 provides (§4). |
| **Variable** | A named value in the session. It is written with a `$` sigil: `$rate`. |
| **User function** | A named, parameterized body (an expression, with optional local bindings) in the session. It is written with a `#` sigil: `#area`. |
| **Echo** | The canonical rendering of an accepted statement that is printed with its result. |
| **Span** | A half-open range `[start, end)` of character positions in a source string. |
| **Diagnostic** | A structured error: kind, message, spans and call trace. |
| **RC file** | A script of statements that runs silently when the session starts. |

## 1.5 Spec layout

- §2 Syntax — what text is accepted, and the structure it parses to.
- §3 Semantics — what accepted statements mean, and how state changes.
- §4 Builtins — the reference table.
- §5 CLI — the program around the engine.
- §6 Diagnostics — every error and how it is shown.
- §7 Units — quantities, unit names, conversion with `to`.

All examples use the plain output style: no colour, default settings (§5.7). Results are
formatted as in §3.2.
