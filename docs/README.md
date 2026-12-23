# rustcalc3 documentation

rustcalc3 is a command-line calculator. You type mathematical statements; it shows the result. It
has variables, user-defined functions, implicit multiplication, word and Unicode aliases for
operators, and a startup script.

These documents are the source of truth for how rustcalc3 behaves; the code follows them.

**Status: DRAFT.** Q1–Q23 are settled (see [decisions/](decisions/)).

## Contents

| Document | What it covers |
|---|---|
| [spec/01-overview.md](spec/01-overview.md) | Goals, non-goals, terms, how to read the spec |
| [spec/02-syntax.md](spec/02-syntax.md) | Lexical rules, grammar, precedence, implicit multiplication and application |
| [spec/03-semantics.md](spec/03-semantics.md) | Numbers, evaluation, variables, functions, scope, `$ans`, session state |
| [spec/04-builtins.md](spec/04-builtins.md) | Reference for operators, functions and constants |
| [spec/05-cli.md](spec/05-cli.md) | REPL, one-shot mode, script mode, RC file, history, output format, colour themes and the config file, exit codes |
| [spec/06-diagnostics.md](spec/06-diagnostics.md) | Error kinds and how errors are shown |
| [spec/07-units.md](spec/07-units.md) | Quantities, the unit table, conversion with `to`, temperature and angles |
| [design/architecture.md](design/architecture.md) | Crate layout, pipeline, core API, dependencies |
| [design/testing.md](design/testing.md) | How the spec becomes tests |
| [design/implementation-plan.md](design/implementation-plan.md) | Stages for building rustcalc3 from the spec, and the number-engine findings |
| [performance.md](performance.md) | Measured times for typical workloads, with the commits measured |
| [open-questions.md](open-questions.md) | Decisions still to make, each with a recommendation |
| [decisions/](decisions/) | Records of settled questions and the reasons for them |

## Process

1. **Spec first.** A change in behaviour starts as a change to `spec/`, in the same commit as the
   code or before it. If the code and the spec disagree, the code has the bug.
2. **Normative language.** MUST, MUST NOT, SHOULD and MAY have their RFC 2119 meanings.
3. **Examples are tests.** Each example in a transcript block (`> input`, then the expected output)
   is normative. The test suite runs it (see [design/testing.md](design/testing.md)).
4. **Decisions are recorded.** When an open question is settled, move its outcome into the spec
   text. Record the reasoning in `decisions/NNNN-title.md`: context, options, decision,
   consequences.
5. **Markers.** `(Q7)` in spec text means the behaviour depends on open question 7. The text
   describes the recommended option until the question is settled.

## License

rustcalc3 is licensed under either of [Apache License, Version 2.0](../LICENSE-APACHE) or
[MIT license](../LICENSE-MIT), at your option.
