# 7. Units

Values can carry physical units. `5 km/h × 3 h` is `15 km`, `60 mph to km/h` converts, and
`1 m + 1 s` is an error. This chapter defines quantities, the unit table, how quantities are
written, how they are computed and displayed, and conversion with `to`.

## 7.1 Quantities

Every value is a **quantity**. A quantity has three parts:

- a **number** (§3.1): exact rational, form or computed real, held in SI base units;
- a **dimension**: one integer power for each of the eight base dimensions below;
- a **display unit**: the units the value is shown in (§7.5). The display unit never changes the
  value. It only changes how the value is shown, and how rounding functions round (§7.6);
- for a dimensionless value only, an optional **output base** (§3.2.3).

A quantity whose powers are all zero is **dimensionless**. It is used like a plain number, and
shown like one unless it carries an angle unit (§7.8). Every value from chapters 2–6 is a dimensionless quantity, so their rules are unchanged.

| Base dimension | SI base unit | Name used in messages |
|---|---|---|
| length | m | length |
| mass | kg | mass |
| time | s | time |
| electric current | A | current |
| thermodynamic temperature | K | temperature |
| amount of substance | mol | amount |
| luminous intensity | cd | luminous intensity |
| information | bit | information |

Angles are dimensionless (§7.8).

## 7.2 Units

A **unit** has symbols, long names, a dimension, an exact factor to the SI base units, and a
**prefixable** flag. A unit name used in an expression is a quantity of 1 of that unit: `km` is
1000 m, displayed as `1 km`.

### 7.2.1 Unit table

All factors are exact by definition. Factors involving π are exact forms (§3.1.2).

**SI base units** (all prefixable; the prefixes for mass go on `g`):

| Symbol | Long names | Factor |
|---|---|---|
| `m` | meter, metre | 1 m |
| `g` | gram | 10⁻³ kg |
| `s` | second | 1 s |
| `A` | ampere, amp | 1 A |
| `K` | kelvin | 1 K |
| `mol` | mole | 1 mol |
| `cd` | candela | 1 cd |

**SI derived units** (all prefixable):

| Symbol | Long names | Definition |
|---|---|---|
| `rad` | radian | 1 |
| `sr` | steradian | 1 |
| `Hz` | hertz | s⁻¹ |
| `N` | newton | kg·m/s² |
| `Pa` | pascal | N/m² |
| `J` | joule | N·m |
| `W` | watt | J/s |
| `C` | coulomb | A·s |
| `V` | volt | W/A |
| `F` | farad | C/V |
| `Ω`, `ohm` | ohm | V/A |
| `S` | siemens | A/V |
| `Wb` | weber | V·s |
| `T` | tesla | Wb/m² |
| `H` | henry | Wb/A |
| `lm` | lumen | cd·sr |
| `lx` | lux | lm/m² |
| `Bq` | becquerel | s⁻¹ |
| `Gy` | gray | J/kg |
| `Sv` | sievert | J/kg |
| `kat` | katal | mol/s |

**Common non-SI units:**

| Symbol | Long names | Definition | Prefixable |
|---|---|---|---|
| `min` | minute | 60 s | no |
| `h` | hour | 3600 s | no |
| `d` | day | 86400 s | no |
| `wk` | week | 604800 s | no |
| `yr` | year | 365.25 d (Julian year) | no |
| `L` | liter, litre | 10⁻³ m³ | yes |
| `t` | tonne | 1000 kg | no |
| `°`, `deg` | degree | π/180 | no |
| `grad` | gradian | π/200 | no |
| `turn` | turn | 2π | no |
| `ha` | hectare | 10⁴ m² | no |
| `bar` | bar | 10⁵ Pa | yes |
| `eV` | electronvolt | 1.602176634 × 10⁻¹⁹ J | yes |
| `Wh` | watthour | 3600 J | yes |

**US customary and imperial units** (none prefixable):

| Symbol | Long names | Definition |
|---|---|---|
| `in` | inch | 0.0254 m |
| `ft` | foot | 0.3048 m |
| `yd` | yard | 0.9144 m |
| `mi` | mile | 1609.344 m |
| `oz` | ounce | 0.028349523125 kg |
| `lb` | pound | 0.45359237 kg |
| `gal` | gallon | 3.785411784 L (US gallon) |
| `qt` | quart | gal/4 |
| `pt` | pint | gal/8 |
| `floz` | fluid_ounce | gal/128 |
| `mph` | — | mi/h |
| `psi` | — | 0.45359237 kg × 9.80665 m/s² ÷ (0.0254 m)² |

**Information units** (prefixable, with the SI prefixes from `k` upward and the binary prefixes):

| Symbol | Long names | Definition |
|---|---|---|
| `bit` | bit | 1 bit |
| `B` | byte | 8 bit |

**Temperature scales** (only allowed as described in §7.9): `°C` (also `degC`, long name
`celsius`) and `°F` (also `degF`, long name `fahrenheit`).

### 7.2.2 Prefixes

| Prefix | Symbol | Factor | | Prefix | Symbol | Factor |
|---|---|---|---|---|---|---|
| quetta | `Q` | 10³⁰ | | deci | `d` | 10⁻¹ |
| ronna | `R` | 10²⁷ | | centi | `c` | 10⁻² |
| yotta | `Y` | 10²⁴ | | milli | `m` | 10⁻³ |
| zetta | `Z` | 10²¹ | | micro | `µ`, `μ`, `u` | 10⁻⁶ |
| exa | `E` | 10¹⁸ | | nano | `n` | 10⁻⁹ |
| peta | `P` | 10¹⁵ | | pico | `p` | 10⁻¹² |
| tera | `T` | 10¹² | | femto | `f` | 10⁻¹⁵ |
| giga | `G` | 10⁹ | | atto | `a` | 10⁻¹⁸ |
| mega | `M` | 10⁶ | | zepto | `z` | 10⁻²¹ |
| kilo | `k` | 10³ | | yocto | `y` | 10⁻²⁴ |
| hecto | `h` | 10² | | ronto | `r` | 10⁻²⁷ |
| deca | `da` | 10¹ | | quecto | `q` | 10⁻³⁰ |

Binary prefixes, for `B` and `bit` only: `Ki` 2¹⁰, `Mi` 2²⁰, `Gi` 2³⁰, `Ti` 2⁴⁰, `Pi` 2⁵⁰,
`Ei` 2⁶⁰. For `B` and `bit`, only the SI prefixes from `k` upward are allowed (`kB`, `MB`), so
`dB` and `mB` are not units.

A prefixed unit is written as prefix symbol + unit symbol (`km`, `µs`, `kWh`, `GiB`), or as long
prefix + long name (`kilometer`, `microseconds`).

### 7.2.3 Names and case

Unit words are a fourth kind of builtin word (§2.2.4). A word is classified like this:

1. As a word operator, builtin function or constant, ignoring case (§2.2.4).
2. Otherwise, as a **unit symbol** or prefixed unit symbol, **matching case exactly**: `mA` is
   milliampere, `MA` is megaampere, and `pa` is not a unit.
3. Otherwise, as a **long unit name**, ignoring case, singular or plural: `Meters`, `HOURS`,
   `kiloSeconds`. Plurals are formed by adding `s`, except `inch` → `inches`, `foot` → `feet`,
   `henry` → `henries`, and the unchanged plurals `hertz`, `lux`, `siemens`, `kelvin`,
   `celsius`, `fahrenheit`.

Fixed rules settle the clashes:

- `min`, spelled in lowercase, is the **minute**, unless the next token is `(`. Then, and in any
  other spelling (`MIN`), it is the function (§2.2.4). This is a syntactic rule, like the one in
  §2.3.
- An exact unit name wins over a prefix + unit split: `h` is hour (not hecto), `d` is day,
  `cd` is candela, `Pa` is pascal, `min` is minute (not milli-inch), `ft` is foot.
- `C` is the coulomb. Celsius is `°C` or `degC`.
- `e` is the constant *e*, and `in` is the inch.

There are no other overlaps between unit words and other builtin words, and every prefix × unit
combination resolves to exactly one unit. The build MUST include a test that checks both
statements.

The unknown-name hint (§6) also suggests unit words, for example `did you mean `km`?`.

## 7.3 Writing quantities

### 7.3.1 Units are values

A unit word is an operand (§2.4.1). So juxtaposition, `×`, `÷` and `^` combine units with numbers
and with each other, using the normal rules:

```
> $d = 100 km
[ $d = 100 km ] => 100 km
> $d / h
[ $d ÷ h ] => 100 km/h
> $x = 3
[ $x = 3 ] => 3
> $x m
[ $x m ] => 3 m
> (5 + 3) km
[ (5 + 3) km ] => 8 km
```

### 7.3.2 Quantity literals

A number literal followed directly by unit words forms one **quantity literal**. A quantity
literal is a `primary` (§2.3), so it binds tighter than any operator:

```
quantity_literal = number unit_seq ;
unit_seq         = unit_factor { [ "·" | "⋅" ] unit_factor | "/" unit_factor } ;
unit_factor      = ( unit_word | "°" ) [ unit_power ] ;
unit_power       = ( "^" | "**" | "pow" ) [ "-" ] whole | superscript_power ;
whole            = number ;                    (* a decimal literal with a whole value: 2, 2.0, 1e3 *)
```

- A `/` belongs to the literal only if a unit word follows it. `5 m / 2 s` is two literals,
  `5 m` and `2 s`, divided, which is 2.5 m/s.
- Units inside the literal combine left to right: `9.81 m/s^2` is 9.81 m·s⁻², and `5 m/s/s` is
  5 m/s².
- The rule depends only on spelling, so G2 still holds.

| Input | Parses as | Value |
|---|---|---|
| `5 km/h × 3 h` | `(5 km/h) × (3 h)` | 15 km |
| `5 m / 2 s` | `(5 m) ÷ (2 s)` | 2.5 m/s |
| `$d / 2 h` | `$d ÷ (2 h)` | 50 km/h |
| `9.81 m/s² × 70 kg` | `(9.81 m/s²) × (70 kg)` | 686.7 m·kg/s² |
| `1/2 m` | `1 ÷ (2 m)` | 0.5 m⁻¹ |

`1/2 m` is the one trap: it is 1 ÷ (2 m), not half a metre. Write `0.5 m` or `(1/2) m`.

### 7.3.3 Superscript powers

A run of the superscript characters `⁰¹²³⁴⁵⁶⁷⁸⁹`, optionally preceded by `⁻`, is a power. It
works the same as `^` with that integer, on any operand: `m²` = `m^2`, `s⁻¹` = `s^-1`,
`3²` = 9. Superscripts are not identifier characters, so `m²` lexes as `m` followed by `²`.

## 7.4 Lexical additions

| Token | Characters | Notes |
|---|---|---|
| degree | `°` | the degree unit, unless directly followed by `C` or `F` |
| temperature scale | `°C`, `°F` | one token each |
| superscript power | `⁻`? `⁰-⁹`+ | §7.3.3 |
| arrow | `->` | the same as `to`. Longest match applies, so `2->3` is `2 to 3` (an *invalid conversion* error) |
| middle dot | `·` (U+00B7), `⋅` (U+22C5) | unit product inside a quantity literal; elsewhere both are `×` (§2.2.5) |

`µ` (U+00B5), `μ` (U+03BC) and `Ω` (U+03A9, and the ohm sign U+2126) are identifier characters,
so `µs` and `kΩ` lex as words.

## 7.5 Computing and displaying units

### 7.5.1 Arithmetic

- `×` and `÷` multiply the numbers and add or subtract the dimension powers.
- `+`, `-`, comparisons, `max`, `min` and `%` need **equal dimensions**. Otherwise the error is
  *dimension mismatch*. A dimensionless operand mixed with a dimensioned one is also a mismatch:
  `5 m + 1` is an error.
- `^` needs a dimensionless exponent. With a dimensioned base, the exponent MUST be rational,
  and every resulting power MUST be an integer: `(4 m²)^(1/2)` = 2 m, but `(2 m)^(1/2)` is an
  *invalid power* error.

### 7.5.2 Display unit: the `units` setting

The setting `display.units` (§3.9.1) chooses the default display, one of `written` (default),
`best` and `base`. `to written`, `to best` and `to base` choose one display for a single result.

**`written`.** The units are kept as the user wrote them:

1. A unit word or quantity literal has its own units as its display unit.
2. `×` and `÷` join the display units of both operands, left first (`÷` negates the right side's
   powers). Then units are **merged**. Each unit whose dimension equals that of a unit earlier in
   the list (for example `min` after `h`, or `m` after `km`) is converted into the earlier unit,
   and powers are added. A unit whose power becomes 0 is removed. Different units with different
   dimensions are never merged: `A·V` stays `A·V`.
3. `+`, `-`, `max`, `min` and `%` give the result in the **left operand's** display unit.
4. `abs`, `max`, `min`, `hypot`, the rounding functions and `randi`/`randf` keep the display unit
   of their first argument. `sqrt` and `cbrt` keep its units with the powers divided by 2 or 3.
   The functions that need a dimensionless argument (§7.6) return a plain number: `sin(30°)` is
   `0.5`, not `0.5°`.
5. If every unit cancels, the result is shown without a unit.
6. Prefixes are never changed automatically: `1500 m` stays `1500 m`.

**`best`.** The value is shown in one named unit where possible:

1. If the dimension equals that of one of these units, that unit is used: `N Pa J W C V F Ω S
   Wb T H Hz`, checked in this order (`Bq`, `Gy`, `Sv`, `lm`, `lx` and `kat` are never chosen,
   because they share dimensions with other units). A single base dimension uses its base unit
   (`m`, `g`, `s`, `A`, `K`, `mol`, `cd`, `B` for information). A dimensionless value has no
   unit (angles are shown in radians, as plain numbers). Otherwise the SI base form is used, as
   in `base`.
2. For a single prefixable unit, the SI prefix with an exponent divisible by 3 is chosen so that
   1 ≤ |number| < 1000. For mass the prefix goes on `g`. If no prefix gives that range, the
   nearest one is used. The prefix is chosen **after** rounding to *P* digits, so the number shown
   is always in range: `999.9996 m to best` with *P* = 4 is `≈ 1 km`, not `≈ 1000 m`.
3. Information is shown in `B` with a **binary** prefix (`Ki`, `Mi`, `Gi`, `Ti`, `Pi`, `Ei`),
   chosen the same way so that 1 ≤ |number| < 1024: `1500 B to best` is `1.46484375 KiB`, and
   `1 GB to best` is `≈ 953.6743164 MiB`. Below 1 B no prefix is used; above that range, `Ei`.

**`base`.** The SI base units, in the order `kg m s A K mol cd bit`; a dimensionless value has
no unit: `5 km/h to base` gives
`≈ 1.388888889 m/s`.

### 7.5.3 How units are written in output

- The unit string comes after the number, separated by a space: `15 km`, `2.5 m/s`. For a form
  (§3.2.1) the unit follows both parts: `(π/2) rad ≈ 1.570796327 rad`. The degree sign follows
  the number with no space (`45°`).
- A number written as a fraction is put in parentheses when a unit follows it: `(25π/4) m`,
  `(3/4) m` with `format fraction`, `(1/3)°`. Without them, the output would read back as a
  division by a quantity literal (`3/4 m` is 3 ÷ (4 m), §7.3.2). A decimal needs none: `0.75 m`.
- A complex number of more than one piece is put in parentheses too: `(3 + 4i) Ω`, but `2i m`
  (§3.10.4). The best unit is chosen by its size. A temperature cannot be complex.
- Units with positive powers are joined by `·`. Then come `/` and the units with negative
  powers, joined by `·` and in parentheses if there are two or more: `kg·m²/(s³·A)`. If no unit
  has a positive power, the negative powers are shown as superscripts: `0.5 m⁻¹`, `50 s⁻¹`.
- Powers other than 1 are shown as superscripts: `m²`, `s⁻¹`.
- **Common prefixed units** are shown as symbols: `km cm mm µm nm`, `mg kg t`, `ms µs ns ps`,
  `kJ MJ GJ kWh MWh`, `kW MW GW`, `kHz MHz GHz THz`, `hPa kPa MPa mbar`, `mL`, `kN`,
  `mA kA`, `mV kV`, `kΩ MΩ`, `µF nF pF`, `mmol µmol`, `keV MeV GeV`, `kB MB GB TB PB`,
  `KiB MiB GiB TiB`, `kbit Mbit Gbit`. **Any other prefixed unit is spelled out** with its long
  name, plural unless the number is exactly 1: `9 kiloseconds`, `1 megagram`. Unprefixed units
  are always shown as symbols.
- Spelled-out names are valid input, so every displayed result reads back as the same value.

### 7.5.4 The echo

Quantities in the echo (§2.7) follow §7.5.3, plus these rules:

- A quantity literal is shown as number, space, units: `5 km/h`, `9.81 m/s²`.
- A unit word juxtaposed with an operand is shown with a space, not `×`: `$x m`, `(5 + 3) km`.
  Exception: if the operand ends with a number literal, ` × ` is shown, so that the echo does not
  read back as a quantity literal: the product of `2^0.5` and `m` is shown as `2^0.5 × m`.
- Powers follow §2.7: an integer power is shown as a superscript (`m²`, `s⁻¹`), whether it was
  written with `^` or with superscripts.
- Unit symbols are shown exactly as written; long names are shown as the symbol, except where
  §7.5.3 would spell them out. Temperature scales are always shown as `°C` and `°F`, however
  they were written (`degC`, `celsius`).

## 7.6 Functions on quantities

| Builtins | Rule |
|---|---|
| `abs`, `max`, `min`, `sign` | any dimension; `max` and `min` need equal dimensions. `sign` returns a dimensionless value |
| `sqrt`, `cbrt` | every power MUST be divisible by 2 (or 3); the powers are halved (or divided by 3). Otherwise *invalid power* |
| `hypot` | equal dimensions; the result has that dimension |
| `floor`, `ceil`, `trunc`, `round` | **round the number as shown in the display unit**: `round(2.567 km)` = 3 km, `round(2.567 km to m)` = 2567 m. These and `randi` are the only places where the display unit affects a value |
| `sin cos tan sinh cosh tanh exp ln log log2 asin acos atan atan2 fact band bor bxor bnot shl shr` | dimensionless input (angles count as dimensionless); otherwise *needs dimensionless*. The result is a plain number |
| `randi`, `randf` | equal dimensions; the result has that dimension. `randi` picks an integer in the display unit of its first argument: `randi(1 km, 3 km)` is 1, 2 or 3 km |
| `if`, `and`, `or`, `not` | the condition can have any dimension (true if non-zero); the branches can be any quantities |
| comparisons | equal dimensions; the result is dimensionless |
| user functions | no rules of their own: quantities pass through parameters and the body unchanged |

## 7.7 Conversion: `to`

```
conversion = comparison [ ( "to" | "->" ) target ] ;          (* level 9, loosest; not chainable *)
target     = "written" | "best" | "base" | temperature | base_target | unit_target ;
base_target = "hex" | "oct" | "bin" | "dec" | "radix" integer ;   (* §3.2.3 *)
unit_target = [ number ] unit_seq ;
temperature = "°C" | "°F" | "degC" | "degF" | "K" ;
```

- `expr to U` checks that `expr` and `U` have the **same dimension** (otherwise *invalid
  conversion*), then shows the value in `U`. The value does not change.
- A target with a leading number shows the value as a multiple of that quantity:
  `3 h to 30 min` shows `6 × 30 min`.
- `to` binds looser than everything else, so `$a + $b to km` converts the sum. Inside
  parentheses, `to` can be used within a larger expression: `(5 km to m) + 1 m` is 5001 m.
  An operator after the target is an *unexpected token* error, with a hint to put the
  conversion in parentheses.
- `to` is shown as `to` in the echo, whichever spelling was used.
- `to hex`, `to oct`, `to bin`, `to dec` and `to radix N` show a result in another base (§3.2.3).
  `hex`, `oct`, `bin`, `dec` and `radix` are target words only; they are not units or names.

```
> 60 mph to km/h
[ 60 mph to km/h ] => 96.56064 km/h
> 1 mi to ft
[ 1 mi to ft ] => 5280 ft
> 10 A × 230 V to best
[ 10 A × 230 V to best ] => 2.3 kW
> 2 h + 30 min to best
[ 2 h + 30 min to best ] => 9 kiloseconds
> 1 GiB to MB
[ 1 GiB to MB ] => 1073.741824 MB
> 5 km/h to base
[ 5 km/h to base ] => ≈ 1.388888889 m/s
> 5 degC to K
[ 5 °C to K ] => 278.15 K
> 5 °C to K + 0
error: unexpected `+`
  5 °C to K + 0
            ^
  hint: `to` applies to everything before it; write (5 °C to K) to calculate with the result
> (5 °C to K) + 0
error: cannot add temperature and a number without units
  (5 °C to K) + 0
  ^^^^^^^^^^^^^^^
  hint: give the number a unit, such as 0 K
> 1 m to s
error: cannot convert length to time
  1 m to s
  ^^^^^^^^
  hint: m means meter; s means second
> 6 mi/gal to km/h
error: cannot convert m⁻² to m/s
  6 mi/gal to km/h
  ^^^^^^^^^^^^^^^^
  hint: mi/gal means mile per gallon; km/h means kilometer per hour
```

## 7.8 Angles

- `rad` = 1, `°` = `deg` = π/180, `grad` = π/200, `turn` = 2π. All of these are dimensionless, so
  `sin(30°)` works, and `sin(30)` means 30 radians.
- In `written` display, angle units are kept and merged like units of one dimension:
  `30° + 15°` → `45°`. A plain number and an angle can be added, because both are
  dimensionless; the result takes the left operand's unit (§7.5.2): `30° + 1` is 30° + 1 rad,
  shown in degrees (≈ 87.29577951°), and `1 + 30°` is shown as a plain number
  (≈ 1.523598776).
- Exact forms carry through: `sin(30°)` is exactly 0.5 (§3.1.1), and `90° to rad` is
  `(π/2) rad ≈ 1.570796327 rad`.

## 7.9 Temperature

- `K` is an ordinary unit.
- `°C` and `°F` are allowed **only** in three places:
  - as the **whole** left side of a `to` conversion, written as a number (or a signed number)
    followed by the scale: `20 °C to °F`, `-40 °F to °C`, `300 K to °C`;
  - as a **whole value**, in the same form: the result of a statement or block, the body of an
    assignment or a function, or a local binding. `20 °C` there means `20 °C to °C`: the value
    is held in kelvin and shown in the scale. `$t = 20 °C`, then `$t + 1 K` is 21 °C, and
    `$t × 2` is 586.3 K (§7.5.1: `×` drops the display);
  - as the target of `to`.
- The conversions are exact: *K* = *C* + 273.15 and *F* = *C* × 9/5 + 32.
- Any other use of `°C` or `°F` is a *temperature context* error, with a hint to convert to `K`
  first: `20 °C + 1 K`, `$t °C`, `20 °C × 2`, `(20 °C)`. A scale is not a unit: `20 °C × 2`
  could mean 40 °C or twice 293.15 K, so the user chooses by converting first.

```
> 20 °C to °F
[ 20 °C to °F ] => 68 °F
> 5 celsius
[ 5 °C ] => 5 °C
> 300 K to °C
[ 300 K to °C ] => 26.85 °C
> (20 °C to K) × 2
[ (20 °C to K) × 2 ] => 586.3 K
> 20 °C + 1 K
error: °C is a temperature scale, not a unit, so it cannot be used in a calculation
  20 °C + 1 K
  ^^^^^
  hint: convert it to kelvin first: (20 °C to K)
> 20 °C to F
error: cannot convert temperature to s⁴·A²/(kg·m²)
  20 °C to F
  ^^^^^^^^^^
  hint: °C means celsius; F means farad
  hint: for Fahrenheit write °F
```

Temperature differences (`Δ°C`, `Δ°F`) are not part of this version. They can be added later
without changing any result above.

## 7.10 Errors

| Kind | Raised when | Example message |
|---|---|---|
| `dimension-mismatch` | `+ - % max min hypot randi randf` or a comparison with different dimensions | `cannot add length and time` |
| `needs-dimensionless` | a function in the last rows of §7.6 gets a dimensioned value | `sin needs a dimensionless argument, got length` |
| `invalid-power` | `sqrt`/`cbrt`/`^` would give a non-integer power | `sqrt needs even powers, got m¹` |
| `invalid-conversion` | `to` with a different dimension, or a target that is not a unit | `cannot convert length to time` |
| `temperature-context` | `°C`/`°F` outside the forms in §7.9 | `°C is a temperature scale, not a unit, so it cannot be used in a calculation` |

Dimensions in messages are named with the names in §7.1 for single base dimensions, with their
SI base units otherwise (`cannot add m/s and m`), and as `a number without units` for a
dimensionless value (`cannot add length and a number without units`). When one side of a
*dimension mismatch* has no units and the other has, a hint suggests a unit for the plain number:
`give the number a unit, such as 1 m`.

An *invalid conversion* between dimensions has a hint that names the units on each side, in
words: `mi/gal means mile per gallon; km/h means kilometer per hour`. A side with no units, or
whose units have no long name, is left out. When a temperature is converted to `F` (the farad)
or `C` (the coulomb), a second hint points to `°F` or `°C`.

## 7.11 Reserved for later

- `:unit name = expr` and `:units`, for user-defined units and listing all units.
- Temperature differences (`Δ°C`, `Δ°F`).
- Automatic naming of SI-coherent products in `written` mode (`A·V` → `W`).

## 7.12 Examples

```
> 5 km/h × 3 h
[ 5 km/h × 3 h ] => 15 km
> 2 h + 30 min
[ 2 h + 30 min ] => 2.5 h
> 5 km + 300 m
[ 5 km + 300 m ] => 5.3 km
> 5 m / 2 s
[ 5 m ÷ 2 s ] => 2.5 m/s
> 3 N/m × 0.5 m
[ 3 N/m × 0.5 m ] => 1.5 N
> 9.81 m/s^2 × 70 kg
[ 9.81 m/s² × 70 kg ] => 686.7 m·kg/s²
> $ans to N
[ $ans to N ] => 686.7 N
> sqrt(16 m²)
[ √(16 m²) ] => 4 m
> sqrt(2 m)
error: sqrt needs even powers, got m¹
  sqrt(2 m)
  ^^^^^^^^^
> round(2.567 km)
[ round(2.567 km) ] => 3 km
> sin(30°)
[ sin(30°) ] => 0.5
> 1 m + 1 s
error: cannot add length and time
  1 m + 1 s
  ^^^^^^^^^
> #ke $m $v = $m $v^2 / 2
[ #ke($m, $v) = $m × $v² ÷ 2 ]
> #ke(1200 kg, 100 km/h)
[ #ke(1200 kg, 100 km/h) ] => 6000000 kg·km²/h²
> #ke(1200 kg, 100 km/h) to kJ
[ #ke(1200 kg, 100 km/h) to kJ ] => ≈ 462.962963 kJ
> 1/2 m
[ 1 ÷ 2 m ] => 0.5 m⁻¹
```
