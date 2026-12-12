# 3. Semantics

## 3.1 Numbers

- Every value is an IEEE 754 binary64 number (`f64`).
- Arithmetic follows IEEE 754: `1 ÷ 0` is `inf`, `0 ÷ 0` is `NaN`, overflow gives `±inf`. These are
  ordinary values. They can be stored in variables and passed to functions.
- Builtins defined only on a discrete or bounded domain (for example factorial and `randi`)
  report a **domain error** for inputs outside that domain. They do not return a made-up value
  (§4).
- The core MUST NOT panic for any input values, including `NaN`, `±inf` and `-0`.

## 3.2 Number formatting

### 3.2.1 Result format

Results, variable values and list output use the **result format**. It depends on the setting
`precision` *P*: significant digits, from 1 to 17, default 10.

1. `NaN` is shown as `NaN`, and the infinities as `inf` and `-inf`.
2. Zero, including `-0`, is shown as `0`.
3. Otherwise, round the value to *P* significant digits (exact decimal value, ties to even). Call
   the result *r*.
4. If 1e-6 ≤ |*r*| < 1e15, show *r* in fixed notation. Otherwise show it in scientific notation:
   `<mantissa>e<exponent>`, where the mantissa has one digit before the point and the exponent
   has a `-` if it is negative, no `+` and no leading zeros.
5. Remove trailing zeros after the decimal point, then remove a trailing `.`.

| Value | Shown (*P* = 10) |
|---|---|
| 14 | `14` |
| 0.1 + 0.2 | `0.3` |
| 2/3 | `0.6666666667` |
| 1e-5 | `0.00001` |
| 1.5e-7 | `1.5e-7` |
| 2^60 | `1.152921505e18` |
| 1234567890 | `1234567890` |
| 123456789012 | `123456789000` |
| -0 | `0` |

### 3.2.2 Literal format

The echo (§2.7) shows number literals in the **literal format**: the shortest decimal string that
parses back to the same binary64 value. It uses the same fixed/scientific thresholds and the same
exponent style as §3.2.1, with no precision limit. Examples: `0.1`, `1000`, `1e20`, `1.5e-7`.

## 3.3 Evaluation

- An expression evaluates to one number. Operands and arguments are evaluated **left to right**.
  The order can be observed through the random builtins (§3.8).
- The exceptions are `if`, `and` and `or` (§4.2.1). `if(c, a, b)` evaluates `c` first, then
  **only** the branch it chooses. `and` and `or` evaluate their second argument only when the
  first one does not decide the result.
- The meaning of each operator and builtin function is given in §4.
- A name is resolved when evaluation reaches it:
  - `$name` — first a parameter of the function being evaluated, if there is one (§3.6.3); then
    a session variable. Otherwise the error is *unknown variable*.
  - `#name` — a session function. Otherwise the error is *unknown function*.
  - Builtin words were already resolved by the lexer (§2.2.4).
- **Atomic statements.** If a statement fails, the session MUST be exactly as it was before the
  statement. No variable, function or `$ans` changes. The random number generator is the only
  exception: it MAY have advanced.

## 3.4 Variables

- `$name = expr` evaluates `expr` in the current session, then binds `name` to the result. It
  creates the variable or replaces its value.
- Inside `expr`, `$name` refers to the **old** value: `$n = $n + 1` increments. If `$n` is not
  defined, this is an *unknown variable* error.
- Variables and functions are separate namespaces: `$area` and `#area` can both exist. Builtin
  names are a third namespace: `$pi` is an ordinary variable and does not hide the constant `pi`.
- `$ans` is reserved (§3.5). Assigning to it is a *reserved name* error.
- `:unset` removes variables and functions; `:clear` removes all of them (§3.9).

```
> $n = 1
[ $n = 1 ] => 1
> $n = $n + 1
[ $n = $n + 1 ] => 2
> $pi = 3
[ $pi = 3 ] => 3
> pi - $pi
[ π - $pi ] => 0.1415926536
```

## 3.5 `$ans`

- After each successful **expression** statement or **variable assignment**, `$ans` is set to
  its result.
- Definitions, list commands and failed statements do not change `$ans`.
- Before the first result of the session, `$ans` is undefined. Using it is an *unknown variable*
  error with the hint "no result yet".
- `$ans` appears in the variable list like any other variable.

```
> 6 × 7
[ 6 × 7 ] => 42
> $ans + 1
[ $ans + 1 ] => 43
> $ans + 1
[ $ans + 1 ] => 44
```

## 3.6 User functions

### 3.6.1 Definition

`#name $p1 … $pn = body` stores the function `name` with its parameters and body. The body is
parsed at definition time (syntax errors are reported then), and kept as a tree together with its
source text. Its names are **not** resolved yet. If the function already exists, the definition
replaces it, and the number of parameters can change.

Defining a function prints its signature and the rendered body, but no value:

```
> #hyp $a $b = sqrt($a^2 + $b^2)
[ #hyp($a, $b) = √($a^2 + $b^2) ]
```

### 3.6.2 Calls

A call `#f(a1, …, ak)`, `#f a1` or `#f`:

1. evaluates the arguments left to right, in the **caller's** scope;
2. checks that *k* equals the number of parameters. Otherwise it is an *arity* error at the call;
3. evaluates the body with the parameters bound to the argument values (§3.6.3).

Functions are late-bound. A body can refer to functions and variables that do not exist yet, as
long as they exist when the call happens:

```
> #total $x = #tax($x) + $x
[ #total($x) = #tax($x) + $x ]
> #tax $x = $x × $rate
[ #tax($x) = $x × $rate ]
> $rate = 0.13
[ $rate = 0.13 ] => 0.13
> #total 100
[ #total(100) ] => 113
```

### 3.6.3 Scope

The body of a function sees:

1. its own parameters;
2. session variables, with their values at the moment of the call.

It does **not** see the parameters of the function that called it. A parameter hides a session
variable with the same name.

```
> $x = 10
[ $x = 10 ] => 10
> #f $x = $x + 1
[ #f($x) = $x + 1 ]
> #f 1
[ #f(1) ] => 2
> #g = $y
[ #g() = $y ]
> #h $y = #g
[ #h($y) = #g() ]
> #h 5
error: unknown variable `$y`
  in #g: $y
         ^^
  called from #h: #g
                  ^^
  called from input: #h 5
                     ^^^^
```

### 3.6.4 Recursion

A function can call itself, directly or through other functions. The call depth is limited by
the setting `max_depth`, default 256. A call past that limit is a *recursion limit* error, with
the call trace shortened (§6). The implementation MUST NOT overflow the native stack below this
limit, or at it.

To end, recursion needs `if` (§4.2), which evaluates only the branch it chooses:

```
> #fact2 $n = if($n <= 1, 1, $n #fact2($n - 1))
[ #fact2($n) = if($n ≤ 1, 1, $n × #fact2($n - 1)) ]
> #fact2 5
[ #fact2(5) ] => 120
```

## 3.7 Session state

The session holds:

| Item | Contents |
|---|---|
| variables | map from name to value, including `$ans` once it is set |
| functions | map from name to (parameters, body tree, body source) |
| settings | `precision`, `max_depth` |
| rng | the random number generator (§3.8) |

The list commands print entries **sorted by name**, in Unicode code point order:

```
> $b = 2
[ $b = 2 ] => 2
> $a = 1
[ $a = 1 ] => 1
> $
[ $a => 1 ]
[ $ans => 1 ]
[ $b => 2 ]
> #
No functions
```

The text for an empty list is `No variables` or `No functions`.

## 3.8 Randomness

- Each session has one random number generator. By default it is seeded from OS entropy. The CLI
  can set a fixed seed (`--seed N`, §5).
- With a fixed seed, the same statements MUST give the same results, within one version of
  rustcalc3. The algorithm is not part of the spec and can change between versions.

## 3.9 Commands

Commands (§2.5.1) manage the session. They do not compute values and never change `$ans`. Like
every other statement, a command is atomic: if it fails, nothing changes.

| Command | Arguments | Effect | Output |
|---|---|---|---|
| `:help` | none | — | a short help text (content is not specified) |
| `:quit`, `:q` | none | REPL: exit with code 0. Script or RC file: stop reading that file | none |
| `:vars` | none | same as `$` | the variable list |
| `:funcs` | none | same as `#` | the function list |
| `:unset` | one or more `$var` / `#func` | removes each one. All must exist; otherwise the error is *unknown variable* / *unknown function* and nothing is removed | `Removed $x, #f` |
| `:clear` | none | removes all variables (including `$ans`) and all functions | `Cleared` |
| `:set` | none | — | one `name = value` line per setting |
| `:set` | `precision N` | sets *P* (1–17) | `precision = N` |
| `:set` | `max_depth N` | sets the recursion limit (1–10000) | `max_depth = N` |
| `:set` | `seed N` | seeds the random number generator again (§3.8) | `seed = N` |

`:set` with no arguments lists `precision`, `max_depth` and `seed`. The `seed` line shows
`seed = random` if no seed was set.

Problems with commands are reported as *unknown command* (with a "did you mean" hint) and
*invalid argument* (§6).

```
> $a = 1
[ $a = 1 ] => 1
> :unset $a
Removed $a
> :set precision 4
precision = 4
> pi
[ π ] => 3.142
> :frobnicate
error: unknown command `:frobnicate`
  :frobnicate
  ^^^^^^^^^^^
```
