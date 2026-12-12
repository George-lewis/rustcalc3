# 4. Builtins

The first symbol or name in each row is the **primary** form. The echo uses it (§2.7). Builtin
words are matched without regard to case: `SIN`, `Pi` and `MOD` work. No name appears in two
tables.

## 4.1 Operators

| Symbols and words | Kind | Level (§2.3.1) | Definition |
|---|---|---|---|
| `+`, `plus`, `add` | infix | 7 | *a* + *b* |
| `-`, `−`, `minus`, `sub`, `subtract` | infix | 7 | *a* − *b* |
| `×`, `*`, `⋅`, `times`, `mul` | infix | 6 | *a* × *b* |
| `÷`, `/`, `over`, `div`, `divide` | infix | 6 | *a* ÷ *b* (IEEE: `x ÷ 0` is `±inf` or `NaN`) |
| `%`, `mod` | infix | 6 | truncated remainder, with the sign of *a*: `5 % -3` = 2, `-5 % 3` = −2, `x % 0` = `NaN` |
| `^`, `**`, `pow` | infix | 3 | *a*<sup>*b*</sup> with IEEE `pow` rules: `0^0` = 1, `(-8)^(1/3)` = `NaN` |
| `-`, `−` | prefix | 5 | −*a* |
| `+` | prefix | 5 | *a* |
| `!` | postfix | 2 | factorial: the same as `fact(a)` (§4.2) |
| `<` | infix | 8 | 1 if *a* < *b*, else 0 |
| `≤`, `<=` | infix | 8 | 1 if *a* ≤ *b*, else 0 |
| `>` | infix | 8 | 1 if *a* > *b*, else 0 |
| `≥`, `>=` | infix | 8 | 1 if *a* ≥ *b*, else 0 |
| `==` | infix | 8 | 1 if *a* = *b*, else 0 |
| `≠`, `!=` | infix | 8 | 1 if *a* ≠ *b*, else 0 |

Only the symbols `+` and `-` can be prefix operators. The words `plus` and `minus` are always
infix: `minus 3` is an *expected expression* error at `minus`.

Comparisons follow IEEE 754. Any comparison with `NaN` is false (0), except `≠`, which is true
(1). `==` compares exactly, so `0.1 + 0.2 == 0.3` is 0.

## 4.2 Functions

All angles are in radians. A function can be called with parentheses, paren-less or bare (§2.4).
A paren-less application always passes one argument, and a bare call passes none. Functions that
need a different number of arguments give an *arity* error when used that way.

A value is **true** when it is non-zero and not `NaN`.

### 4.2.1 Control

| Names | Parameters | Definition |
|---|---|---|
| `if` | 3 | `if(c, a, b)`: evaluates `c`; if `c` is true, evaluates and returns `a`, otherwise evaluates and returns `b`. The branch not taken is **not evaluated**, so its errors and random draws do not happen |
| `and` | 2 | `and(a, b)`: evaluates `a`. If it is false, returns 0 without evaluating `b`. Otherwise evaluates `b` and returns 1 if it is true, else 0 |
| `or` | 2 | `or(a, b)`: evaluates `a`. If it is true, returns 1 without evaluating `b`. Otherwise evaluates `b` and returns 1 if it is true, else 0 |
| `not` | 1 | 1 if `a` is false, else 0 |

### 4.2.2 Powers, roots and logarithms

| Names | Parameters | Definition |
|---|---|---|
| `sqrt`, `√`, `root` | 1 | square root. Negative input gives `NaN` |
| `cbrt` | 1 | cube root, defined for negative numbers: `cbrt(-8)` = −2 |
| `exp` | 1 | *e*<sup>*x*</sup> |
| `ln` | 1 | natural logarithm. `ln 0` = `-inf`; negative input gives `NaN` |
| `log` | 1 | base-10 logarithm, with the same edge cases as `ln` |
| `log2` | 1 | base-2 logarithm, with the same edge cases as `ln` |
| `hypot` | 2 | √(*a*² + *b*²), without intermediate overflow |

### 4.2.3 Trigonometry

| Names | Parameters | Definition |
|---|---|---|
| `sin`, `cos`, `tan` | 1 | sine, cosine, tangent |
| `asin`, `acos` | 1 | inverse sine and cosine, in [−π/2, π/2] and [0, π]. Input outside [−1, 1] gives `NaN` |
| `atan` | 1 | inverse tangent, in (−π/2, π/2) |
| `atan2` | 2 | `atan2(y, x)`: the angle of the point (*x*, *y*), in (−π, π] |
| `sinh`, `cosh`, `tanh` | 1 | hyperbolic functions |

### 4.2.4 Rounding and sign

| Names | Parameters | Definition |
|---|---|---|
| `abs` | 1 | absolute value |
| `floor` | 1 | round toward −∞ |
| `ceil` | 1 | round toward +∞ |
| `trunc` | 1 | round toward 0 |
| `round` | 1 | round to nearest; ties away from zero (`round 2.5` = 3, `round -2.5` = −3) |
| `sign` | 1 | −1, 0 or 1 (`sign -0` = 0; `NaN` for `NaN`) |

### 4.2.5 Combinatorics, extremes and randomness

| Names | Parameters | Definition |
|---|---|---|
| `fact`, `factorial` | 1 | *n*! for an integer *n* ≥ 0. `inf` for *n* > 170. Any other input (negative, fractional, `NaN`, `inf`) is a **domain error** |
| `max` | 1 or more | the largest argument. If any argument is `NaN`, the result is `NaN` |
| `min` | 1 or more | the smallest argument. If any argument is `NaN`, the result is `NaN` |
| `randf`, `randfloat` | 2 | a uniformly distributed real number in [*a*, *b*]. *a* and *b* MUST be finite with *a* ≤ *b*; otherwise **domain error**. If *a* = *b*, the result is *a* |
| `randi`, `randint` | 2 | a uniformly distributed integer in [⌈*a*⌉, ⌊*b*⌋]. Both bounds MUST be finite with absolute value ≤ 2<sup>53</sup>, and the range MUST NOT be empty; otherwise **domain error** |

`max 3` (paren-less, one argument) is valid and equals 3.

## 4.3 Constants

| Names | Value |
|---|---|
| `π`, `pi` | π = 3.141592653589793… |
| `τ`, `tau` | τ = 2π = 6.283185307179586… |
| `e` | *e* = 2.718281828459045… |
| `φ`, `phi` | φ = (1 + √5)/2 = 1.618033988749895… |

Each constant is the binary64 value nearest to the exact value.

## 4.4 Examples

```
> 7 times 6
[ 7 × 6 ] => 42
> 2 pow 10 over 4
[ 2^10 ÷ 4 ] => 256
> 2 ** 10
[ 2^10 ] => 1024
> -5 mod 3
[ -5 % 3 ] => -2
> 5!
[ 5! ] => 120
> 171!
[ 171! ] => inf
> 2.5!
error: factorial needs a non-negative integer, got 2.5
  2.5!
  ^^^^
> max(3, 9, -1)
[ max(3, 9, -1) ] => 9
> randi(5, 1)
error: randi needs a non-empty range, got [5, 1]
  randi(5, 1)
  ^^^^^^^^^^^
> tau ÷ pi
[ τ ÷ π ] => 2
> 0.1 + 0.2 == 0.3
[ 0.1 + 0.2 == 0.3 ] => 0
> 5!=120
[ 5 ≠ 120 ] => 1
> if(1 < 2, 10, 1/0)
[ if(1 < 2, 10, 1 ÷ 0) ] => 10
> and(2 > 1, or(0, 1/0 > 1))
[ and(2 > 1, or(0, 1 ÷ 0 > 1)) ] => 1
> not 0
[ not(0) ] => 1
> phi^2 - phi
[ φ^2 - φ ] => 1
> round -2.5
[ round(-2.5) ] => -3
> ln 0
[ ln(0) ] => -inf
```
