# rustcalc3

A command-line calculator with exact numbers, units and user functions.

```
> 0.1 + 0.2 == 0.3
[ 0.1 + 0.2 == 0.3 ] => 1
> sqrt 8 + sqrt 18
[ √(8) + √(18) ] => 5√2 ≈ 7.071067812
> sin(30°)
[ sin(30°) ] => 0.5
> 5 km/h × 3 h
[ 5 km/h × 3 h ] => 15 km
> #ke $m $v = $m $v^2 / 2
[ #ke($m, $v) = $m × $v^2 ÷ 2 ]
> #ke(1200 kg, 100 km/h) to kJ
[ #ke(1200 kg, 100 km/h) to kJ ] => ≈ 462.962963 kJ
> 37 °C to °F
[ 37 °C to °F ] => 98.6 °F
> 255 to hex
[ 255 to hex ] => 0xff
> 2 × pie
error: unknown name `pie`
  2 × pie
      ^^^
  hint: did you mean `pi`?
```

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
