# rustcalc3

A command-line calculator with exact numbers, units and user functions.

<img width="1058" height="499" alt="image" src="https://github.com/user-attachments/assets/623c94ac-17a0-401f-8003-670bc31339ea" />

## Features

- **Exact numbers.** Fractions, roots, π and e stay exact until the result is printed. Results
  that had to be rounded are marked `≈`. Comparisons of irrational numbers are decided to as many
  digits as needed.
- **Units.** Quantities carry their dimension through every operation. Convert with `to`:
  lengths, times, energy, temperature, angles, data sizes and more.
- **Variables and user functions.** `$name` for variables, `#name` for functions, with recursion,
  `if`, and local bindings with `where` or `{ … }` blocks.
- **Natural input.** Implicit multiplication (`2π $r`), calls without parentheses (`sqrt 2`), and
  Unicode or word forms of operators (`×`, `÷`, `times`, `over`).
- **Other bases.** Literals and output in any base from 2 to 36 (`0xff`, `0b1010`, `36'zz`,
  `to hex`), and bitwise functions.
- **Clear errors.** Each error marks the exact place in the input, and suggests a fix when it can.

## How numbers work

Most calculators store every number as a 64-bit float. That gives about 16 digits, and rounding
errors appear as soon as a number has no exact binary form. rustcalc3 does not use floats. Each
value is one of three kinds, and every operation gives the most exact kind it can.

The examples here show statements as `rustcalc3 --echo` prints them, with the input in brackets
and the result after `=>`.

### Rationals: exact fractions

A number literal is an exact fraction of two integers of any size. `0.1` is 1/10, not the nearest
binary float. Addition, subtraction, multiplication, division, integer powers and factorials of
rationals are exact.

```
[ 0.1 + 0.2 == 0.3 ] => 1
[ 1 ÷ 3 × 3 == 1 ] => 1
[ 10^-30 + 1 == 1 ] => 0
```

A rational with more digits than the display precision is shown rounded and marked `≈`. The value
itself is not rounded. `:set display fraction` shows it as a fraction:

```
[ 2 ÷ 3 ] => ≈ 0.6666666667
[ :set display fraction ] => display = fraction
[ 1 ÷ 7 + 1 ÷ 11 ] => 18/77
```

Exact steps stay exact through a whole calculation. Four steps of Newton's method for √2 give a
fraction, and its error from the true √2 can be calculated:

```
[ #newton($x, $guess, $steps) = if($steps == 0, $guess, #newton($x, ($guess + $x ÷ $guess) ÷ 2, $steps - 1)) ]
[ :set display fraction ] => display = fraction
[ #newton(2, 1, 4) ] => 665857/470832
[ :set display decimal ] => display = decimal
[ #newton(2, 1, 4) - √(2) ] => ≈ 1.594861825e-12
```

### Forms: exact multiples of π, roots, e and logarithms

A *form* is an exact fraction times one known constant: π, a square root, a power of e, or a
logarithm. Roots are simplified, exact angles of trigonometric functions give exact results, and
inverse functions cancel:

```
[ √(8) + √(18) ] => 5√2 ≈ 7.071067812
[ sin(π ÷ 6) ] => 0.5
[ cos(π ÷ 4) ] => √2/2 ≈ 0.7071067812
[ asin(1 ÷ 2) ] => π/6 ≈ 0.5235987756
[ ln(8) ] => 3 ln(2) ≈ 2.079441542
[ 8^(2 ÷ 3) ] => 4
[ exp(ln(7)) ] => 7
[ sin(10^40 × π) ] => 0
```

Forms also work with units: the area of a circle of radius 3 m, in square feet, is

```
[ #area(3 m) to ft² ] => (1562500π/16129) ft² ≈ 304.342397 ft²
```

A form is shown with its decimal value, and the form part is valid input.

### Computed reals: as many correct digits as you ask for

Any other value, such as `π - 3`, `sin 1` or `√2 + √3`, is a *computed real*. It is not stored
as digits. It is a procedure that produces as many correct digits as are asked for. So every
digit shown is correct, at any precision:

```
[ π - 3 ] => ≈ 0.1415926536
[ :set precision 50 ] => precision = 50
[ π - 3 ] => ≈ 0.14159265358979323846264338327950288419716939937511
```

A float cannot find `sin(10^40)`, because the error in 10^40 is larger than 2π. rustcalc3 can:

```
[ sin(10^40) ] => ≈ -0.569633401
```

It also shows that e^(π√163) is very close to an integer, but is not one:

```
[ :set precision 35 ] => precision = 35
[ e^(π × √(163)) ] => ≈ 2.6253741264076874399999999999925007e17
```

### Comparisons

A comparison of rationals or forms is exact. For computed reals, rustcalc3 computes digits until
the answer is certain:

```
[ e^π > π^e ] => 1
```

Some equal values cannot be proved equal by computing digits, because the digits never differ.
If two sides agree to 100 significant digits, rustcalc3 treats them as equal, and marks the
result `≈` with a note. `:set compare strict` makes this an error instead.

```
[ √(2) + √(3) == √(5 + 2 × √(6)) ] => ≈ 1
note: decided by comparing 100 digits
```

### Limits instead of hangs

Exact numbers can grow very large. rustcalc3 checks the size of a result before it calculates it,
so a statement that is too large fails at once instead of using all the memory:

```
error: result would exceed 65536 bits
  2^2^30
  ^^^^^^
  hint: :set exact_bits to raise the limit
```

The work to compute digits of a computed real is limited in the same way. The limits count units
of work, not time, so the same input always gives the same result. Ctrl-C stops a long
calculation and keeps the session.

There is no `inf` and no `NaN`. An operation with no real result, such as `sqrt(-1)` or a
division by zero, is an error.

## Units

Every value can have a unit. Units are checked through every operation, so a calculation with the
wrong dimensions is an error and not a wrong number.

```
[ 3 kg × 9.81 m/s² × 10 m to kJ ] => 0.2943 kJ
[ 6 mi/gal to km/L ] => ≈ 2.550862245 km/L
[ 1 GiB to MB ] => 1073.741824 MB
[ 20 °C to °F ] => 68 °F
```

Conversion factors are exact fractions, so conversions do not add rounding errors. Temperatures
in °C and °F are converted correctly, including the offset from zero.

## Install

rustcalc3 needs Rust 1.100 or later.

```
cargo install --path crates/rustcalc3
```

## Use

| Command | Mode |
|---|---|
| `rustcalc3` | interactive, with line editing and history |
| `rustcalc3 '2 + 3 × 4'` | one-shot: prints the value of one statement |
| `rustcalc3 -f script.calc` | script: runs each line of a file (`-` reads stdin) |

Put one-shot expressions in single quotes, because the shell gives special meaning to `*`, `$`,
`#`, `(` and `)`. Run `rustcalc3 --help` for all the options.

Statements in the RC file (`$XDG_CONFIG_HOME/rustcalc3/rc`) run at the start of every session, so
your own variables and functions are always available. `rustcalc3 --init-rc` writes a template.

The [examples/](examples/) folder has scripts that show the main features. Run one with
`rustcalc3 -f examples/physics.calc --echo`.

## Documentation

The [specification](docs/README.md) defines the language and the program. The code follows it,
and its examples are run as tests.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
