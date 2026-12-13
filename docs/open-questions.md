# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)), Q17
([0003](decisions/0003-number-representation.md)), Q18 ([0004](decisions/0004-units.md)), Q19
([0005](decisions/0005-number-bases.md)), Q20 ([0006](decisions/0006-local-bindings.md)) and Q21
([0007](decisions/0007-bitwise-functions.md)).

---

## Q22. A work limit for computed reals

### 22.1 The question

Decisions and display are limited by **digits** (`compare_digits`, *P*), so results are
deterministic (G7). But the **work** needed to produce those digits is not limited. Some values
take a very long time even at 10 digits:

- `sin` nested 256 deep took 0.32 s in a test of the planned algorithms, and 400 deep did not
  finish in 60 s (implementation-plan.md §2.2). A recursive user function can build such a value
  within `max_depth` 256.
- A chain of additions needs about 2 more bits of working precision per level, so 100,000 levels
  need about 200,000 bits for every leaf.

G5 says no input can make rustcalc3 hang. How should the work be limited, while staying
deterministic?

### 22.2 Options

- **A. Limit the size of a computed real.** Count the operations a computed real is built from
  (its nodes), and the depth of nesting. Past a limit (for example 100,000 nodes or depth 1,000),
  the operation that would create it is a *too complex* error. Simple and deterministic, but it
  does not bound the time exactly: a small value can still be slow.
- **B. Limit the working precision.** No node may be evaluated with more than a fixed number of
  bits (for example 64 × `compare_digits` × 3.33). If it would need more, the statement is a
  *too complex* error. Deterministic, and it bounds the work, because work grows with precision.
- **C. Limit by time** (for example 2 s per statement), with Ctrl-C as well. Bounds the wait
  exactly, but results then depend on the machine's speed, which breaks G7.
- **D. A + B**, with Ctrl-C in the REPL as an extra escape that is not part of the semantics.

### 22.3 Recommendation

**D.** Both limits are counted in units of work, never time, so they are deterministic. A setting
`max_work` is not needed at first; fixed limits can be made settings later. The new error kind is
`too-complex`, with the hint to simplify the expression. Ctrl-C cancels a running statement in the
REPL (the statement fails and the session is unchanged).
