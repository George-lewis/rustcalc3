# 0004 — Physical units

- **Status:** accepted
- **Date:** 2026-12-12
- **Extends:** the Q15 entry of [0001](0001-initial-language-decisions.md) (unit symbols are
  case-sensitive).
- **Analysis:** [0004-units-analysis.md](0004-units-analysis.md)
- **Spec:** [spec/07-units.md](../spec/07-units.md)

## Context

Unit conversion and dimension checks are common calculator tasks (`60 mph to km/h`, energy from
mass and speed). The options were: no units (A), units as values (B), units only as literal
suffixes (C), and conversion functions without dimensions (D). Comparing B and C showed a trap in
B: juxtaposition has the same precedence as `÷`, so `5 m / 2 s` would be `((5 m) ÷ 2) × s`.

## Decision

**B+: units are values, plus tight quantity literals.**

| | Decision |
|---|---|
| Model | A unit word is a value (1 of that unit) and can be used anywhere an operand can. A number literal followed directly by units is one **quantity literal**, a primary, so `5 m / 2 s` = 2.5 m/s and `$d / 2 h` works. The trap that remains: `1/2 m` = 1 ÷ (2 m) |
| U1 Units | SI base units, SI prefixes, SI derived units, common non-SI units, US/imperial units, information units (`bit`, `B`, with binary prefixes) |
| U2 Names | Unit symbols are **case-sensitive**; long names ignore case. Fixed clash rules: `min` is the minute unless followed by `(`; an exact unit name beats a prefix split; `C` = coulomb; `e` = the constant; `in` = inch. A build-time test checks for ambiguity |
| U3 Conversion | `expr to target` and `expr -> target`, at a new loosest level 9. Targets: a unit expression, `written`, `best`, `base`, a temperature scale |
| U4 Display | Default **as written**: the units the user wrote, same-dimension units merged into the earlier one, no automatic prefix changes. `to best` / `to base` per result; the session setting `units written|best|base` changes the default. Common prefixed symbols are shown as symbols; other prefixed units are spelled out (`9 kiloseconds`) |
| U5 Temperature | `K` is a normal unit. `°C` and `°F` are allowed only in `to` conversions of a plain reading; any other use is an error. Temperature differences are left for later |
| U6 Angles | `rad` = 1, `°` = `deg` = π/180, `grad` = π/200, `turn` = 2π. All dimensionless |
| U7 Functions | Dimension rules per builtin (§7.6). Rounding functions round in the display unit |
| U8 User units | Not in this version. `:unit` and `:units` are reserved |
| U9 Exactness | All conversion factors are exact (decision 0003) |
| U10 Echo | Unit-style rendering: `[ 5 km/h × 3 h ]` |
| U11 Superscripts | `m²` and `m^2` are both accepted. Output uses superscripts: `m²`, `s⁻¹` |

## Consequences

- New chapter 7. Changes to §2.2.4 (unit words), §2.2.5 and §2.3 (grammar, level 9), §2.4.1
  (unit words start operands), §3.1 (quantities), §3.7 and §3.9 (`units` setting, reserved
  `:unit`), §6.1 (five new error kinds) and §1.3 (units are no longer a non-goal).
- Paren-less and bare calls of `min` need another spelling: `min(…)` or `MIN 3 5`. `min 3 5`
  means 15 min.
- The unit table is hand-written in the core. No units crate is used.
- The rounding functions depend on the display unit. This is the only place where the display
  unit affects a value.
- Number bases (decision 0005) reuse `to` for `to hex` and similar.
