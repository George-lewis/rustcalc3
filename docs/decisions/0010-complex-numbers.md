# 0010 — Complex numbers

- **Status:** accepted (Q29). Stages 1 and 2 of the proposal, and the polar display.
- **Date:** 2026-12-15

## Context

Every number was real: `sqrt(-4)`, `ln(-1)` and `asin 2` were domain errors. Complex numbers are
needed for roots of polynomials, eigenvalues of rotations, AC circuits (impedance as
`(3 + 4i) Ω`), signals, and mathematics such as `e^(iπ) = -1`.

The number model (decision 0003) already has exact rationals, exact forms (`π`, `√n`, `e^r`,
`ln n`) and computed reals. A complex number can be a pair of these, so that exactness works part
by part without new machinery.

## Decision

1. **Values.** A complex number is a pair of real numbers, *a* + *b*i, each a rational, form or
   computed real. Gaussian rationals and many forms stay exact: `(1 + 2i)(3 − i)` = `5 + 5i`,
   `sqrt(3 + 4i)` = `2 + i`, `e^(iπ)` = −1. A value whose imaginary part is exactly 0 is real.
2. **Notation.** `i` only, as a constant like `π`. `4i` is juxtaposition. No `j`.
3. **Mode.** A setting, `complex`, off by default (`:set complex on`, `with complex on`,
   `--complex`). `i` always works. With the setting off, a real function outside its real
   domain stays a domain error, with a hint that names the setting. With it on, the result is
   the principal value.
4. **Principal values everywhere.** In complex mode, `(-8)^(1/3)` is `1 + √3 i`, as in
   mathematics software. `cbrt` stays real and gives −2.
5. **Builtins.** `re`, `im`, `conj`, `arg`, `cis`; `abs` gives the modulus. `arg` is a plain
   number of radians in (−π, π], like `atan2`. `re`, `im` and `conj` keep units.
6. **No order.** `< ≤ > ≥` and functions that need an order or an integer are a domain error
   for a complex value. `==` and `≠` compare both parts.
7. **Display.** Rectangular by default: `3 + 4i`, `√3 i`, `π i`. A setting `polar` (`off`,
   `angle`, `exp`) shows `5∠53.13010235°` or `5 e^(0.927295218i)`. The plain value, `{ans}` and
   messages stay rectangular.
8. **Other bases.** Each part in the base: `0x3 + 0x4 i`.
9. **Units.** One unit for the whole value, with the number in parentheses when it has more than
   one piece: `(3 + 4i) Ω`. The best unit is chosen by the size. Temperatures cannot be complex.

## Options considered

| Question | Options | Chosen |
|---|---|---|
| Mode | always complex; a setting; separate functions (`csqrt`) | a setting: today's errors stay errors unless asked for, and the hint makes the feature easy to find |
| Unit name | `i`; `j`; both; a setting | `i`: `j` is not needed by most users and would take a name |
| Odd roots | principal value; real root | principal value, with `cbrt` for the real root: one rule for `^` |
| `arg` | a number of radians; an angle quantity | a number, like `atan2` |
| Polar | a value of `display`; its own setting | its own setting, `polar`, so that `display fraction` and polar work together |
| Other bases | each part in the base; an error | each part in the base |

## Consequences

- `to_real` and every function that needs a real number check for complex values. The check is
  one helper, `need_real`.
- New error kind inside the number module, `NotReal`, for a real argument outside a real domain.
  It is a `domain` diagnostic with the `complex` hint.
- Elementary functions of complex arguments are built from the real ones, so their results are
  computed reals with as many digits as asked for, and exact where the parts are.
- Not done (stages 3 and 4 of the proposal): roots of polynomials, complex eigenvalues. These
  need a root finder for polynomials.
