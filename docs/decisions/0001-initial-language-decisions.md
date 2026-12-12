# 0001 — Initial language and CLI decisions

- **Status:** accepted
- **Date:** 2026-12-12

## Context

The first draft of the spec left 15 questions open. This record settles all of them in one
review. The spec text has been updated to match.

## Decisions

| # | Question | Decision | Reason |
|---|---|---|---|
| Q1 | What can a function body see? | Its parameters, then session variables at call time. It does not see the caller's parameters. | A function's result depends only on its arguments and global state. Errors are easy to explain. A parameter name cannot capture a global by accident. |
| Q2 | Identifier characters | Unicode XID (UAX #31) plus `_` | A standard, well-defined rule that keeps lexing context-free, and allows names like `$ΔT`. |
| Q3 | How tightly juxtaposition binds | The same as `×`, left-associative | One rule. The echo with an explicit `×` reads back the same way, with no added parentheses. |
| Q4 | Conditionals | Add a lazy `if(c, a, b)` and non-chaining comparisons `< ≤ > ≥ == ≠` at a new level 8 | Without them, recursion cannot end. Lazy evaluation lets base cases avoid errors. |
| Q5 | Non-finite results | ~~`inf` and `NaN` are values~~ **Superseded by [0003](0003-number-representation.md):** there are no `inf` or `NaN`; such operations are domain errors | — |
| Q6 | Default display | 10 significant digits, trailing zeros removed, scientific outside [1e-6, 1e15) | Readable for everyday values without hiding small ones. (extended by [0003](0003-number-representation.md): `≈` marker, exact forms, fraction display) |
| Q7 | `$ans` | Set by expressions and variable assignments. Read-only | `$ans` always means "the last result". |
| Q8 | Angle unit | Radians only | No hidden state that changes the meaning of the same input. |
| Q9 | Digit separators | `_` between digits | Long literals are easier to read. |
| Q10 | `**` | An alias for `^` | Familiar to programmers, and it cannot be ambiguous. |
| Q11 | Commands | A `:` namespace: `:help :quit :vars :funcs :unset :clear :set` | Keeps session management apart from calculation. Allows removing variables and functions. |
| Q12 | Builtin set | Core set plus inverse and hyperbolic trig, `exp`/`ln`/`log`/`log2`, rounding and sign, `cbrt`, `hypot`, `atan2`, and `φ` | Each one is cheap and none of the names conflict. |
| Q13 | `max` / `min` | Variadic, one argument or more | Natural to use. `max 3` is valid as a side effect. |
| Q14 | Default RC file | Never created automatically. `--init-rc` writes a template | Running the program has no surprise side effects on the file system. |
| Q15 | Case of builtin names | Case-insensitive. User names stay case-sensitive (extended by [0004](0004-units.md): unit symbols are case-sensitive) | Forgiving input. User names keep exact identity. |

## Consequences

- New spec content: comparisons and `if` (§2.3, §4.1, §4.2.1), `**` and `_` (§2.2), commands
  (§2.5.1, §3.9), `--init-rc` (§5.2), the expanded builtin tables (§4.2), and the
  `unknown-command` and `invalid-argument` error kinds (§6.1).
- `5!=120` lexes as `5 ≠ 120` (longest match). This is documented in §2.2.5.
- Logical operators were decided separately in [0002](0002-logical-functions.md).
