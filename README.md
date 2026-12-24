<div align="center">

# rustcalc3

**A command-line calculator that never rounds unless it has to.**

Exact fractions, roots and π · units with checked dimensions · variables and recursive functions

[![CI](https://github.com/George-lewis/rustcalc3/actions/workflows/ci.yml/badge.svg)](https://github.com/George-lewis/rustcalc3/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org)

<img width="850" alt="A rustcalc3 session: exact results, units, the inputs of a result, a function and an error with a hint" src="docs/demo/demo.gif" />

</div>

```
> 0.1 + 0.2 == 0.3
[ 0.1 + 0.2 == 0.3 ] => 1
> sqrt 8 + sqrt 18
[ √(8) + √(18) ] => 5√2 ≈ 7.071067812
> 98.6 degF to degC
[ 98.6 °F to °C ] => 37 °C
> #hyp $a $b = sqrt($a^2 + $b^2)
[ #hyp($a, $b) = √($a² + $b²) ]
> #hyp(3 m, 4 m)
[ #hyp(3 m, 4 m) ] => 5 m
```

## Contents

- [Features](#features)
- [Install](#install)
- [User guide](#user-guide)
  - [Three ways to run it](#three-ways-to-run-it)
  - [The basics](#the-basics)
  - [Variables](#variables)
  - [User functions](#user-functions)
  - [Units and conversion](#units-and-conversion)
  - [Number bases and bits](#number-bases-and-bits)
  - [Complex numbers](#complex-numbers)
  - [Settings](#settings)
  - [The RC file](#the-rc-file)
  - [Colour themes](#colour-themes)
  - [The interactive prompt](#the-interactive-prompt)
  - [Custom prompts](#custom-prompts)
  - [Scripts](#scripts)
  - [Shell quoting](#shell-quoting)
- [How numbers work](#how-numbers-work)
- [Examples](#examples)
- [Documentation](#documentation)
- [License](#license)

## Features

- **Exact numbers.** Fractions, roots, π and e stay exact until the result is printed. Results
  that had to be rounded are marked `≈`. Comparisons of irrational numbers are decided to as many
  digits as needed.
- **Units.** Quantities carry their dimension through every operation. Convert with `to`:
  lengths, times, energy, temperature, angles, data sizes and more.
- **Variables and user functions.** `$name` for variables, `#name` for functions, with recursion,
  `if`, and local bindings with `where` or `{ … }` blocks.
- **Natural input.** Implicit multiplication (`2pi $r`), calls without parentheses (`sqrt 2`), and
  ASCII, Unicode or word forms of operators (`*`, `×`, `times`).
- **Other bases.** Literals and output in any base from 2 to 36 (`0xff`, `0b1010`, `36'zz`,
  `to hex`), and bitwise functions.
- **Complex numbers.** `3 + 4i`, exact where the parts are (`sqrt(3 + 4i)` = `2 + i`), with
  principal values of every function and an optional polar display.
- **Clear errors.** Each error marks the exact place in the input, and suggests a fix when it can.

## Install

### Installers

The installers download a prebuilt binary of the latest release. Rust is not needed.

**Linux and macOS:**

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/George-lewis/rustcalc3/releases/latest/download/rustcalc3-installer.sh | sh
```

**Windows (PowerShell):**

```
powershell -ExecutionPolicy Bypass -c "irm https://github.com/George-lewis/rustcalc3/releases/latest/download/rustcalc3-installer.ps1 | iex"
```

The installers put the `rustcalc3` binary in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on
Windows) and add that folder to your `PATH`. Open a new terminal, then run `rustcalc3 --version`
to check the installation. To update, run the installer again.

There are binaries for Linux (x86_64 and ARM64, glibc or static musl), macOS (Apple Silicon and
Intel) and Windows (x86_64). To download one yourself, with its checksum, go to the
[releases page](https://github.com/George-lewis/rustcalc3/releases). The changes in each release
are in the [changelog](CHANGELOG.md).

### From source

rustcalc3 needs Rust 1.100 or later. Install [Rust](https://www.rust-lang.org/tools/install)
first if you do not have it.

To install the latest code from GitHub:

```
cargo install --git https://github.com/George-lewis/rustcalc3 rustcalc3
```

To build from a clone of the repository:

```
git clone https://github.com/George-lewis/rustcalc3
cd rustcalc3
cargo install --path crates/rustcalc3
```

Both commands put the `rustcalc3` binary in `~/.cargo/bin`. Make sure that folder is on your
`PATH`.

## User guide

The examples in this guide show the prompt `> ` and the output of the interactive mode. The input
is shown again in brackets, as rustcalc3 understood it, then the result after `=>`.

### Three ways to run it

| Command | Mode |
|---|---|
| `rustcalc3` | **interactive**: a prompt with line editing and history |
| `rustcalc3 '2 + 3 * 4'` | **one-shot**: runs one statement, then exits |
| `rustcalc3 -f script.calc` | **script**: runs each line of a file; `-f -` reads stdin |

If stdin is not a terminal, rustcalc3 runs in script mode, so `echo '2^10' | rustcalc3` works
too. Run `rustcalc3 --help` for all the options.

**Output for people and for programs.** One-shot and script mode show each statement with its
result when the output goes to a terminal. When it goes to a pipe or a file, they print only the
plain value: one number with its units, without `≈` or an exact form, ready for another program.

```
$ rustcalc3 '2/3'
[ 2 ÷ 3 ] => ≈ 0.6666666667
$ x=$(rustcalc3 '2/3'); echo $x
0.6666666667
$ rustcalc3 'sqrt 8' | cat
2.828427125
```

`--echo` and `--no-echo` choose one or the other wherever the output goes.

| Option | Effect |
|---|---|
| `--precision N` | show N significant digits (1–1000, default 10) |
| `--format decimal\|fraction` | show exact fractions as decimals or as `p/q` |
| `--exponent`, `--polar`, `--base`, `--units`, `--complex` | other common [settings](#settings), with the same values as `:set` |
| `--set NAME=VALUE` | change any setting, such as `--set call_depth=1000`; can be given more than once |
| `--seed N` | make random numbers repeatable |
| `--time` | show how long each statement took, on stderr (see [Timing](#timing)) |
| `--echo[=auto\|always\|never]`, `--no-echo` | show each statement with its result, or only plain values (default `auto`: echo at a terminal) |
| `--rc FILE`, `--no-rc` | use another RC file, or none |
| `--color auto\|always\|never` | colour output; `NO_COLOR` also turns it off |
| `--theme NAME` | use a colour theme for this run (see [Colour themes](#colour-themes)) |

The exit code is 0 on success, 1 if a statement failed, and 2 for a usage error or a file that
cannot be read.

### The basics

```
> 2 + 3 * 4
[ 2 + 3 × 4 ] => 14
> 2pi * 3
[ 2π × 3 ] => 6π ≈ 18.84955592
> sqrt 2
[ √(2) ] => √2 ≈ 1.414213562
> $ans^2
[ $ans² ] => 2
```

- **Operators:** `+ - * / % ^ !` and comparisons `< <= > >= == !=`. Unicode forms
  (`× ÷ ≤ ≥ ≠`) and words (`plus`, `minus`, `times`, `over`, `mod`, `pow`) also work. The echo
  always shows the Unicode forms, so `3 * pi / 4` is shown as `3π ÷ 4`: a number next to a
  constant or a root is written as in maths.
- **Implicit multiplication:** `2pi`, `3 $x`, `2(1 + 1)`.
- **Function calls:** `sqrt(2)`, or `sqrt 2` for one argument.
- **Functions:** `sqrt cbrt exp ln log log2 hypot`, `sin cos tan asin acos atan atan2` and the
  hyperbolic functions, `abs floor ceil trunc round sign`, `fact max min`, `randi randf`, and
  `if and or not`. A comparison gives 1 or 0, and any non-zero value counts as true.
- **Constants:** `pi` (`π`), `tau` (`τ`), `e` and `phi` (`φ`). All of them are exact.
- **`$ans`** is the result of the last statement.
- **`_`** is the same as `$ans`, and **`_2`**, **`_3`**, … reach further back: `_2` is the result
  before the last. The exact values are kept, so an earlier result shows more digits after
  `:set precision`.
- **`@N`** is the result of statement N, the number the prompt shows in brackets: `@3 * 2`.
  Failed statements, definitions and commands take numbers too, but have no result.
- **Inputs:** in the REPL, a result that used variables or earlier results is followed by their
  values, as `inputs: $r = 2, _ = 2`. `:set show_inputs off` turns this off, and
  `:set show_inputs on` turns it on in scripts.
- **Comments** start with `//`.

A result shown without `≈` is exact. A result with `≈` is rounded for display only. See
[How numbers work](#how-numbers-work).

When a statement has an error, rustcalc3 marks the place and often suggests a fix:

```
> 5 degC to K + 0
error: unexpected `+`
  5 degC to K + 0
              ^
  hint: `to` applies to everything before it; write (5 degC to K) to calculate with the result
```

### Variables

A variable name starts with `$`. Variables keep their exact value and their unit.

```
> $r = 3 cm
[ $r = 3 cm ] => 3 cm
> pi $r^2
[ π × $r² ] => 9π cm² ≈ 28.27433388 cm²
```

`$` (or `:vars`) lists the variables. `:unset $r` removes one, and `:reset` removes all
variables and functions.

### User functions

A function name starts with `#`. Write the parameters after the name, then `=` and the body.

```
> #hyp $a $b = sqrt($s) where $s = $a^2 + $b^2
[ #hyp($a, $b) = √($s) where $s = $a² + $b² ]
> #hyp(3, 4)
[ #hyp(3, 4) ] => 5
```

- `where` names intermediate values. A `{ … }` block does the same over several lines; the last
  item is the result:

  ```
  #range $v $th = {
      $vx = $v cos $th          // horizontal speed
      $vy = $v sin $th
      $t  = 2 $vy / (9.81 m/s^2) // time of flight
      $vx * $t
  }
  ```

  `#range(20 m/s, 45 deg)` gives `≈ 40.77471967 m`.
- Functions can call themselves. `if(c, a, b)` evaluates only the branch it chooses, so recursion
  stops:

  ```
  #fact $n = if($n < 2, 1, $n #fact($n - 1))
  ```

  The default limit is 256 nested calls; `:set call_depth` changes it.
- A function body can read variables. It uses their values at the time of the call.
- `#` (or `:funcs`) lists the functions, and `:unset #hyp` removes one.

### Units and conversion

Write a unit after a number: `3 m`, `9.81 m/s^2`, `20 degC`. Units are checked through every
operation, so a calculation with the wrong dimensions is an error, not a wrong number.
Convert with `to` (or `->`):

```
> 60 mph to km/h
[ 60 mph to km/h ] => 96.56064 km/h
> 3 kg * 9.81 m/s^2 * 10 m to kJ
[ 3 kg × 9.81 m/s² × 10 m to kJ ] => 0.2943 kJ
> 6 mi/gal to km/L
[ 6 mi/gal to km/L ] => ≈ 2.550862245 km/L
> 1 GiB to MB
[ 1 GiB to MB ] => 1073.741824 MB
> 98.6 degF to degC
[ 98.6 °F to °C ] => 37 °C
> 1 m + 1 s
error: cannot add length and time
  1 m + 1 s
  ^^^^^^^^^
```

- **Units:** all SI base and derived units with all prefixes (`km`, `mA`, `GHz`, `kPa`), plus
  litres, tonnes, hectares, bar, eV and Wh; minutes to years; degrees, gradians and turns; inches,
  feet, yards, miles, ounces, pounds, US gallons, quarts, pints, fluid ounces, mph and psi; bits
  and bytes with SI and binary prefixes (`MB`, `GiB`). Long names work too: `5 kilometers`,
  `3 hours`.
- **Exact factors:** every conversion factor is an exact fraction, so conversions add no
  rounding errors.
- **Display:** `to best` picks a suitable unit and prefix, and `to base` gives SI base units:

  ```
  > 10 A * 230 V to best
  [ 10 A × 230 V to best ] => 2.3 kW
  > 5 km/h to base
  [ 5 km/h to base ] => ≈ 1.388888889 m/s
  ```

  `:set units best` makes `best` the default.
- **Multiples:** `3 h to 30 min` gives `6 × 30 min`.
- **Angles:** `sin(30 deg)` is exactly `0.5`, and `90 deg to rad` is `π/2 rad`.
- **Temperature:** `degC` and `degF` (or `°C` and `°F`) are scales, not units, because they do
  not start at zero. Convert a temperature first, then calculate: `(20 degC to K) * 2`.
- **Precedence:** `to` applies to everything before it, so `$a + $b to km` converts the sum.
  Put a conversion in parentheses to use it inside a larger expression.

### Number bases and bits

```
> 0xff + 1
[ 0xff + 1 ] => 0x100
> 255 to bin
[ 255 to bin ] => 0b11111111
> 1/3 to radix 3
[ 1 ÷ 3 to radix 3 ] => 3'0.1
> band(0xff, 0x0f)
[ band(0xff, 0x0f) ] => 0xf
```

- Literals: `0x`, `0o` and `0b` prefixes, or `N'digits` for any base from 2 to 36 (`36'zz`).
- A result keeps the base of its input. `to hex`, `to oct`, `to bin`, `to dec` and `to radix N`
  choose a base; `:set base hex` sets the default.
- `band bor bxor bnot shl shr` work on integers of any size, and negative numbers act as
  two's complement.

### Complex numbers

```
> (1 + 2i) * (3 - i)
[ (1 + 2i) × (3 - i) ] => 5 + 5i
> sqrt(3 + 4i)
[ √(3 + 4i) ] => 2 + i
> e^(i pi)
[ e^(i × π) ] => -1
> abs(3 + 4i)
[ abs(3 + 4i) ] => 5
> sqrt(-4) with complex on
[ √(-4) ] => 2i
  with: compute.complex on
> 1 + i with polar angle
[ 1 + i ] => √2∠45° ≈ 1.414213562∠45°
  with: display.polar angle
```

- `i` is the imaginary unit; `4i` is `4 × i`. The parts stay exact where they can.
- `re`, `im`, `conj`, `arg` and `cis` work on complex numbers, and `abs` gives the size. `sqrt`,
  `exp`, `ln`, `^` and the trigonometric functions give principal values.
- With `complex off` (the default), `sqrt(-4)` and `ln(-1)` stay errors, and the error says how
  to get a complex result. `:set complex on` turns them into complex results.
- Complex numbers have no order: `<` and `max` give an error. `==` and `≠` work.

### Settings

`:config` lists every setting, with its value. A setting that is not at its default also shows
the default and where the value came from: a command-line option, the RC file and its line, or
the session.

<!-- not tested -->
```
> :set precision 20
[ :set precision 20 ] => display.precision = 20
> :config
[ :config ]
  display.precision        = 20          (default 10, from session)
  display.format           = "decimal"
  display.exponent         = "e"
  …
  limits.exact_digits      = 19728
  limits.call_depth        = 256
  …
  session.show_inputs      = "on"
  …
  repl.prompt              = "{@paren}{time} [{@number}{n}{@paren}]{reset} {@hint}{elapsed:100ms}{reset} {@error}{status}{reset}{@result}{ans}{reset} {@keyword}❯{reset} "
```

Each setting has a full name in a namespace, `display.precision`, and a short name,
`precision`; either works. `:set NAME VALUE` (or `:config set`) changes a setting for the
session, `:get NAME` (or `:config get`) shows one setting, or a namespace such as `limits`, with
what it does, and `:config reset [NAME]` puts settings back. On the command line, `--set
NAME=VALUE` changes any setting, and the common ones have options of their own, such as
`--units best`; options win over the RC file.

**`:set` is temporary.** A change lasts until rustcalc3 exits, and nothing is saved. To keep a
setting, put the `:set` line in the [RC file](#the-rc-file); for `repl.prompt` and
`repl.continuation_prompt`, set `prompt` or `continuation_prompt` in the
[config file](#custom-prompts).

To change settings for one statement only, end it with `with` and the settings:

```
> pi with precision 5
[ π ] => π ≈ 3.1416
  with: display.precision 5
> 2/3 + 1/7 with format fraction
[ 2 ÷ 3 + 1 ÷ 7 ] => 17/21
  with: display.format fraction
```

`with` changes only how that result is computed and shown. The value itself is kept exactly.
The `session` and `repl` settings cannot be used after `with`.

| Setting | Values | Default | Effect |
|---|---|---|---|
| `display.precision` | 1–1000 | 10 | significant digits shown |
| `display.format` | `decimal`, `fraction` | `decimal` | show exact fractions as `p/q` |
| `display.exponent` | `e`, `power` | `e` | write scientific notation as `1.5e-7` or `1.5×10⁻⁷` |
| `display.polar` | `off`, `angle`, `exp` | `off` | show complex numbers as `3 + 4i`, `5∠53.13°` or `5 e^(0.927i)` |
| `display.base` | `dec`, `hex`, `oct`, `bin`, 2–36 | `dec` | default output base |
| `display.units` | `written`, `best`, `base` | `written` | default display unit |
| `compute.complex` | `on`, `off` | `off` | give complex results where a real function has none: `sqrt(-4)` = `2i` |
| `compute.compare` | `tolerant`, `strict` | `tolerant` | what to do when a comparison cannot be decided |
| `compute.compare_digits` | 10–10000 | 100 | digits computed before a comparison counts as undecided |
| `limits.exact_digits` | 300–100000000 | 19728 | the most digits of an exact number |
| `limits.call_depth` | 1–1000000 | 256 | how deeply functions may call each other |
| `limits.real_size` | 100–10000000 | 100000 | the most operations in a computed real |
| `limits.real_depth` | 100–10000000 | 10000 | how deeply the operations of a computed real may nest |
| `limits.work_digits` | 100–10000000 | 78913 | the most digits one step of a computed real may work with |
| `limits.written_digits` | 1000–100000000 | 5050446 | the most digits a computed real may need when written out exactly |
| `session.seed` | integer | random | seed for `randi` and `randf` |
| `session.show_inputs` | `on`, `off` | `on` in the REPL, else `off` | after a result, show the values of the variables and earlier results it used |
| `session.timing` | `on`, `off` | `off` | after each expression and assignment, show how long it took (see [Timing](#timing)) |
| `repl.theme` | a theme name | `default` | the colour theme; set it in the config file or with `--theme` |
| `repl.prompt`, `repl.continuation_prompt` | a template | see [Custom prompts](#custom-prompts) | the prompts; `:set prompt "{n}> "` changes it at once |

Other commands: `:help`, `:vars`, `:funcs`, `:unset`, `:reset` (remove all variables and
functions), `:clear` (clear the screen), `:time` (see [Timing](#timing)), `:version`, `:about`
and `:quit` (`:q`).

#### Timing

`:time` in front of a statement runs it and shows how long it took. `:set timing on` (or
`--time`) does the same for every expression and assignment until `:set timing off`.

<!-- not tested -->
```
> :time 2000!
[ 2000! ] => ≈ 3.316275092e5735
  time: 712 µs
> :time :load lib.calc
```

The time covers working out the result and formatting it, but not printing it. It goes to
stderr, so piped output stays the same; in scripts the line is `FILE:LINE: time: 712 µs`. The
prompt can show it too, with `{elapsed}` (see [Custom prompts](#custom-prompts)).

### The RC file

The RC file holds statements that run at the start of every session: interactive, script and
one-shot. Use it for the constants, functions and settings that you always want.

```
// constants I use
$g = 9.80665                 // standard gravity
#fall $t = $g $t^2 / 2       // distance fallen in $t seconds
:set precision 12
```

- **Location:** `$XDG_CONFIG_HOME/rustcalc3/rc`, usually `~/.config/rustcalc3/rc` on Linux. On
  macOS and Windows it is in the usual configuration folder.
- **Create one:** the REPL writes a commented template on its first start, together with the
  config file. `rustcalc3 --init` writes any of the two that are missing;
  `rustcalc3 --init=overwrite` restores the templates and keeps the old files as `.bak`.
- **Other files:** `--rc FILE` or the environment variable `RUSTCALC3_RC` selects another file
  (`--rc` wins). `--no-rc` skips the RC file.
- **Options win:** a setting given as an option, such as `--precision`, overrides a `:set` in
  the RC file.
- **Output:** statements in the RC file print nothing when they succeed. An error is shown as
  `rc:LINE:` with the diagnostic, and the next statement runs.

### Colour themes

Colours come from a theme. Six are built in:

| Theme | For |
|---|---|
| `default` | any terminal |
| `mono` | bold, dim, italic and underline only, with no colours |
| `catppuccin-latte` | light backgrounds, with the [Catppuccin](https://catppuccin.com/palette/) palette |
| `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha` | dark backgrounds, with the Catppuccin palette |

Try one with `--theme`, then choose it in the config file, `~/.config/rustcalc3/config.toml`:

```toml
theme = "catppuccin-mocha"
```

The REPL writes a commented config file on its first start; `rustcalc3 --init` writes it again
if it is missing.

**Make your own.** Save a copy of a built-in theme in the `themes` folder next to the config
file, edit it, and name it in the config file:

```
cd ~/.config/rustcalc3
mkdir -p themes
rustcalc3 --dump-theme > themes/mine.toml        # or --dump-theme=catppuccin-mocha
```

A theme sets a style for each part of the output, such as `result = "bold #a6e3a1"` or
`hint = "bold cyan"`. A style is a list of words: `bold`, `dim`, `italic`, `underline`; a colour
name (`red`, `bright_red`), `#rrggbb` or a number 0–255; `on` and a colour for the background;
or `none`. The dumped file lists every part with a comment. Parts that a theme leaves out keep
their default style. A mistake in a theme or the config file gives a warning, never an error.

The config file is for the terminal program. Calculator statements and `:set` settings go in the
RC file.

### The interactive prompt

- **Help:** `:help` shows examples, the syntax and the commands. `:examples` shows more examples
  by topic, and `:examples units` shows one topic.
- **Editing:** arrow keys, Home and End, and the usual line-editing keys work. Up and Down step
  through history, and Ctrl-R searches it.
- **History:** kept in `$XDG_STATE_HOME/rustcalc3/history` (usually
  `~/.local/state/rustcalc3/history`), up to 1000 entries.
- **Colours while typing:** the line is coloured as you type, with the theme's colours. When
  the cursor is next to a bracket, it and its partner are marked.
- **The prompt** shows the time, the number of the next statement, how long the last statement
  took if it was 100 ms or more, `✗` after an error, and the last result: `14:05:07 [3] 0.667 ❯`,
  or `14:05:07 [4] 1.2 s 0.667 ❯` after a slow statement. You can change it (below).
- **Blocks:** after an open `{`, the prompt shows how many blocks are open, as `1... ❯`, until
  the block is closed.
- **Copy:** `:copy` puts the output of the last statement, without colours, on your clipboard.
  It uses the terminal's OSC 52 clipboard sequence, so it also works over SSH; most terminals
  support it, and tmux needs `set-clipboard on`.
- **Ctrl-C** clears the line, or stops a long calculation. The session is not changed.
- **Ctrl-D** on an empty line, or `:quit`, exits.
- **Ctrl-L**, or `:clear`, clears the screen.

### Custom prompts

Set `prompt` and `continuation_prompt` in the config file. Brace groups add values and styles.
The default prompts are:

```toml
prompt = "{@paren}{time} [{@number}{n}{@paren}]{reset} {@hint}{elapsed:100ms}{reset} {@error}{status}{reset}{@result}{ans}{reset} {@keyword}❯{reset} "
continuation_prompt = "{@paren}{depth}...{reset} {@keyword}❯{reset} "
```

A shorter one:

```toml
prompt = "{dim}{time:%H:%M}{reset} {@hint}{status}{reset}{@result}{ans}{reset} > "
continuation_prompt = "{dim}{depth}...{reset} "
```

gives a prompt like `14:05 0.667 > `, with `✗ ` after an error.

| Group | Shows |
|---|---|
| `{time}`, `{date}` | the local time and date; `{time:%H:%M}` takes a `strftime` format |
| `{n}` | the number of the next statement |
| `{ans}` | the last result in at most 5 columns, rounded to fit: `0.667`, `1.2e5`, `9 cm²`. `{ans:12}` sets the width, `{ans:0}` shows all of it |
| `{status}` | `✗ ` after an error, otherwise nothing; `{status:ERR }` sets the text |
| `{elapsed}` | how long the last statement took; `{elapsed:500ms}` shows it only when it took at least that long |
| `{precision}`, `{format}`, `{base}`, `{units}`, `{compare}` | the settings |
| `{vars}`, `{funcs}`, `{depth}` | how many variables, functions and open blocks there are |
| `{bold green}`, `{#cba6f7}` | a style, in the words of a theme |
| `{@keyword}`, `{@result}` | the style that the current theme gives that part, so the prompt changes with the theme |
| `{reset}` | back to plain text; `{{` and `}}` show braces |

A mistake in a template gives a warning, and the default prompt is used.

### Scripts

A script has one statement on each line; a `{ … }` block can span several lines. All statements
run in one session, so later lines can use earlier variables and functions. An error is reported
as `FILE:LINE:` and the script continues. The exit code is 1 if any statement failed.

At a terminal, each statement is shown with its result, comment lines are copied, and commands
are shown before their output. Into a pipe or a file, only the plain values are written:

```
$ rustcalc3 -f examples/exact.calc
$ rustcalc3 -f data.calc > results.txt
```

**Load a file into a session** with `:load`. It works at the prompt, in scripts, in one-shot
mode and in the RC file. Keep functions and constants in files and load them when you need them:

<!-- not tested -->
```
> :load ~/calc/physics.calc
// Free fall.
[ $g = 9.80665 ] => 9.80665
[ #fall($t) = $g × $t² ÷ 2 ]
loaded /home/me/calc/physics.calc: 2 statements
> #fall(3)
[ #fall(3) ] => 44.129925
```

A relative path starts from the folder of the file that holds the `:load`, so files can load
their neighbours. Errors are reported with the loaded file's name and line, and the rest of the
file still runs.

### Shell quoting

The shell gives special meaning to `*`, `!`, `$`, `#`, `(`, `)`, `{`, `}`, `;` and `'`, so put
one-shot expressions in single quotes:

```
rustcalc3 '2 * (3 + 4)'
rustcalc3 '{ $x = 5 m; $x to ft }'
```

An expression can start with a negative number (`rustcalc3 -5 + 1`). For anything else that
starts with `-`, put `--` first: `rustcalc3 -- '-pi'`.

## How numbers work

Most calculators store every number as a 64-bit float. That gives about 16 digits, and rounding
errors appear as soon as a number has no exact binary form. rustcalc3 does not use floats. Each
value is one of three kinds, and every operation gives the most exact kind it can.

The examples here show statements as rustcalc3 echoes them, with the input in brackets
and the result after `=>`.

### Rationals: exact fractions

A number literal is an exact fraction of two integers of any size. `0.1` is 1/10, not the nearest
binary float. Addition, subtraction, multiplication, division, integer powers and factorials of
rationals are exact.

```
[ 0.1 + 0.2 == 0.3 ] => 1
[ 1 ÷ 3 × 3 == 1 ] => 1
[ 10⁻³⁰ + 1 == 1 ] => 0
```

A rational with more digits than the display precision is shown rounded and marked `≈`. The value
itself is not rounded. `:set format fraction` shows it as a fraction:

```
[ 2 ÷ 3 ] => ≈ 0.6666666667
[ :set format fraction ] => display.format = "fraction"
[ 1 ÷ 7 + 1 ÷ 11 ] => 18/77
```

Exact steps stay exact through a whole calculation. Four steps of Newton's method for √2 give a
fraction, and its error from the true √2 can be calculated:

```
[ #newton($x, $guess, $steps) = if($steps == 0, $guess, #newton($x, ($guess + $x ÷ $guess) ÷ 2, $steps - 1)) ]
[ :set format fraction ] => display.format = "fraction"
[ #newton(2, 1, 4) ] => 665857/470832
[ :set format decimal ] => display.format = "decimal"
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
[ sin(10⁴⁰ × π) ] => 0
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
[ :set precision 50 ] => display.precision = 50
[ π - 3 ] => ≈ 0.14159265358979323846264338327950288419716939937511
```

A float cannot find `sin(10^40)`, because the error in 10^40 is larger than 2π. rustcalc3 can:

```
[ sin(10⁴⁰) ] => ≈ -0.569633401
```

It also shows that e^(π√163) is very close to an integer, but is not one:

```
[ :set precision 35 ] => display.precision = 35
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
[ √(2) + √(3) == √(5 + 2√(6)) ] => ≈ 1
note: decided by comparing 100 digits
```

### Limits instead of hangs

Exact numbers can grow very large. rustcalc3 checks the size of a result before it calculates it,
so a statement that is too large fails at once instead of using all the memory. The error says
how far to raise the limit, for one statement or for the session:

```
> 9000!
error: the result would have about 31682 digits, more than limits.exact_digits allows (19728)
  9000!
  ^^^^^
  hint: 9000! with exact_digits 32000, or :set exact_digits 32000
```

The work to compute digits of a computed real is limited in the same way, by the other
`limits.*` settings. The limits count units of work, not time, so the same input with the same
settings always gives the same result. Ctrl-C stops a long calculation and keeps the session.

There is no `inf` and no `NaN`. An operation with no real result, such as `sqrt(-1)` or a
division by zero, is an error.

## Examples

The [examples/](examples/) folder has scripts that show the main features:

| Script | Shows |
|---|---|
| [exact.calc](examples/exact.calc) | exact arithmetic, roots, π and comparisons |
| [physics.calc](examples/physics.calc) | units and conversions |
| [functions.calc](examples/functions.calc) | recursion, `if` and local bindings |
| [bases.calc](examples/bases.calc) | number bases and bitwise functions |

Run one with `rustcalc3 -f examples/physics.calc`.

## Documentation

The [specification](docs/README.md) defines the language and the program completely. The code
follows it, and the examples in it are run as tests.

Changes in each release are in the [changelog](CHANGELOG.md).

The animation at the top is made with [VHS](https://github.com/charmbracelet/vhs) from
[docs/demo/demo.tape](docs/demo/demo.tape). To make it again, install VHS, `ttyd` and `ffmpeg`,
then run `cargo build --release && vhs docs/demo/demo.tape` from the repository root.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
