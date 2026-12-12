# 0004 (analysis) — Physical units: options considered

This is the analysis written while Q18 was open. It is kept for reference. The decision is in
[0004-units.md](0004-units.md), and the rules are in [spec/07-units.md](../spec/07-units.md).
Where this analysis and the decision differ, the decision applies.

## Q18 (closed). Physical units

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
