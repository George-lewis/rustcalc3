# 0002 — Logical operations as functions

- **Status:** accepted
- **Date:** 2026-12-12

## Context

Decision 0001 added `if` and comparisons. Without logical operators, conditions can only be
combined by nesting `if` or by multiplying the comparison results (Q16).

## Options

- A. Lazy functions `and(a, b)`, `or(a, b)` and `not(a)`.
- B. Infix words `and` and `or`, and prefix `not`, at new precedence levels below the comparisons.
- C. Nothing.

## Decision

A. `and`, `or` and `not` are builtin functions (§4.2.1). They give 1 or 0. `and` and `or` do not
evaluate their second argument when the first one decides the result. Truth is defined as for
`if`: non-zero and not `NaN`.

## Consequences

- No new syntax and no new precedence levels. The grammar in §2.3 is unchanged.
- `and`, `or` and `not` become reserved builtin words, so they cannot be used as bare words for
  anything else.
- `not` works paren-less (`not $x`). `and` and `or` need parentheses, because they take two
  arguments.
