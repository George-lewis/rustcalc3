# 0008 — A work limit for computed reals

- **Status:** accepted
- **Date:** 2026-12-13
- **Analysis:** [0008-work-limit-analysis.md](0008-work-limit-analysis.md)
- **Spec:** §3.1 (work limit), §5.3 (Ctrl-C), §6.1 (`too-complex`, `interrupted`)

## Context

Decisions and display were limited by digits, but not the work needed to produce the digits. A
check of the planned algorithms (implementation-plan.md §2.2) showed that `sin` nested 400 deep
did not finish in 60 s, which breaks G5 (no hangs).

## Decision

**Option D: limits on size and on working precision, counted in work, never time.**

| Limit | Initial value |
|---|---|
| nodes in a computed real (shared parts counted once) | 100,000 |
| nesting depth of a computed real | 10,000 |
| working precision of any single step | 262,144 bits |

- Passing a limit is a *too complex* error; the statement fails and nothing changes.
- The limits are fixed within a version (deterministic, G7) and are not settings. Later versions
  may raise them.
- In the REPL, Ctrl-C cancels a running statement (*interrupted*). This is an escape for the user,
  not part of the semantics.

## Consequences

- The number engine counts nodes and depth when it builds a computed real, and checks the
  precision of each step before computing it.
- The depth limit allows the chain in architecture.md (`$x = $x + √2` repeated 10,000 times).
- Stage 3 of the implementation plan must show that these limits bound the time of the slow
  cases. If a case is still slow within the limits (for example many re-evaluations at small
  precision), a limit on the number of evaluation steps is the next candidate, as a spec change.
