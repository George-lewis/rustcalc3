# 3. Semantics

## 3.1 Numbers

Every value is a **real number**, which can carry a physical unit (a *quantity*, chapter 7). The
rest of this chapter describes the number part. There is no `inf`, no `NaN` and no negative zero. An operation
that has no real result is a **domain error** (§4), never a special value.

A value is held internally in one of three **kinds**. The kind is not visible, except in how the
value is displayed (§3.2):

| Kind | Holds | Examples |
|---|---|---|
| **rational** | an exact fraction *p*/*q* of arbitrary-size integers | `14`, `0.1` (= 1/10), `2/3`, `171!` |
| **form** | an exact rational coefficient times one **recognised constant** (§3.1.2) | `2π`, `2√2`, `π/2`, `e^2`, `3 ln(2)` |
| **computed real** | any other real, as a procedure that produces as many correct digits as are asked for | `sin 1`, `π - 3`, `√2 + √3` |

- Number literals and builtin constants are exact: a literal is a rational, and `π`, `τ` and `e`
  are forms.
- Every operation produces the most exact kind it can, by the rules in §3.1.1. A result is never
  less exact than necessary.
- **Size limit.** The numerator and denominator of a rational, and of the coefficient of a form,
  are limited to `limits.exact_digits` decimal digits (default 19,728, the digits of 2^65536;
  §3.9.1). The check is made in bits: *d* digits allow ⌈*d*·log₂10⌉ bits. An operation whose
  result could pass the limit is a *size limit* error. The check MUST happen **before** the
  result is computed, from the sizes of the operands, so that `2^2^30` fails at once instead of
  using all memory.
- **Work limit.** Computing digits of a computed real can take very long even when few digits are
  needed (deep nesting such as `sin(sin(…))`). So the work is limited, in units of work, never
  time (G7). Each limit is a setting (§3.9.1):

  | Limit | Setting | Default |
  |---|---|---|
  | operations a computed real is built from (nodes, counting shared parts once) | `limits.real_size` | 100,000 |
  | nesting depth of a computed real | `limits.real_depth` | 10,000 |
  | working precision of any single step | `limits.work_digits` | 78,913 digits (2^18 bits) |
  | a computed real's value written out as an exact number (to compare it with a nonzero number, round it to an integer, take its sine, or show it in full in another base) | `limits.written_digits` | 5,050,446 digits (2^24 bits) |

  An operation whose result would pass the first two limits, or a computation that would need a
  step past the last two, is a *too complex* error (§6.1). A value past the last limit can still
  be shown to P digits: `31^(pi*1e12)` → `≈ 9.58281635e4685250941194`. The statement fails and
  nothing changes (§3.3). With the same settings, the same input always gives the same result.
- **Raising a limit.** The message of an error from a limit names the setting. A hint gives a
  value that lets the statement go further: the digits the result needs, rounded up to two
  significant digits, when they are known, and twice the current value otherwise. For a statement
  of at most 40 characters without `with`, the hint shows the statement with `with` first:
  `hint: 9000! with exact_digits 32000, or :set exact_digits 32000`. For another statement it is
  `` hint: :set exact_digits 32000, or `with exact_digits 32000` for one statement ``. A limit at
  the top of its range, or a need past the top, gets a hint that says so instead:
  `hint: that is more than limits.exact_digits can be set to (100000000)`.
- The core MUST NOT panic, and MUST NOT overflow the stack, for any value. That includes computed
  reals built from long chains of operations, up to the highest values of the limits.

### 3.1.1 Exactness rules

| Operation | Result |
|---|---|
| `+ - × ÷ %` on rationals; `^` with a rational base and an integer exponent; `!` | rational |
| `×`, `÷` of a form by a rational | form (`2 × π` = `2π`) |
| `÷` of two forms with the same constant | rational (`τ ÷ π` = 2) |
| `×` of two square-root forms | rational or form (`√2 × √2` = 2, `√2 × √3` = `√6`) |
| `sqrt` of a rational *r* ≥ 0 | rational if *r* is a perfect square; otherwise the form *a*√*n* with *n* square-free (`√8` = `2√2`, `√(9/2)` = `3√2/2`) |
| `^` of a form by an integer *n* | rational, form or computed real: `√2^2` = 2, `√2^3` = `2√2`, `(e^r)^n` = `e^(rn)`, `(2π)^1` = `2π`; other powers of π and `ln` forms (`π^2`) are computed reals |
| `^` with a rational base and a rational exponent *p*/*q* | rational if the result is rational (`8^(2/3)` = 4); otherwise a form if *q* = 2; otherwise a computed real |
| `exp` of a rational *r*; `ln` of a rational *r* > 0 | the form `e^r`; the form `ln(r)` (`exp 0` = 1 and `ln 1` = 0 are rational) |
| `exp(ln r)`, `ln(e^r)` | rational *r* |
| `sin cos tan` of a rational multiple of π whose denominator is 1, 2, 3, 4 or 6 | rational or form, from the exact table (`sin(π/6)` = 1/2, `cos(π/4)` = `√2/2`, `tan(π/3)` = `√3`) |
| `asin acos atan` of a value in that table | a form *c*π (`asin(1/2)` = `π/6`) |
| `floor ceil trunc round abs sign max min` and comparisons on exact kinds | exact (rational, or one of the arguments) |
| anything else | computed real |

`+` and `-` between a form and a rational, or between forms with different constants, give a
computed real (`π - 3`, `√2 + √3`). The table can be extended in later versions. An extension
makes results more exact, but never changes their value.

### 3.1.2 Recognised constants

| Constant | Conditions | Shown as |
|---|---|---|
| π | — | `π` |
| √*n* | integer *n* ≥ 2, square-free | `√n` |
| *e*<sup>*r*</sup> | rational *r* ≠ 0 | `e` for *r* = 1; `e^n` for an integer *n* (`e^2`, `e^-1`); otherwise `e^(p/q)` (`e^(1/2)`, `e^(-1/3)`), never a decimal |
| ln *n* | integer *n* ≥ 2 that is not a perfect power | `ln(n)`; `ln(r)` for other rationals is reduced where possible (`ln 4` = `2 ln(2)`, `ln(1/2)` = `-ln(2)`), otherwise it is a computed real |

`τ` is the form `2π`. `φ` = (1 + √5)/2 is a computed real, because it is a sum.

### 3.1.3 Decisions and tolerance

Some operations must **decide** something about a value:

- comparisons (`<`, `==`, …);
- the truth of a value in `if`, `and`, `or` and `not` (is it zero?);
- `floor ceil trunc round sign %`, `max` and `min`;
- integer checks (`fact`, the bitwise functions, `randi`);
- domain checks (is the divisor zero? is the argument of `sqrt` negative?);
- rounding for display (§3.2).

For rationals and forms the decision is exact. For a computed real, digits are computed until the
decision is certain. **If the two sides still agree to `compare_digits` significant digits
(default 100), the decision cannot be made by computing digits.** This happens when two
expressions are equal but the exact rules (§3.1.1) cannot show it, as in
`√2 + √3 == √(5 + 2√6)`. "Agree to *N* digits" means
|*a* − *b*| ≤ 10<sup>−*N*</sup> · max(1, |*a*|, |*b*|). Then the setting `compare` (§3.9)
decides what happens:

- **`tolerant`** (default): the two sides are treated as **equal**, and the result is marked
  **approximately decided**:
  - `==` gives 1, `<` gives 0, `≤` gives 1, and `floor(√2^2)` gives 2;
  - a divisor that agrees with 0 is a *domain* error (division by zero), so dividing by a tiny,
    unproven value never produces a huge meaningless result;
  - the mark is **contagious**. Any value computed from a marked value is also marked, and so is
    the result of an `if`, `and` or `or` whose choice depended on one;
  - a marked result is shown with `≈`, followed by a note (§6.4).
- **`strict`**: the operation is an *undecidable* error (§6.1).

The limit is counted in digits, not time, so results are deterministic (G7). `compare_digits` is
independent of the display precision.

## 3.2 Number formatting

### 3.2.1 Result format

Results, variable values and list output use the **result format**. It depends on the setting
`precision` *P*: significant digits, from 1 to 1000, default 10. A value is shown in one of
these shapes:

| Shape | When | Example |
|---|---|---|
| `<decimal>` | a rational whose exact decimal value has at most *P* significant digits, and that is not marked approximately decided (§3.1.3) | `14`, `0.25`, `0.3`, `-2` |
| `≈ <decimal>` | any other rational, any computed real, or any marked value | `≈ 0.6666666667`, `≈ 0.8414709848` |
| `<form> ≈ <decimal>` | a form | `2√2 ≈ 2.828427125`, `π/2 ≈ 1.570796327` |

So **a value shown without `≈` is exactly the value shown.**

`<decimal>` is built as follows:

1. Round the value to *P* significant digits, rounding to nearest with ties to even. For a computed
   real, compute enough digits to round correctly. If that cannot be decided within
   `compare_digits` (the value is extremely close to a rounding boundary), round as if it were
   on the boundary, and mark the value.
2. If 1e-6 ≤ |*r*| < 1e15, show the rounded value *r* in fixed notation. Otherwise use
   scientific notation `<mantissa>e<exponent>`. The mantissa has one digit before the point. The
   exponent has a `-` when it is negative, and no `+` or leading zeros. With `:set exponent
   power` (§3.9), the exponent is written as a power of ten in superscript,
   `<mantissa>×10<exponent>`: `1.5×10⁻⁷` in place of `1.5e-7`.
3. Remove trailing zeros after the decimal point, then a trailing `.`.

`<form>` is the coefficient *c* = *p*/*q* followed by the constant *K* (§3.1.2):

- if *c* = 1, just `K`; if *c* = −1, `-K`;
- if *c* is an integer, then `cK` (`2π`, `-3√2`), with a space before `K` when *K* starts with
  a letter (`3 e^2`, `2 ln(2)`);
- otherwise `pK/q`, leaving out *p* when it is 1 (`π/3`, `2π/3`, `√2/2`, `-√3/2`, `25π/4`). The
  coefficient is never a decimal, so `π/2` is not shown as `0.5π`.

A form shown this way is valid input, and it reads back as the same value.

**Fraction display.** With `:set format fraction` (§3.9), a rational that is not an integer is
shown as `p/q`, and an integer is shown in full, without `≈`: `1/3`, `-7/2`, all 310 digits of
`171!`. Forms and computed reals are unchanged.

| Value | Shown (*P* = 10, `format decimal`) |
|---|---|
| 14 | `14` |
| 0.1 + 0.2 | `0.3` |
| 2/3 | `≈ 0.6666666667` |
| 1e-5 | `0.00001` |
| 1.5e-7 | `1.5e-7` |
| 2^60 | `≈ 1.152921505e18` |
| 1234567890 | `1234567890` |
| 123456789012 | `≈ 123456789000` |
| 171! | `≈ 1.24101807e309` |
| √8 | `2√2 ≈ 2.828427125` |
| π/2 | `π/2 ≈ 1.570796327` |
| sin 1 | `≈ 0.8414709848` |

### 3.2.2 Literal format

Number literals are exact decimals. The echo (§2.7) shows them in the **literal format**: the exact
value, using the fixed/scientific thresholds and exponent style of §3.2.1, with no rounding, no
`_`, and no leading or trailing zeros that carry no value. Examples: `10.` → `10`,
`1_000` → `1000`, `1e3` → `1000`, `0.50` → `0.5`, `1e20` → `1e20`, `1.5e-7` → `1.5e-7`.

### 3.2.3 Other bases

A dimensionless value can carry an **output base**, like a quantity carries a display unit
(§7.1). The base never changes the number; it only changes how the value is shown.

- **Set by literals.** `0x…` gives base 16, `0o…` base 8, `0b…` base 2 and `R'…` base *R*. A
  decimal literal carries no base.
- **Set by `to`.** `to hex`, `to oct`, `to bin` and `to radix N` (§7.7) set the base, and `to dec`
  sets base 10. The base stays with the value: after `$m = 255 to hex`, `$m` is shown as `0xff`.
- **Kept by arithmetic.** `+ - × ÷ %`, juxtaposition, prefix `-`, `^`, `!`, `abs`, `max`, `min`,
  `hypot`, the rounding functions, `randi`, `randf` and the bitwise functions (§4.2.6) give their
  result the base of the **first operand, left to right, that has one**: `0xff + 1` → `0x100`,
  `2 × 0x10` → `0x20`, `0b1010 + 0xf` → `0b11001`.
- **Dropped** by comparisons, `and`, `or`, `not`, `sign`, and by the functions that need a plain
  number (§7.6, `sin`, `ln`, `sqrt`, …): their result has no base. `if` returns the chosen branch
  with its base.
- **Not combined with units.** A value with units has no base: `0x10 KiB` is shown as `16 KiB`.
- **Which base is used for display:** the value's own base, otherwise the session setting `base`,
  otherwise decimal.

The session setting **`base`** (`:set base hex|oct|bin|dec|N`, default `dec`) is the default
output base. When it is not `dec`:

- every dimensionless result without a base of its own, and every such value in the variable
  list, is shown in that base;
- a value's own base (from a literal or `to`) overrides it: `255 to dec` is shown as `255`;
- results with units are still shown in decimal, because base output needs a dimensionless value;
- **input does not change.** `10` is always ten. Other bases are typed only with a prefix or
  radix (§2.2.2). This avoids the `bc` trap, where after `ibase=16` the input `10` means 16;
- the echo does not change.

```
> :set base hex
[ :set base hex ] => display.base = "hex"
> 255
[ 255 ] => 0xff
> 10 + 0x10
[ 10 + 0x10 ] => 0x1a
> 255 to dec
[ 255 to dec ] => 255
> 3 m
[ 3 m ] => 3 m
> :set base 7
[ :set base 7 ] => display.base = 7
> 255
[ 255 ] => 7'513
```

| Target | Base | Integer shown as | Non-integer shown as |
|---|---|---|---|
| `to hex` | 16 | `0xff` | `16'ff.8` |
| `to oct` | 8 | `0o377` | `8'377.4` |
| `to bin` | 2 | `0b11111111` | `2'0.1` |
| `to radix N` (2 ≤ *N* ≤ 36) | *N* | `N'digits` (`0x`/`0o`/`0b` for 16/8/2) | `N'digits.digits` |
| `to dec` | 10 | the normal result format (§3.2.1) | the normal result format |

- Every form in the table reads back as the same value.
- Digits above 9 are shown in **lowercase**.
- Negative values use sign and magnitude: `-255 to hex` → `-0xff`. There is no two's complement.
- **Integers** are shown with all their digits, exactly. There is no scientific notation in
  other bases.
- **Non-integers.** If the value terminates in base *N* (it is rational and every prime factor of
  its denominator divides *N*) and the digits fit in *P* significant base-*N* digits, it is shown
  exactly. Otherwise it is rounded correctly to *P* significant base-*N* digits (§3.2.1), trailing
  zeros are removed, and it is marked with `≈`: `0.1 to bin` → `≈ 2'0.0001100110011`. Forms are
  shown only as digits: `π to hex` → `≈ 16'3.243f6a888`.
- `N` in `to radix N` MUST be an integer literal from 2 to 36. Otherwise the error is *invalid
  argument*.
- A base conversion needs a dimensionless value (chapter 7). Otherwise the error is *invalid
  conversion*.

```
> 0xff + 1
[ 0xff + 1 ] => 0x100
> $m = 255 to hex
[ $m = 255 to hex ] => 0xff
> $m / 2
[ $m ÷ 2 ] => 16'7f.8
> $m == 255
[ $m == 255 ] => 1
> $m to dec
[ $m to dec ] => 255
> 255 to hex
[ 255 to hex ] => 0xff
> 0b1010 × 3 to bin
[ 0b1010 × 3 to bin ] => 0b11110
> 255 to radix 7
[ 255 to radix 7 ] => 7'513
> 0x1e5
[ 0x1e5 ] => 0x1e5
> 0x1e5 to dec
[ 0x1e5 to dec ] => 485
> 36'zz
[ 36'zz ] => 36'zz
> 36'zz + 0
[ 36'zz + 0 ] => 36'zz
> 0 + 36'zz to dec
[ 0 + 36'zz to dec ] => 1295
> 0.5 to bin
[ 0.5 to bin ] => 2'0.1
> 1/3 to radix 3
[ 1 ÷ 3 to radix 3 ] => 3'0.1
> -255 to hex
[ -255 to hex ] => -0xff
> 2^64 - 1 to hex
[ 2⁶⁴ - 1 to hex ] => 0xffffffffffffffff
> 0xff.8
error: malformed number `0xff.8`
  0xff.8
  ^^^^^^
> 0b102
error: malformed number `0b102`
  0b102
  ^^^^^
> 3 m to hex
error: cannot show a value with units in another base
  3 m to hex
  ^^^^^^^^^^
```

## 3.3 Evaluation

- An expression evaluates to one value (§3.1, §7.1). Operands and arguments are evaluated **left to right**.
  The order can be observed through the random builtins (§3.8).
- The exceptions are `if`, `and` and `or` (§4.2.1). `if(c, a, b)` evaluates `c` first, then
  **only** the branch it chooses. `and` and `or` evaluate their second argument only when the
  first one does not decide the result.
- The meaning of each operator and builtin function is given in §4.
- A name is resolved when evaluation reaches it:
  - `$name` — first a parameter of the function being evaluated, if there is one (§3.6.3); then
    a local of the statement or function body (§3.6.5); then a session variable. Otherwise the
    error is *unknown variable*.
  - `#name` — a session function. Otherwise the error is *unknown function*.
  - Builtin words and unit words were already resolved by the lexer (§2.2.4).
- **Atomic statements.** If a statement fails, the session MUST be exactly as it was before the
  statement. No variable, function or `$ans` changes. The random number generator is the only
  exception: it MAY have advanced.

## 3.4 Variables

- `$name = body` evaluates the body (an expression, with optional local bindings, §3.6.5) in the
  current session, then binds `name` to the result. It creates the variable or replaces its value.
- Inside the body, `$name` refers to the **old** value: `$n = $n + 1` increments. If `$n` is not
  defined, this is an *unknown variable* error.
- Variables and functions are separate namespaces: `$area` and `#area` can both exist. Builtin
  names are a third namespace: `$pi` is an ordinary variable and does not hide the constant `pi`.
- `$ans` is reserved (§3.5). Assigning to it is a *reserved name* error.
- `:unset` removes variables and functions; `:reset` removes all of them (§3.9).

```
> $n = 1
[ $n = 1 ] => 1
> $n = $n + 1
[ $n = $n + 1 ] => 2
> $pi = 3
[ $pi = 3 ] => 3
> pi - $pi
[ π - $pi ] => ≈ 0.1415926536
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

**Earlier results.** The session also keeps the last 1000 results, the values that `$ans` was
set to, in order. `_N` is the result N results back: `_1` is the last one, the same as `$ans`,
`_2` the one before it, and so on. `_` is the same as `_1`.

- What is kept is the value, not its text, so an earlier result loses no precision: after
  `:set precision 30`, an earlier `sin(1)` shows 30 digits.
- Results are counted when `_N` is evaluated. Inside a function body, that is when the function
  is called.
- `_N` cannot be assigned, and it is not in the variable list.
- `_0`, or an N past the earliest result kept, is an *unknown variable* error (§6.1).
- `:reset` forgets the earlier results, as it removes `$ans`.
- The echo shows `_` and `_N` as written.

**Statement numbers.** The session numbers its statements from 1. Every statement that is not
empty (§2.1) takes the next number, whether it succeeds or fails: expressions, assignments,
definitions and commands, and the statements of the RC file and of loaded files (§5.11). `:reset`
does not reset the numbers. The REPL prompt can show the next number (`{n}`, §5.10.1).

`@N` is the result of statement N, from the same 1000 results that `_N` uses. It has the same
rules as `_N`: no precision is lost, it is read when it is evaluated, it cannot be assigned, and
the echo shows it as written. It is an *unknown variable* error (§6.1) when statement N has no
result (it failed, or was not an expression or assignment), has not run yet, is older than the
results kept, or was before a `:reset`.

```
> 6 × 7
[ 6 × 7 ] => 42
> _ + 1
[ _ + 1 ] => 43
> _2 × 2
[ _2 × 2 ] => 84
> _5
error: no result `_5`
  _5
  ^^
  hint: there are only 3 results so far
> @1 + @3
[ @1 + @3 ] => 126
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
[ #hyp($a, $b) = √($a² + $b²) ]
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
2. its own locals (§3.6.5);
3. session variables, with their values at the moment of the call.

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
the setting `limits.call_depth`, default 256. A call past that limit is a *recursion limit*
error, with the call trace shortened (§6) and a hint to raise the limit (§3.1). The
implementation MUST NOT overflow the native stack at any value of the limit, up to its highest,
1,000,000.

To end, recursion needs `if` (§4.2), which evaluates only the branch it chooses:

```
> #fact2 $n = if($n <= 1, 1, $n #fact2($n - 1))
[ #fact2($n) = if($n ≤ 1, 1, $n × #fact2($n - 1)) ]
> #fact2 5
[ #fact2(5) ] => 120
```

### 3.6.5 Local bindings

A `where` clause or a block (§2.5.2) names intermediate values. The two forms mean the same thing;
`body where b1, …, bn` is the same as `{ b1; …; bn; body }`.

- **When.** The bindings are evaluated **in order, all of them, before the result expression**,
  each exactly once per evaluation of the body. In a function, that is once per call. In an
  assignment or expression statement, once.
- **Scope.** A binding's expression sees the parameters, the locals bound before it, and session
  variables. The result expression also sees every local. A local hides a session variable with
  the same name. Locals are not visible in functions that are called from the body (§3.6.3 still
  applies).
- **Lifetime.** Locals disappear when the evaluation ends. They are never stored in the session,
  never listed by `$`, and never set `$ans`. Only the statement's result sets `$ans`.
- **Immutability.** A local is bound once and never changes. There are no loops.
- **Atomicity.** As for any statement (§3.3): if a binding or the result fails, nothing changes.
- **Errors** inside a binding are reported at the binding's expression, with the call trace (§6.2).

```
> #hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2
[ #hyp($a, $b) = √($s) ÷ $s where $s = $a² + $b² ]
> #hyp(3, 4)
[ #hyp(3, 4) ] => 0.2
> #roll = $r + $r where $r = randi(1, 6)
[ #roll() = $r + $r where $r = randi(1, 6) ]
> $area = π $r^2 where $r = 2.5
[ $area = π × $r² where $r = 2.5 ] => 25π/4 ≈ 19.63495408
> $r
error: unknown variable `$r`
  $r
  ^^
> (3 + sqrt $d) / 4 where $d = (-3)^2 - 4 × 2 × (-5)
[ (3 + √($d)) ÷ 4 where $d = (-3)² - 4 × 2 × (-5) ] => 2.5
> #range $v $th = {
...     $vx = $v cos $th
...     $vy = $v sin $th
...     $t  = 2 $vy / (9.81 m/s²)
...     $vx × $t
... }
[ #range($v, $th) = { $vx = $v × cos($th); $vy = $v × sin($th); $t = 2 × $vy ÷ (9.81 m/s²); $vx × $t } ]
> #range(20 m/s, 30°)
[ #range(20 m/s, 30°) ] => (20000√3/981) m ≈ 35.31194307 m
> $a where $a = $b, $b = 1
error: local `$b` is used before it is bound
  $a where $a = $b, $b = 1
                ^^
  hint: move the binding of $b earlier
> #f $x = $x where $x = 1
error: `$x` is already a parameter
  #f $x = $x where $x = 1
                   ^^
```

## 3.7 Session state

The session holds:

| Item | Contents |
|---|---|
| variables | map from name to value, including `$ans` once it is set |
| functions | map from name to (parameters, body tree, body source) |
| settings | the settings of §3.9.1, with the source of each value (§3.9.2) |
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
  can set a fixed seed (`--seed N`, §5), and `:set seed N` sets one in a session; `:set seed random`
  seeds it from OS entropy again.
- With a fixed seed, the same statements MUST give the same results, within one version of
  rustcalc3. The algorithm is not part of the spec and can change between versions.

## 3.9 Commands

Commands (§2.5.1) manage the session. They do not compute values and never change `$ans`
themselves. Like every other statement, a command is atomic: if it fails, nothing changes.
`:load` is the exception: each statement of the file is a statement of its own, so the ones that
ran stay done, and the file's statements can change `$ans`.

There are two kinds of command. **Session commands** are carried out by the session itself.
**Program commands** (`:help`, `:examples`, `:quit`, `:load`, `:copy`, `:clear`, `:version`,
`:about`, `:time`) concern the program around the session: its
help text, its input and its files. The session passes any command that is not a session command
to the program, with the rest of the line as its argument (§2.5.1). A name that the program does
not know either is an *unknown command* error, with a hint from both lists of names.

| Command | Kind | Arguments | Effect | Output |
|---|---|---|---|---|
| `:help` | program | none | — | a help text with examples, the syntax and the commands; the content is not specified |
| `:examples` | program | none, or a topic | — | examples by topic, each topic run in a new session with the default settings so that the values are what the calculator gives; with a topic, only that topic. A topic may be shortened to a prefix that names only it; another topic is an *invalid argument* error. The topics and examples are not specified |
| `:quit`, `:q` | program | none | REPL: exit with code 0. Script, RC file or loaded file: stop reading that file | none |
| `:load` | program | a file path | runs the statements of the file in this session (§5.11) | the output of the file's statements |
| `:copy` | program | none | REPL: puts the output of the last statement on the clipboard (§5.3). Elsewhere: an *invalid argument* error | `Copied N lines` |
| `:clear` | program | none | REPL: clears the screen, as Ctrl-L does. Script and one-shot mode: clears the screen if stdout is a terminal, and does nothing otherwise. RC file: nothing. The session is not changed | none |
| `:version` | program | none | — | `rustcalc3 VERSION (COMMIT DATE, TARGET)`, such as `rustcalc3 0.1.2 (72e3ce2fc 2026-12-22, x86_64-unknown-linux-gnu)`: the git commit and its date, and the target the program was built for. The commit is left out for a build that was not made from a git checkout |
| `:about` | program | none | — | a short description of rustcalc3, its version and the address of its repository; the content is not specified |
| `:time` | program | a statement | runs the statement, as if `:time` were not there, and shows how long it took (§5.12). The program takes `:time` off before the session sees the statement | the output of the statement, then the time on stderr |
| `:vars` | session | none | same as `$` | the variable list |
| `:funcs` | session | none | same as `#` | the function list |
| `:unit`, `:units` | session | — | reserved for user-defined units (§7.11); currently an *unknown command* error | — |
| `:unset` | session | one or more `$var` / `#func` | removes each one. All must exist; otherwise the error is *unknown variable* / *unknown function* and nothing is removed | `Removed $x, #f` |
| `:reset` | session | none | removes all variables (including `$ans`), the earlier results (§3.5) and all functions | `Reset` |
| `:config` | session | none | — | the list of every setting (§3.9.2) |
| `:config get`, `:get` | session | none, a setting or a namespace | — | none: as `:config`. A setting: its value, with its default and source, then what it does and the values it takes. A namespace, such as `limits`: the list of its settings |
| `:config set`, `:set` | session | a setting and a value; none | sets the setting (§3.9.1). None: as `:config` | `display.precision = 5` |
| `:config reset` | session | none, a setting or a namespace | puts the settings back to the values the session started with, and forgets their sources. Resetting `session.seed` seeds the random number generator again as at the start. Without a name, every setting | one setting: its line, as for `:set`; none: `Every setting is back to its default` |

A statement can also change settings for itself alone with `with` (§2.5.3).

`:set` and `:get` are short for `:config set` and `:config get`, and `:set` or `:get` alone is
`:config`. Another word after `:config` is an *invalid argument* error, with a hint for a close
one: ``:config` takes get, set or reset, got `sett` ``.

Problems with commands are reported as *unknown command* (with a "did you mean" hint) and
*invalid argument* (§6).

```
> $a = 1
[ $a = 1 ] => 1
> :unset $a
[ :unset $a ] => Removed $a
> :set precision 4
[ :set precision 4 ] => display.precision = 4
> pi
[ π ] => π ≈ 3.142
> :get precision
[ :get precision ]
  display.precision = 4 (default 10, from session)
    significant digits in results; [1, 1000]
> :get limits
[ :get limits ]
  limits.exact_digits   = 19728
  limits.call_depth     = 256
  limits.real_size      = 100000
  limits.real_depth     = 10000
  limits.work_digits    = 78913
  limits.written_digits = 5050446
> :config reset
[ :config reset ] => Every setting is back to its default
> :frobnicate
error: unknown command `:frobnicate`
  :frobnicate
  ^^^^^^^^^^^
```

### 3.9.1 Settings

Every setting has a **full name** in a namespace, `display.precision`, and a **short name**, the
part after the dot, `precision`. Either may be written wherever a setting is named, in any case;
output and errors use the full name. A namespace alone, `:set display 5`, is an *invalid
argument* error, "`display` is a group of settings, not one setting", with a hint that names one
of them. An unknown name is an *invalid argument* error, with a hint for a close name.

A change made with `:set` lasts until the session ends; nothing is saved. Settings that should
hold in every session go in the RC file (§5.5) as `:set` statements, or are given as options
(§5.2); the prompts of §3.9.3 are kept in the config file (§5.10).

| Setting | Values | Default | Effect |
|---|---|---|---|
| `display.precision` | [1, 1000] | 10 | the display precision *P* (§3.2.1) |
| `display.format` | `decimal`, `fraction` | `decimal` | how rationals are shown (§3.2.1) |
| `display.exponent` | `e`, `power` | `e` | how decimal scientific notation is written: `1.5e-7` or `1.5×10⁻⁷` (§3.2.1) |
| `display.polar` | `off`, `angle`, `exp` | `off` | how complex numbers are shown: `3 + 4i`, `5∠53.13010235°` or `5 e^(0.927295218i)` (§3.10.4) |
| `display.base` | `dec`, `hex`, `oct`, `bin`, or a base in [2, 36] | `dec` | the default output base for dimensionless results (§3.2.3) |
| `display.units` | `written`, `best`, `base` | `written` | the default display unit of quantities (§7.5.2) |
| `compute.complex` | `on`, `off` | `off` | whether a real function outside its real domain gives a complex result, as `sqrt(-4)` = `2i` (§3.10.3) |
| `compute.compare` | `tolerant`, `strict` | `tolerant` | what happens when a decision cannot be made (§3.1.3) |
| `compute.compare_digits` | [10, 10000] | 100 | digits computed before a decision counts as undecidable (§3.1.3) |
| `limits.exact_digits` | [300, 100000000] | 19728 | the most digits of an exact number (§3.1) |
| `limits.call_depth` | [1, 1000000] | 256 | how deeply user functions may call each other (§3.6.4) |
| `limits.real_size` | [100, 10000000] | 100000 | the most operations a computed real may be built from (§3.1) |
| `limits.real_depth` | [100, 10000000] | 10000 | how deeply the operations of a computed real may nest (§3.1) |
| `limits.work_digits` | [100, 10000000] | 78913 | the most digits one step of computing a real may work with (§3.1) |
| `limits.written_digits` | [1000, 100000000] | 5050446 | the most digits a computed real may need when written out exactly (§3.1) |
| `session.seed` | `random` or [0, 18446744073709551615] | `random` | seeds the random number generator again (§3.8); `random` seeds it from OS entropy |
| `session.show_inputs` | `on`, `off` | `off` | show the values that a result read from the session (§5.6). The REPL turns it on (§5.3) |
| `session.timing` | `on`, `off` | `off` | show how long each expression and assignment took (§5.12). The session keeps the setting; the program measures and shows the time |

- A whole number may have `_` separators between digits, as in a number literal (§2.2.2):
  `:set exact_digits 1_000_000`. A value outside the range is an *invalid argument* error:
  "`limits.exact_digits must be between 300 and 100000000, got 3`".
- `:set NAME` without a value is an *invalid argument* error, with a hint that gives the values.
- The tops of the limits keep a statement within memory. The defaults keep it within about a
  second, as the work limit of §3.1 intends.
- `with` (§2.5.3) can change every setting but those of `session`.

### 3.9.2 The list

`:config` lists every setting, one per line, in the order of §3.9.1, with the names padded to
one width. A setting whose value came from somewhere other than its default, or differs from its
default, has a note in parentheses, after the longest value:

- `(default D, from SOURCE)` for a value that differs from the default D;
- `(from SOURCE)` for a value that was set to the default;
- `(differs, from SOURCE)` in place of the first when the default is longer than 20 characters,
  such as a prompt (§3.9.3). A value longer than that does not push the notes to the right.

The source is where the value was set: `option` (a command-line option, §5.2), `config file`
(§5.10), the file and line of a statement, such as `rc:3` or `lib.calc:12`, or `session` for a
statement typed in the REPL or given in one-shot mode.

A value is a number, written as it is, or a word, written in quotes: `display.base = "hex"`,
`compute.complex = "on"`, `repl.theme = "default"`. `:set` and `with` take a word with or without
the quotes. The values a setting takes are written the same way, with a range of numbers
as a closed interval: `[1, 1000]`.

`:get NAME` shows one setting on one line, with a note: `(default D, from SOURCE)`,
`(the default, from SOURCE)` or `(the default)`; then, indented by two spaces, what it does and
the values it takes. `:get` of a namespace lists its settings as `:config` does.

### 3.9.3 Settings of the program

The program around the session can have settings of its own, in a namespace of its own, such as
the prompt of the REPL (§5.10). It registers their names, the values they take and what they do
with the session when it starts. The session then:

- finds them by full or short name, as its own, and gives hints for them;
- lists them after its own in the whole list of `:config`, with the values the program gives;
- passes `:config get`, `set` and `reset` of them on to the program, with the full name and the
  value. The value of a program setting is the rest of the line, without a `//` comment; a pair
  of `"` around it is taken off, so that it can keep spaces at its ends. The program checks the
  value and keeps it; the session never does;
- refuses them after `with`, as the settings of `session`.

A name that is not a lowercase `namespace.name`, a namespace of the session's, or a name that is
already used is refused when the program registers it.

## 3.10 Complex numbers

### 3.10.1 Values

A **complex number** is *a* + *b*i, where the real part *a* and the imaginary part *b* are
numbers of §3.1: each is a rational, a form or a computed real. The constant `i` (§4.3) is the
imaginary unit, and `4i` is `4 × i` by juxtaposition (§2.4.1). `i` is a word like `pi`: it is a
constant wherever a word is classified (§2.2.4).

- **Exact where the parts are.** The rules of §3.1.1 apply to each part, so Gaussian rationals
  stay exact: `(1 + 2i)(3 − i)` is `5 + 5i`. A part that mixes constants, such as `1 + √2`, is a
  computed real, as it would be on its own.
- **A value whose imaginary part is exactly 0 is real.** `i^2` is the real number −1, and works
  everywhere a real number does. An imaginary part that is a computed real is not tested for 0.
- The *approximately decided* mark (§3.1.3) covers the whole value.

```
> 3 + 4i
[ 3 + 4i ] => 3 + 4i
> (1 + 2i) * (3 - i)
[ (1 + 2i) × (3 - i) ] => 5 + 5i
> 1 / (1 + i)
[ 1 ÷ (1 + i) ] => 0.5 - 0.5i
> i^2
[ i² ] => -1
```

### 3.10.2 Arithmetic and comparisons

- `+`, `-`, `×`, `÷` and `^` with an integer exponent take complex operands, with the usual
  rules: (*a* + *b*i)(*c* + *d*i) = (*ac* − *bd*) + (*ad* + *bc*)i.
- `==` and `≠` compare both parts.
- **Complex numbers have no order.** `<`, `≤`, `>` and `≥` with a complex operand are a
  *domain* error, "complex numbers have no order", with a hint to compare with `==` or `≠`, or
  to compare `abs`, `re` or `im`.
- **Real-only functions.** `%`, `cbrt`, `hypot`, `atan2`, `floor`, `ceil`, `trunc`, `round`,
  `sign`, `fact`, `max`, `min`, `randf`, `randi`, the bitwise functions (§4.2.6) and a condition
  of `if`, `and`, `or` and `not` need real arguments. A complex argument is a *domain* error:
  "floor needs a real argument, got i".

```
> i == i
[ i == i ] => 1
> 1 < i
error: complex numbers have no order
  1 < i
  ^^^^^
  hint: compare them with == or ≠, or compare abs, re or im
```

### 3.10.3 Functions and the `complex` setting

The functions of §4.2.2 and §4.2.3 take complex arguments and give **principal values**:

| Function | Definition for *z* = *a* + *b*i |
|---|---|
| `sqrt` | √((\|*z*\| + *a*)/2) + i·sgn(*b*)·√((\|*z*\| − *a*)/2), the root with a positive real part |
| `exp` | *e*<sup>*a*</sup>(cos *b* + i sin *b*) |
| `ln` | ln \|*z*\| + i·arg *z*, with arg *z* in (−π, π] |
| `log`, `log2` | ln *z* ÷ ln 10, ln *z* ÷ ln 2 |
| `^` | *z*<sup>*w*</sup> = *e*<sup>*w* ln *z*</sup> for a non-integer *w*; 0<sup>*w*</sup> = 0 when re *w* > 0 |
| `sin`, `cos`, `tan` | sin *a* cosh *b* + i cos *a* sinh *b*; cos *a* cosh *b* − i sin *a* sinh *b*; sin/cos |
| `sinh`, `cosh`, `tanh` | sinh *a* cos *b* + i cosh *a* sin *b*; cosh *a* cos *b* + i sinh *a* sin *b*; sinh/cosh |
| `asin` | −i·ln(i*z* + √(1 − *z*²)) |
| `acos` | π/2 − asin *z* |
| `atan` | (i/2)·(ln(1 − i*z*) − ln(1 + i*z*)); a *domain* error at ±i |

**The `complex` setting** (§3.9), off by default, decides what a real function does with a real
argument outside its real domain:

- **Off:** a *domain* error, as for real numbers, with the hint `:set complex on, or with
  complex on, for a complex result`. This applies to `sqrt` of a negative number, `ln`, `log`
  and `log2` of a negative number, `asin` and `acos` outside [−1, 1], and a negative base with a
  non-integer exponent.
- **On:** the principal value from the table above: `sqrt(-4)` is `2i`, `ln(-1)` is `π i`,
  and `(-8)^(1/3)` is `1 + √3 i`, not −2. `cbrt` stays real: `cbrt(-8)` is −2.

`ln 0` and `log 0` are errors in both modes. A complex argument always gives a complex result,
whatever the setting: writing `i` asks for complex numbers.

```
> sqrt(-4)
error: sqrt needs a non-negative argument, got -4
  sqrt(-4)
  ^^^^^^^^
  hint: :set complex on, or with complex on, for a complex result
> sqrt(-4) with complex on
[ √(-4) ] => 2i
  with: compute.complex on
> :set complex on
[ :set complex on ] => compute.complex = "on"
> (-8)^(1/3)
[ (-8)^(1 ÷ 3) ] => 1 + √3 i ≈ 1 + 1.732050808i
> e^(i pi)
[ e^(i × π) ] => -1
> sqrt(3 + 4i)
[ √(3 + 4i) ] => 2 + i
> asin 2
[ asin(2) ] => ≈ 1.570796327 - 1.316957897i
```

### 3.10.4 Display

- **Rectangular,** by default: the real part, then `+` or `-`, then the imaginary part followed
  by `i`. A real part of exactly 0 is left out (`2i`), and an imaginary part of ±1 is written
  `i` or `-i`.
- The `i` follows a plain decimal directly (`4i`, `0.5i`), and is separated by a space from any
  other text, where it could be read as part of the number: `√3 i`, `3/4 i`, `π i`, `1.5e-7 i`.
- **Exact and rounded.** The value is exact if both parts are, and is followed by `≈` and the
  rounded value if either part is rounded: `0.5 + √3/2 i ≈ 0.5 + 0.8660254038i`. Each part is
  rounded to *P* digits (§3.2.1) on its own.
- **Polar,** with the `polar` setting (§3.9): `polar angle` shows the size and the angle in
  degrees, `5∠53.13010235°`; `polar exp` shows the size and *e* to the power of the angle in
  radians, `5 e^(0.927295218i)`, or `e^(π/2 i)` when the size is 1. `polar off` is rectangular.
  Exact and rounded forms follow the same rule: `√2∠45° ≈ 1.414213562∠45°`.
- **Units.** A complex number of more than one piece is put in parentheses before units, as
  fractions are (§7.5.3): `(3 + 4i) Ω`, `(5∠53.13010235°) Ω`, but `2i m`. The best display unit
  (§7.5.2) is chosen by the size \|*z*\|.
- **Other bases** (§3.2.3): each part in the base, with a space before `i`: `0x3 + 0x4 i`.
- **The plain value** (§5.6), `{ans}` (§5.10.1) and messages use the rectangular form. In
  `{ans}`, the two parts share the width, and ` + `, `i` and the parentheses do not count: at
  width 8, `1/3 + 2/3 i` is `0.33 + 0.67i`. An imaginary number alone has the whole width.

```
> exp(i pi / 3)
[ exp(i × π ÷ 3) ] => 0.5 + √3/2 i ≈ 0.5 + 0.8660254038i
> (3 + 4i) ohm
[ (3 + 4i) ohm ] => (3 + 4i) Ω
> 1 + i with polar angle
[ 1 + i ] => √2∠45° ≈ 1.414213562∠45°
  with: display.polar angle
> 1 + i with polar exp
[ 1 + i ] => √2 e^(π/4 i) ≈ 1.414213562 e^(0.7853981634i)
  with: display.polar exp
```
