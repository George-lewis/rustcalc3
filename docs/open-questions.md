# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)) and Q17
([0003](decisions/0003-number-representation.md)).

---

## Q18. Physical units

### 18.1 The question

Should values carry physical units, so that `5 km/h × 3 h` gives `15 km`, and `60 mph to km/h`
converts? And if so, what model, which units, and what syntax?

Today every value is a plain number (§3.1). Units would change how values are represented and
displayed, and would add new error kinds and a large builtin table. They also touch Q3
(juxtaposition), Q8 (angles) and Q15 (case of builtin names). Numbers are exact (decision 0003).

### 18.2 Background

A unit system has five parts:

1. **Dimensions.** A dimension is a vector of integer powers over base dimensions. SI has seven:
   length, mass, time, electric current, temperature, amount of substance, luminous intensity.
   Speed is length¹·time⁻¹. A quantity with all powers zero is **dimensionless**.
2. **Units.** A unit is a dimension plus a **scale factor** to the base unit: `km` is
   length¹ × 1000, `h` is time¹ × 3600, and `N` is mass¹·length¹·time⁻² × 1. Many factors are
   **exact by definition** (1 in = 0.0254 m, 1 lb = 0.45359237 kg, 1 mi = 1609.344 m).
3. **Arithmetic rules.** `×` and `÷` add or subtract dimension powers. `+`, `-`, comparisons,
   `max` and `min` need equal dimensions. `^` needs a dimensionless exponent. `sqrt` halves the
   powers, so they must be even. `sin`, `ln`, `exp` and similar functions need dimensionless
   input.
4. **Conversion and display.** Values with the same dimension can be converted. Something has to
   decide which unit a result is *shown* in.
5. **Special cases.**
   - **Temperatures in °C and °F** have an offset, not only a factor (0 °C = 273.15 K). Adding or
     multiplying them is ambiguous: is it a temperature, or a temperature difference?
   - **Angles.** In SI the radian is dimensionless (= 1), so `deg` is just the factor π/180.
   - **Logarithmic units** (dB) and **currencies** (rates change daily) do not fit the model.

### 18.3 Options

**A. No units** *(the current spec)*. A calculator for plain numbers. Unit conversion is done by
hand or with user functions (`#mi2km $x = $x × 1.609344`).

**B. Units as values** *(recommended)*.
Unit names become a fourth kind of builtin word, next to operators, functions and constants
(§2.2.4). Each unit evaluates to a quantity of 1 of that unit. **The existing grammar then
handles all of the notation:**

| Input | Parses as (existing rules) |
|---|---|
| `5 km` | `5 × km` (juxtaposition, §2.4.1) |
| `5 km/h` | `(5 × km) ÷ h` (same level, left to right, Q3) |
| `9.81 m/s^2` | `(9.81 × m) ÷ (s^2)` (`^` binds tighter) |
| `3 N/m × 0.5 m` | `((3 × N) ÷ m) × (0.5 × m)` |
| `sin(30 deg)` | `sin(30 × deg)`, where `deg` = π/180 |
| `$d / 2 h` | `($d ÷ 2) × h` ⚠ — must be written `$d / (2 h)` |

The only new syntax is a conversion operator, `expr to unit_expr`, at a new loosest level.
A variable can hold `5 km`, and user functions work on quantities without any change.

**C. Units as literal suffixes.**
Units can only follow a number literal (`5km`, `3 N*m^-1`). The unit list after a number is
parsed by its own small grammar. That keeps units out of the general word namespace. But
`$d / h` cannot be written (it has to be `$d / 1h`), the unit grammar copies part of the
expression grammar, and the case and namespace questions come back for the suffix grammar
anyway.

**D. Conversion functions only.**
No dimension tracking: just `km2mi(x)`-style builtins, or user functions in the RC file. Cheap,
but there is no checking (`1 m + 1 s` is silently 2), and a function is needed for each pair of
units.

### 18.4 Practical effects (option B)

```
> 5 km/h × 3 h
[ 5 km/h × 3 h ] => 15 km
> 60 mph to km/h
[ 60 mph to km/h ] => 96.56064 km/h
> 1 mi to ft
[ 1 mi to ft ] => 5280 ft                 (exact: 1 mi = 1609.344 m by definition)
> 2 h + 30 min
[ 2 h + 30 min ] => 2.5 h
> 1 m + 1 s
error: cannot add length and time
  1 m + 1 s
  ^^^^^^^^^
> sin(30 deg)
[ sin(30 deg) ] => 0.5
> sin(10 m)
error: sin needs a dimensionless argument, got length
> #ke $m $v = $m $v^2 / 2
[ #ke($m, $v) = $m × $v^2 ÷ 2 ]
> #ke(1200 kg, 100 km/h) to kJ
[ #ke(1200 kg, 100 km/h) to kJ ] => 462.962963 kJ
```

(The echo here uses the unit rendering of sub-decision U10.)

### 18.5 Sub-decisions (only if B or C is chosen)

- **U1 — which units.** Recommended for v1:
  - SI base units (`m g s A K mol cd`; `kg` is the mass base);
  - the SI named derived units: `rad sr Hz N Pa J W C V F Ω S Wb T H lm lx Bq Gy Sv kat`
    (°C is covered by U5);
  - SI prefixes from quecto to quetta, allowed only on units marked as prefixable;
  - common non-SI units: `min h d wk yr`, `L`, `t`, `deg`/`°`, `ha`, `bar`, `eV`, `Wh`;
  - US/imperial: `in ft yd mi`, `oz lb`, `gal qt pt floz`, `mph`, `psi`;
  - information: `bit B`, with SI and binary (`Ki Mi Gi`) prefixes. This needs an
    "information" base dimension.

  Not included: currencies, dB and other logarithmic units, user-defined units (U8).
- **U2 — names, case and clashes.** Unit symbols MUST be case-sensitive (`mA` ≠ `MA`,
  `Pa` ≠ `pa`). This is an exception to Q15. Clashes are settled by a fixed table, never by
  session state (G2):
  - `min` is the minute, unless it is followed by `(`, in which case it is the function call
    `min(…)`. This is a syntactic rule, like the one in §2.3;
  - an exact unit name wins over a prefix + unit split: `h` = hour (not hecto), `d` = day,
    `Pa` = pascal (not peta-year), `cd` = candela (not centi-day). A test MUST check every
    prefix × unit pair for ambiguity at build time;
  - `C` is the coulomb. Celsius is `°C` or `degC` (U5);
  - `e` stays the constant; `in` is the inch (so `in` cannot be the conversion keyword);
  - long names (`meter`, `metre`, `meters`, `hour`, `hours`, …) ignore case, like other builtin
    words.
- **U3 — conversion syntax.** Recommended: `to` and `->`, at a new level 9 (looser than
  comparisons). The right side MUST be a unit expression: units, `×`, `÷`, `^` with integer
  exponents, and an optional leading number (`to 100 km`). Also `to base` (SI base units).
  `in` is excluded because it is the inch.
- **U4 — display unit when no `to` is given.**
  - **(a) Keep the units the user wrote** *(recommended)*. `×` and `÷` combine the operands'
    units, and units of the same dimension merge into the left one (`km × m` → `km²`). `+` and
    `-` show the result in the left operand's unit (`2 h + 30 min` → `2.5 h`). No automatic
    prefix changes: `1500 m` stays `1500 m`. Predictable, and what you write is what you see.
  - (b) Always SI base units: `5 km/h` → `1.388888889 m/s`. Simple, but surprising.
  - (c) Search for the "best" derived unit (`kg·m/s²` → `N`). Friendly, but hard to make
    predictable. Can be added later as `to best`.
- **U5 — temperature.** Recommended for v1: only `K` is a normal unit. `°C` and `°F` are allowed
  **only** as the whole value in `to` conversions (`20 °C to °F` → `68 °F`); anywhere else they
  are an error. Full support for temperature differences (`ΔC`) can come later.
- **U6 — angles.** `rad` = 1 (dimensionless), `deg` = `°` = π/180, `grad`, and `turn` = 2π. This
  gives degrees with no hidden state, which is the "explicit conversion" option of Q8, without
  reopening Q8.
- **U7 — functions on quantities.** `abs`, `max`, `min`, `+`, `-` and comparisons keep or require
  the same dimension. `sqrt` and `cbrt` need powers divisible by 2 or 3. `^` needs a
  dimensionless exponent, and the resulting powers MUST be integers. Transcendental functions
  need dimensionless input. **Rounding functions** (`floor`, `round`, …) round the number *as
  shown in the display unit* (`round(2.567 km)` → `3 km`). This is the one place where the
  display unit affects a value. The alternative is to require dimensionless input.
- **U8 — user-defined units.** Recommended: not in v1, but reserve `:unit name = expr` (for
  example `:unit furlong = 201.168 m`) for later.
- **U9 — exactness.** Store scale factors as exact rationals where the definition is exact (all
  of U1). `deg` = π/180 is an exact form (§3.1.2). With exact numbers (decision 0003), conversions
  like `1 mi to ft` are exact.
- **U10 — echo rendering.** With plain §2.7 rules, `5 km/h` is shown as `[ 5 × km ÷ h ]`.
  Recommended: a number juxtaposed with a unit expression is rendered with a space
  (`5 km`), `÷` between units as `/` (`km/h`), and unit powers as superscripts or `^` (U11).
- **U11 — superscripts.** Accept `²` and `³` in input (`m²`) and show unit powers with
  superscripts? Recommended: accept both, and show `^2` in plain mode for ASCII-safe output.

### 18.6 Effort and technology

| Part | Work |
|---|---|
| Dimension type | a fixed-size array of 8 `i8` powers (7 SI + information), with add, subtract, scale and checks. Small. |
| Unit table | about 150 entries: symbol, long names, dimension, factor, prefixable flag. Generated from a data file at build time, with the ambiguity test from U2. Medium. |
| Quantity | `Number` (§3.1) + dimension + display unit. Every builtin needs dimension rules (U7). Medium. |
| Grammar and lexer | unit words, `to`/`->` level, `°`, `Ω`, superscripts. Small. |
| Formatting and echo | U4 and U10. Medium. This is where most of the subtle cases are. |
| Diagnostics | `dimension-mismatch`, `needs-dimensionless`, `invalid-conversion`, `temperature-context`. Small. |
| Spec and tests | a new chapter (§7 Units) and a large transcript set. Medium. |

Overall: **large**. About as much as everything else in the core together, possibly more. It can
be staged: v1 with SI, prefixes, time and angles; then imperial and information; then
temperature differences and user units.

Crates and data:

| Source | Use | Notes |
|---|---|---|
| `uom`, `dimensioned` | — | Units are checked when the program is compiled. They cannot handle units typed in at runtime, so they are not suitable. |
| SI Brochure (BIPM), NIST SP 811 | unit definitions and factors | Public reference data. The recommended source for the table. |
| Rink's `definitions.units` | reference only | GPL-3.0 (Rink's code is MPL-2.0). Do not embed it unless rustcalc3 is GPL. |
| Numbat's unit prelude | reference | MIT / Apache-2.0, so it can be consulted and adapted with attribution. |

A hand-written table is the right size for this project. No runtime units crate is needed.

### 18.7 How other projects handle it

| Project | Model | Notes |
|---|---|---|
| GNU `units` | huge unit database; "You have / You want" conversion | The reference for conversions. GPL. |
| Frink | units as values in a full language | Very large database. Exact rationals. |
| Rink (Rust) | units as values, `->` conversion, GNU-style database | Arbitrary-precision rationals. MPL-2.0 code, GPL-3.0 data. |
| Numbat (Rust) | dimensions as **static types**, with annotations and inference; user-defined units | A scientific language more than a calculator. MIT / Apache-2.0. |
| fend (Rust) | units as values, `to` conversion, rationals | Closest to option B with exact numbers. |
| Qalculate | units, prefixes, currencies, symbolic algebra | Very broad. |
| Windows and Android calculators | separate converter screens, not in expressions | Option D, really. |

### 18.8 Recommendation

**B, staged.** Units as values, with `to`/`->` conversion, display units as written (U4 a),
temperature limited to `to` conversions (U5), radians dimensionless with `deg`/`°` (U6), and no
user units in v1 (U8). With exact numbers (decision 0003), conversion factors are exact.

Reasons:

- The grammar already supports it. Juxtaposition at the `×` level (Q3) makes `5 km/h` and
  `9.81 m/s^2` parse correctly with no new rules.
- It catches real mistakes (`1 m + 1 s`), not only conversions.
- It solves degrees (Q8) without a mode setting.
- Costs: Q15 needs an exception for unit symbols, `min` gets a syntactic rule, and the echo and
  display rules grow. The feature is large, but it can be staged.

### 18.9 Spec changes if B is chosen

New chapter §7 (Units). Changes to §2.2.4 (fourth word class, case rule), §2.2.5 (`°`, `Ω`,
superscripts), §2.3 (level 9 `to`), §2.7 (U10), §3.1 (quantities), §3.2 (unit display), §4 (the
dimension rules for every builtin), §6 (new error kinds), and the architecture's value type.

---

## Q19. Number bases

### 19.1 The question

Should rustcalc3 read and write numbers in bases other than 10, such as hexadecimal or binary?

### 19.2 Options

**Input:**

- **A. Decimal only** *(the current spec)*.
- **B. The usual prefixes `0x`, `0o` and `0b`** *(recommended)*. `0xff`, `0o755`, `0b1010_0101`.
  Integers only. `_` separators allowed (Q9). Digits ignore case (`0xFF`); the prefix is
  lowercase.
- **C. Any base, with an explicit radix:** `16'ff`, `2'101`, `36'zz`, possibly with fractions
  (`2'0.1` = 0.5). General, but rarely needed. `'` is used for nothing else. Bases above 36
  need a digit alphabet beyond `0-9a-z`.

**Output:**

- **D. A conversion target** *(recommended if Q18 adds `to`)*: `255 to hex` → `0xff`, also
  `to bin`, `to oct` and `to dec`. Only the display changes; the value is the same.
- **E. A session setting** `:set base 16`. All results are then shown in that base. Convenient
  for programmers, but it is hidden state that changes what the same input displays.
- **F. Both D and E.**

### 19.3 Practical effects and rules

```
> 0xff + 1
[ 0xff + 1 ] => 256                (the echo keeps the literal as written; see below)
> 0b1010 × 3 to bin
[ 0b1010 × 3 to bin ] => 0b11110
> 0xff.8
error: malformed number `0xff.8`
> 0x1e5                            (hex digit e, not an exponent)
[ 0x1e5 ] => 485
```

Sub-decisions:

- **Echo of non-decimal literals.** Show them as written (`0xff`) *(recommended: the echo
  should not hide what was typed)*, or in decimal.
- **Non-integers in another base.** Error *(recommended)*, or show fraction digits (`0.1` in
  binary repeats forever, so it needs a digit limit).
- **Negative numbers.** `-0xff` is the prefix minus applied to 255. `-255 to hex` shows `-0xff`
  (sign and magnitude), not two's complement.
- **Large integers.** Numbers are exact (decision 0003), so `0xffffffffffffffff` and larger are
  stored exactly, up to the size limit.
- **Lexing.** `0x` must be checked before juxtaposition: `0xff` is one literal, not `0 × xff`.
  `0b` with no digits is a malformed number.
- **Related, not decided here: bitwise operators** (`&`, `|`, `xor`, `<<`, `>>`, `~`). Once
  hex and binary exist, programmers will want them. `and`/`or` are already the logical functions
  (Q16), so bitwise operations would need symbols or other names (`band`, `bor`, `bxor`,
  `shl`, `shr`). This could be a later question.

### 19.4 Effort, technology and comparisons

- **Effort: small.** A lexer rule, an output formatter for integers in base 2/8/16, a few error
  cases and transcripts. Big-integer crates (§3.1) already provide `to_str_radix`/`from_str_radix`.
- **Comparisons:**
  - C, Rust, Python and JavaScript use `0x`/`0o`/`0b` literals.
  - Python has `hex()`/`bin()`, which return strings.
  - GNU `bc` uses `ibase`/`obase` settings (option E). A common trap: after setting `ibase=16`,
    `obase=10` means 16.
  - fend uses `0xff` and `to hex`.
  - Qalculate uses `0x` and display settings.
  - Windows Calculator has a separate "Programmer" mode.

### 19.5 Recommendation

B + D: `0x`/`0o`/`0b` integer literals, shown as written in the echo, and `to hex`/`to oct`/
`to bin`/`to dec` for output (with the `to` operator from Q18; if Q18 is rejected, add `to` just
for this). Non-integers are an error. No base setting. Bitwise operators are a separate question.

---

## Q20. Function bodies with more than one step

### 20.1 The question

A function body is one expression (§3.6). Should a body be able to have several steps, such as
local helper values or several statements?

### 20.2 Why it comes up

- **Repeated subexpressions.** In `#hyp $a $b = sqrt($a^2 + $b^2) / ($a^2 + $b^2)`, the same
  value is written and computed twice.
- **Readability.** Long formulas are easier to read as named steps.
- **Randomness.** `randf(0, 1) + randf(0, 1)` makes two draws. There is no way to use *one* draw
  twice inside a function.
- **Long definitions** are hard to write on one line, especially in the RC file.

### 20.3 Options

**A. Single-expression bodies only** *(the current spec)*. Helper values become helper
functions with extra parameters (`#hyp2 $s = sqrt($s) / $s`, `#hyp $a $b = #hyp2($a^2 + $b^2)`).
This works today, but it is clumsy.

**B. A `where` clause** *(recommended)*. Local, immutable bindings at the end of a statement:

```
> #hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2
> #roll = $r + $r where $r = randi(1, 6)
> $area = pi $r^2 where $r = 2.5
```

- Several bindings are separated by commas and evaluated left to right. Each one can use the
  parameters and the bindings before it.
- Bindings hide session variables with the same name, like parameters do (§3.6.3), and disappear
  when the statement ends.
- `where` is only allowed at the top of a statement: in a function body, in the right side of an
  assignment, or in an expression statement. It cannot be nested.
- The language stays one line per statement, with no mutation.

**C. A `let` function** in the style of a spreadsheet: `let($s, $a^2 + $b^2, sqrt($s) / $s)`.
It needs no new statement syntax, but `$s` in the first argument is a *binding*, not a use,
which no other function does. Hard to read when nested.

**D. Block bodies with statements:** `#f $a = { $t = $a × 2; $u = $t + 1; $u^2 }`, possibly over
several lines. The most familiar form for programmers, but it is a big change:

- assignments inside blocks raise the question of whether they can change session variables.
  That breaks function purity (Q1) and statement atomicity (§3.3);
- multi-line input needs continuation prompts in the REPL and changes "one line = one
  statement" (§2.1) everywhere: scripts, RC file, history, error line numbers;
- it moves rustcalc3 toward a general programming language (a non-goal, §1.3).

**Separate sub-question: line continuation.** Independently of B–D, a line ending in `\` could
continue on the next line. This applies in scripts and the RC file only, or also in the REPL
with a `…` prompt. Recommended: scripts and RC file only, for long definitions.

### 20.4 Effort, technology and comparisons

| Option | Effort |
|---|---|
| A | none |
| B | small–medium: grammar (lowest level, top of statement only), a local scope frame between parameters and session variables, echo rendering, about 3 new error cases (duplicate binding, `where` in a nested position, unknown variable in a binding) |
| C | small, but awkward |
| D | large: statements inside expressions, block scoping rules, multi-line input in every mode |

Comparisons:

- Haskell's `where`, and mathematical writing ("…, where *s* = *a*² + *b*²"): option B.
- Excel and Google Sheets added `LET(name, value, calculation)`: option C. Spreadsheets reached
  the same need, and solved it without statements.
- GNU `bc` has `define f(x) { auto t; t = …; return … }`: option D. A full small language.
- Most calculator REPLs, like Qalculate, allow single-expression functions only: option A.

### 20.5 Recommendation

**B**, a `where` clause with immutable local bindings, plus `\` line continuation in scripts and
the RC file. This removes repeated subexpressions and makes the single-draw random case possible.
It keeps functions pure, statements atomic and the language one statement per line. Revisit D
only if real use shows a need for statements.
