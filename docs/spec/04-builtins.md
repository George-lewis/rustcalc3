# 4. Builtins

The first symbol or name in each row is the **primary** form. The echo uses it (§2.7). Builtin
words are matched without regard to case: `SIN`, `Pi` and `MOD` work. No name appears in two
tables, and no builtin word is also a unit word, except `min` (§2.2.4). Quantities with units
follow the extra rules in §7.5 and §7.6.

## 4.1 Operators

| Symbols and words | Kind | Level (§2.3.1) | Definition |
|---|---|---|---|
| `+`, `plus`, `add` | infix | 7 | *a* + *b* |
| `-`, `−`, `minus`, `sub`, `subtract` | infix | 7 | *a* − *b* |
| `×`, `*`, `⋅`, `times`, `mul` | infix | 6 | *a* × *b* |
| `÷`, `/`, `over`, `div`, `divide` | infix | 6 | *a* ÷ *b*. **Domain error** if *b* = 0 |
| `%`, `mod` | infix | 6 | truncated remainder *a* − *b*·trunc(*a*/*b*), with the sign of *a*: `5 % -3` = 2, `-5 % 3` = −2. **Domain error** if *b* = 0 |
| `^`, `**`, `pow` | infix | 3 | *a*<sup>*b*</sup>. `0^0` = 1. **Domain error** for 0 to a negative power, and for a negative base with a non-integer exponent (use `cbrt` for odd roots) |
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

Comparisons are exact for rationals and forms: `0.1 + 0.2 == 0.3` is 1, and `sqrt(2)^2 == 2` is 1.
For computed reals they follow §3.1.3: if the sides agree to `compare_digits` digits, they are
treated as equal and the result is marked approximately decided (`≈ 1`, with a note).

## 4.2 Functions

Angles are in radians, unless written with an angle unit such as `30°` (§7.8). A function can be called with parentheses, paren-less or bare (§2.4).
A paren-less application always passes one argument, and a bare call passes none. Functions that
need a different number of arguments give an *arity* error when used that way.

A value is **true** when it is non-zero. For a computed real, "is it zero?" is a decision (§3.1.3).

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
| `sqrt`, `√`, `root` | 1 | square root. Exact for rationals (§3.1.1: `√8` = `2√2`). **Domain error** for negative input, or a complex result with `complex on` (§3.10.3) |
| `cbrt` | 1 | real cube root, defined for negative numbers: `cbrt(-8)` = −2. Exact when the result is rational |
| `exp` | 1 | *e*<sup>*x*</sup>. The form `e^r` for rational *r* |
| `ln` | 1 | natural logarithm. The form `ln(n)` where §3.1.2 allows it. **Domain error** for input ≤ 0; with `complex on`, a complex result for negative input |
| `log` | 1 | base-10 logarithm. Exact for powers of 10 (`log 1000` = 3). **Domain error** for input ≤ 0; with `complex on`, as `ln` |
| `log2` | 1 | base-2 logarithm. Exact for powers of 2. **Domain error** for input ≤ 0; with `complex on`, as `ln` |
| `hypot` | 2 | √(*a*² + *b*²) |

### 4.2.3 Trigonometry

| Names | Parameters | Definition |
|---|---|---|
| `sin`, `cos`, `tan` | 1 | sine, cosine, tangent. Exact at the multiples of π in §3.1.1. `tan` is a **domain error** at odd multiples of π/2 |
| `asin`, `acos` | 1 | inverse sine and cosine, in [−π/2, π/2] and [0, π]. Exact for the values in §3.1.1. **Domain error** outside [−1, 1], or a complex result with `complex on` |
| `atan` | 1 | inverse tangent, in (−π/2, π/2) |
| `atan2` | 2 | `atan2(y, x)`: the angle of the point (*x*, *y*), in (−π, π]. **Domain error** for (0, 0) |
| `sinh`, `cosh`, `tanh` | 1 | hyperbolic functions |

These functions also take complex arguments, and give principal values (§3.10.3).

### 4.2.4 Rounding and sign

| Names | Parameters | Definition |
|---|---|---|
| `abs` | 1 | absolute value |
| `floor` | 1 | round toward −∞ |
| `ceil` | 1 | round toward +∞ |
| `trunc` | 1 | round toward 0 |
| `round` | 1 | round to nearest; ties away from zero (`round 2.5` = 3, `round -2.5` = −3) |
| `sign` | 1 | −1, 0 or 1 |

### 4.2.5 Combinatorics, extremes and randomness

| Names | Parameters | Definition |
|---|---|---|
| `fact`, `factorial` | 1 | *n*! for an integer *n* ≥ 0, exact, up to the size limit (§3.1). Any other input (negative or fractional) is a **domain error** |
| `max` | 1 or more | the largest argument |
| `min` | 1 or more | the smallest argument |
| `randf`, `randfloat` | 2 | a random rational *a* + (*b* − *a*)·*k*/2<sup>64</sup>, with *k* uniform in [0, 2<sup>64</sup>]. *a* ≤ *b* is required; otherwise **domain error** |
| `randi`, `randint` | 2 | a uniformly distributed integer in [⌈*a*⌉, ⌊*b*⌋]. The range MUST NOT be empty; otherwise **domain error** |

`max 3` (paren-less, one argument) is valid and equals 3. Lowercase `min` without `(` is the
minute unit (§2.2.4), so `min 3` is 3 minutes; write `min(3)` or `MIN 3` for the function.

### 4.2.6 Bitwise

These work on **integers of any size**. A negative integer acts as if it had infinitely many `1`
bits on the left (two's complement of unlimited width), so every result is again an exact integer.
The result keeps the base of the first argument that has one (§3.2.3), so hex in gives hex out.

| Names | Parameters | Definition |
|---|---|---|
| `band` | 2 or more | bitwise AND of all arguments |
| `bor` | 2 or more | bitwise OR of all arguments |
| `bxor` | 2 or more | bitwise XOR of all arguments |
| `bnot` | 1 | bitwise NOT: −*a* − 1 |
| `shl` | 2 | `shl(a, n)`: *a* × 2<sup>*n*</sup> |
| `shr` | 2 | `shr(a, n)`: ⌊*a* ÷ 2<sup>*n*</sup>⌋ (arithmetic shift; rounds toward −∞) |

- Every argument MUST be an integer. Any other value is a **domain error**
  (``band needs integers, got 2.5``). Whether a computed real is an integer is a decision (§3.1.3).
- The shift count *n* MUST be ≥ 0; otherwise **domain error**. A result past the size limit is a
  *size limit* error (§3.1).
- Arguments MUST be dimensionless (§7.6).
- `and`, `or` and `not` stay the **logical** functions (§4.2.1). Symbol operators for bitwise
  operations (`&`, `|`, `<<`, `>>`) are not part of this version.

```
> band(0xff, 0x0f)
[ band(0xff, 0x0f) ] => 0xf
> bor(0xf0, 0x0f) to hex
[ bor(0xf0, 0x0f) to hex ] => 0xff
> bxor(0b1100, 0b1010) to bin
[ bxor(0b1100, 0b1010) to bin ] => 0b110
> bnot 5
[ bnot(5) ] => -6
> band(-1, 0xff)
[ band(-1, 0xff) ] => 0xff
> shl(1, 64) to hex
[ shl(1, 64) to hex ] => 0x10000000000000000
> shr(-5, 1)
[ shr(-5, 1) ] => -3
> band(2.5, 1)
error: band needs integers, got 2.5
  band(2.5, 1)
  ^^^^^^^^^^^^
```

### 4.2.7 Complex numbers

| Names | Parameters | Definition |
|---|---|---|
| `re` | 1 | the real part. Keeps the units: `re((3 + 4i) Ω)` = 3 Ω. A real number is its own real part |
| `im` | 1 | the imaginary part, as a real number with the same units. 0 for a real number |
| `conj` | 1 | the complex conjugate *a* − *b*i, with the same units |
| `arg` | 1 | the angle of *a* + *b*i, `atan2(b, a)`, in (−π, π], as a plain number of radians. **Domain error** for 0 |
| `cis` | 1 | cos θ + i sin θ, which is *e*<sup>iθ</sup> |
| `abs` | 1 | (§4.2.4) the size √(*a*² + *b*²) |

```
> abs(3 + 4i)
[ abs(3 + 4i) ] => 5
> arg(1 + i)
[ arg(1 + i) ] => π/4 ≈ 0.7853981634
> conj(3 + 4i)
[ conj(3 + 4i) ] => 3 - 4i
> re((3 + 4i) ohm)
[ re((3 + 4i) ohm) ] => 3 Ω
> cis(pi / 2)
[ cis(π ÷ 2) ] => i
```

## 4.3 Constants

| Names | Value |
|---|---|
| `π`, `pi` | π = 3.141592653589793…, the exact form `π` |
| `τ`, `tau` | τ = 2π = 6.283185307179586…, the exact form `2π` |
| `e` | *e* = 2.718281828459045…, the exact form `e` |
| `φ`, `phi` | φ = (1 + √5)/2 = 1.618033988749895…, a computed real |
| `i` | the imaginary unit, i² = −1 (§3.10) |

All constants are exact (§3.1). They are never rounded values.

## 4.4 Examples

```
> 7 times 6
[ 7 × 6 ] => 42
> 2 pow 10 over 4
[ 2¹⁰ ÷ 4 ] => 256
> 2 ** 10
[ 2¹⁰ ] => 1024
> -5 mod 3
[ -5 % 3 ] => -2
> 5!
[ 5! ] => 120
> 171!
[ 171! ] => ≈ 1.24101807e309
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
[ 0.1 + 0.2 == 0.3 ] => 1
> 5!=120
[ 5 ≠ 120 ] => 1
> if(1 < 2, 10, 1/0)
[ if(1 < 2, 10, 1 ÷ 0) ] => 10
> and(2 > 1, or(1, 1/0 > 1))
[ and(2 > 1, or(1, 1 ÷ 0 > 1)) ] => 1
> not 0
[ not(0) ] => 1
> phi^2 - phi
[ φ² - φ ] => ≈ 1
> round -2.5
[ round(-2.5) ] => -3
> ln 0
error: ln needs a positive argument, got 0
  ln 0
  ^^^^
> 1/0
error: division by zero
  1/0
  ^^^
> sqrt 8
[ √(8) ] => 2√2 ≈ 2.828427125
> sin(pi/6) + cos(pi)
[ sin(π ÷ 6) + cos(π) ] => -0.5
> sqrt(2)^2 == 2
[ √(2)² == 2 ] => 1
> sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)
[ √(2) + √(3) == √(5 + 2√(6)) ] => ≈ 1
  note: decided by comparing 100 digits
> 9000!
error: the result would have about 31682 digits, more than limits.exact_digits allows (19728)
  9000!
  ^^^^^
  hint: 9000! with exact_digits 32000, or :set exact_digits 32000
> 2^2^30
error: the result would have about 323228497 digits, more than limits.exact_digits allows (19728)
  2^2^30
  ^^^^^^
  hint: that is more than limits.exact_digits can be set to (100000000)
```
