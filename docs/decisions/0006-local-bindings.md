# 0006 — Local bindings: `where` clauses and blocks

- **Status:** accepted
- **Date:** 2026-12-13
- **Analysis:** [0006-local-bindings-analysis.md](0006-local-bindings-analysis.md)
- **Spec:** §2.1, §2.5.2, §2.7, §3.6.5, §5.3, §5.4, §6.1

## Context

A function body was one expression. That forces repeated subexpressions, makes long formulas hard
to read, and gives no way to use one random draw twice. Full statement blocks (option D) raise
many questions: writing session variables, reassignment, loops, multi-line input. Exploring them
showed that a limited form of blocks (D-lite) means exactly the same as a `where` clause (B): a
list of immutable bindings followed by one result.

## Decision

**Both B and D-lite**, as two spellings of one construct:

```
#hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2

#range $v $th = {
    $vx = $v cos $th
    $vy = $v sin $th
    $t  = 2 $vy / (9.81 m/s²)
    $vx × $t
}
```

| | Decision |
|---|---|
| Where allowed | As the whole body of a statement only: function body, right side of an assignment, expression statement. Not inside expressions |
| Combining | One form per statement: no `{ … } where …`, no `where` inside a binding or block |
| Locals | Bound once, immutable, hide session variables, cannot repeat a parameter name or be `$ans`, cannot be used before their binding. Never stored, never set `$ans` |
| Evaluation | All bindings in order, each once, before the result |
| Result | A block's last item MUST be an expression |
| Control flow | None added: no loops, no reassignment, no `return` |
| Multi-line | Only inside an unclosed `{`; newline separates items. REPL prompt `… `; one history entry per statement; script errors report the physical line |
| Line continuation | No `\` continuation. Blocks are the only multi-line construct |
| Echo | One line: `{ a; b; result }` and `… where $a = …, $b = …` |

## Consequences

- `where` is a keyword; `{`, `}` and `;` become tokens.
- "One line = one statement" now has one exception, blocks. The REPL, scripts, the RC file, history
  and one-shot mode each have a rule for it (§2.1, §5).
- Functions stay pure and statements stay atomic. The non-goal "no loops or mutable state" (§1.3)
  is unchanged.
- Four new parse errors: *unclosed block*, *block needs a result*, *duplicate binding*, *used
  before bound*.
- Fuller blocks (reassignment, loops, writing session variables) would need a new decision.
