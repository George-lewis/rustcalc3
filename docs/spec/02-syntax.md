# 2. Syntax

This chapter defines which text is accepted and the structure it parses to. Parsing MUST depend
only on the text of the statement. It MUST NOT depend on which variables or functions are defined
in the session (goal G2). Names are resolved later, during evaluation (§3).

## 2.1 Source text

- A statement is one line of Unicode text. Input from any source (REPL, one-shot arguments, script
  file, RC file) is split into lines first. Each line is one statement.
- **Exception: blocks.** If a line has a `{` that is not closed (outside comments), the following
  lines belong to the same statement until the block is closed (§2.5.2). Inside a block, a
  newline separates items like `;`. If the input ends while a block is still open, the error is
  *unclosed block*. No other construct continues onto another line.
- Positions are counted in Unicode scalar values (`char`s), from 0. Diagnostics show positions in
  this unit. Implementations MAY store byte offsets internally.
- A line that has only whitespace, or only a comment, is an **empty statement**. It does nothing
  and prints nothing.

## 2.2 Lexical structure

The lexer turns a statement into tokens. At each position it skips whitespace (Unicode `White_Space`),
then reads the **longest** token that matches the rules below. Whitespace has no meaning, except
that it separates tokens: `2 3` is two numbers and `23` is one.

### 2.2.1 Comments

`//` starts a comment that ends at the end of the line. It can come after a statement:
`$tax = 0.13 // HST`.

### 2.2.2 Numbers

```
number    = digits [ "." [ digits ] ] [ exponent ]
          | "." digits [ exponent ] ;
digits    = digit { [ "_" ] digit } ;          (* "_" only between two digits *)
exponent  = ( "e" | "E" ) [ "+" | "-" ] digit { digit } ;
digit     = "0" … "9" ;
```

- An exponent is part of the number only if at least one digit follows the `e` (after an
  optional sign). Otherwise the `e` starts a new token:

  | Input | Tokens | Meaning |
  |---|---|---|
  | `2e3` | `2e3` | 2000 |
  | `2e-3` | `2e-3` | 0.002 |
  | `2e` | `2` `e` | 2 × *e* |
  | `2e - 3` | `2` `e` `-` `3` | 2*e* − 3 |
  | `2ex` | `2` `ex` | error: unknown name `ex` |

- `_` is a digit separator with no value: `1_000_000` is 1000000. It is allowed only between two
  digits. The echo leaves it out (§2.7).
- **Malformed numbers.** The lexer first takes the longest run of digits, `.` and `_`. If that run
  is `0` followed by a lowercase `x`, `o` or `b`, or is followed directly by `'`, it is a based
  literal instead (see *Other bases* below). Otherwise, if the run does not match `number`, the
  whole run is one *malformed number* error. Examples: `1.2.3`,
  `1..2`, `.`, `1__0`, `_1` (the last one is not a number but an earlier result, §2.2.4).
- A number is always non-negative. `-3` is the prefix operator `-` applied to `3`.
- The value of a literal is the **exact** decimal value, as a rational (§3.1): `0.1` is exactly
  1/10. A literal whose exact value would pass the size limit (§3.1) is a *size limit* error.

#### Other bases

```
based       = prefixed | radix_lit ;
prefixed    = ( "0x" | "0o" | "0b" ) bdigits ;          (* integers only *)
radix_lit   = radix "'" bdigits [ "." bdigits ] ;      (* radix 2–36, fraction allowed *)
radix       = digit [ digit ] ;                        (* written in decimal *)
bdigits     = bdigit { [ "_" ] bdigit } ;
bdigit      = "0" … "9" | "a" … "z" | "A" … "Z" ;
```

- `0x` is base 16, `0o` base 8 and `0b` base 2. The prefix MUST be lowercase. Digits ignore case:
  `0xFF` = `0xff` = 255. An uppercase prefix is not a prefix: `0XFF` lexes as `0` followed by the
  word `XFF` (an *unknown name*, with the hint ``write `0xFF` ``), and `0B` is zero bytes (§7.2).
- A number followed directly by `'` is a radix literal. A lowercase prefix always starts a based
  literal, so `0bit` is a malformed number; write `0 bit`.
- Input is **always** decimal unless a prefix or radix is written. The `base` setting (§3.2.3)
  changes only output.
- `R'digits` gives the base explicitly, from 2 to 36: `16'ff` = 255, `36'zz` = 1295,
  `2'0.1` = 0.5, `3'0.1` = 1/3 exactly. The digits `a`–`z` stand for 10–35.
- There is no exponent in another base: `0x1e5` is 485 (the digits `1`, `e`, `5`).
- Each digit MUST be less than the base. The lexer takes the longest run of letters, digits, `.`
  and `_` after the prefix or the `'`. If the run does not match, or a digit is too large for the
  base, the whole run is one *malformed number* error: `0b102`, `0xff.8` (no fraction with a
  prefix), `0x`, `16'`, `37'1`, `1'0`, `8'9`.
- `_` separators follow the same rule as in decimal numbers.
- The value is exact (§3.1). Like a decimal literal, a based literal is a `number`, so it can start
  a quantity literal (`0x10 KiB`, §7.3.2).
- The echo shows a based literal **as written**, with `_` removed and the prefix or radix kept:
  `0xFF` → `0xFF`, `16'f_f` → `16'ff`.

### 2.2.3 Names

```
ident     = ident_start { ident_continue } ;
ident_start    = XID_Start | "_" ;
ident_continue = XID_Continue ;
variable  = "$" ident ;
function  = "#" ident ;
word      = ident ;
statement_result = "@" digit { digit } ;
```

- `$` and `#` MUST be followed directly by the identifier, with no whitespace between them.
- A `$` or `#` that is not followed by an identifier is a token of its own (`DOLLAR`, `HASH`).
  These tokens are only valid as list commands (§2.5).
- `@` followed by ASCII digits is a **statement result** (§3.5), an operand like a variable:
  `@12`. The run after `@` is read as an identifier, so `@12x` and `@x` are each one error
  (§6.1). An `@` that is not followed by an identifier is an *unexpected character*.
- User names (variables and functions) are **case-sensitive**: `$Rate` and `$rate` are different
  variables.
- Identifiers follow Unicode XID (UAX #31) plus `_`. `$ΔT`, `$größe` and `$x_1` are valid;
  `$🍕` and `$1x` are not.

### 2.2.4 Words

A bare `word` is classified **when it is lexed**, from fixed tables. The **keywords** `to` (§7.7),
`where` (§2.5.2) and `with` (§2.5.3) come first: they are always keyword tokens, and no other table may use them.
The words after `to` that name a target (`written`, `best`, `base`, `hex`, `oct`, `bin`, `dec`,
`radix`) have that meaning only directly after `to`. Keywords, target words and steps 1–3 ignore
case (`SIN`, `Sin` and `sin` are the same word). Unit symbols (step 4) match case exactly
(§7.2.3).

Two rules come before the steps:

- The word `_`, and `_` followed only by ASCII digits (`_1`, `_25`), is an **earlier result**
  (§3.5), an operand like a variable. Other words that start with `_`, such as `_x1`, are not.
- The word `min`, spelled exactly so (lowercase) and **not** followed by `(`, is the minute unit.
  Every other `min` (`min(3, 4)`, `MIN 3 4`) is the function.

Otherwise a word is:

1. a **word operator** (§4.1), for example `plus` or `times` — an infix or postfix operator token;
2. a **builtin function** name (§4.2), for example `sin` or `max` — a function-name token;
3. a **constant** name (§4.3), for example `pi`, `π` or `e` — a constant token;
4. a **unit** symbol, prefixed unit or long unit name (§7.2) — a unit token;
5. anything else — an **unknown word** token. The lexer does not reject it. The parser reports
   *unknown name* (with a "did you mean" suggestion if a builtin name is within edit distance 2,
   §6) when the word is used as an operand. In a parameter list, it reports *invalid parameter*
   instead (§2.5).

The tables MUST NOT share any name, apart from the `min` rule above. The whole word is always
matched, never part of it: `pie` is an unknown name, not `pi` followed by `e`.

### 2.2.5 Symbols

| Token | Characters | Notes |
|---|---|---|
| plus | `+` | infix or prefix (§2.3) |
| minus | `-` `−` (U+2212) | infix or prefix |
| times | `*` `×` (U+00D7) `⋅` (U+22C5) | |
| divide | `/` `÷` (U+00F7) | |
| modulo | `%` | |
| power | `^` `**` | |
| less | `<` | |
| less-or-equal | `<=` `≤` (U+2264) | |
| greater | `>` | |
| greater-or-equal | `>=` `≥` (U+2265) | |
| equal | `==` | |
| not-equal | `!=` `≠` (U+2260) | |
| factorial | `!` | postfix |
| sqrt | `√` (U+221A) | a function-name token, the same as `sqrt` |
| lparen, rparen | `(` `)` | |
| comma | `,` | |
| assign | `=` | only valid as described in §2.5 |
| colon | `:` | only valid as the first token of a line (§2.5.1) |
| lbrace, rbrace | `{` `}` | blocks (§2.5.2). A `}` with no open `{` is an *unexpected token* |
| semicolon | `;` | separates items in a block (§2.5.2); anywhere else it is an *unexpected token* |
| degree, temperature scale, superscript power, arrow, middle dot | `°` `°C` `°F` `⁻²` `->` `·` | units (§7.4) |

Longest match applies to symbols too: `**` is power, not two `*`, and `!=` is not-equal, not `!`
followed by `=`. So `5!=120` means `5 ≠ 120`. To compare a factorial, write `(5!) == 120`.

Any other character is an *unexpected character* error that marks that character.

## 2.3 Expression grammar

```
expr        = conversion ;
conversion  = comparison [ ( "to" | "->" ) target ] ;   (* §7.7 *)
comparison  = sum [ cmp_op sum ] ;             (* not chainable *)
sum         = product { add_op product } ;
product     = signed { mul_op signed | juxtaposed } ;
juxtaposed  = application ;                    (* implicit ×; see §2.4.1 *)
signed      = { "+" | "-" } application ;
application = fn_name signed                   (* paren-less call; see §2.4.2 *)
            | power ;
power       = postfix [ "^" signed | superscript_power ] ;   (* §7.3.3 *)
postfix     = primary { "!" } ;
primary     = number
            | quantity_literal                 (* number followed by units; §7.3.2 *)
            | unit                             (* §7.3.1 *)
            | constant
            | variable
            | "(" expr ")"
            | fn_name "(" [ expr { "," expr } ] ")"
            | fn_name ;                        (* bare call with no arguments; see §2.4.3 *)

fn_name     = builtin_function | function ;
cmp_op      = "<" | "≤" | ">" | "≥" | "==" | "≠" ;   (* and ASCII aliases *)
add_op      = "+" | "-" ;                      (* and word aliases, §4.1 *)
mul_op      = "×" | "÷" | "%" ;                (* and all aliases *)
```

How the choices are made:

- `fn_name` followed by `(` is **always** a parenthesized call, whatever whitespace comes between.
  `sin (1+2)^2` is `(sin 3)²`.
- `fn_name` followed by a token that can start an operand (§2.4.1), other than `(`, is a
  paren-less **application**. After a **builtin** function name, a `+` or `-` also starts the
  argument: `sin -x` is `sin(-x)` and `√ -4` is `√(-4)`. (Every builtin takes at least one
  argument, so a bare builtin call could never be valid.) After a user function name, a sign is
  the infix operator: `#two + 1` is `#two() + 1`.
- Otherwise `fn_name` is a **bare call** with no arguments.
- In `product`, a following token that can start an operand begins a `juxtaposed` operand. A `+`
  or `-` at that point is always the infix operator: `2 -3` is `2 − 3`.

### 2.3.1 Precedence and associativity

From tightest to loosest:

| Level | Construct | Associativity | Example | Parses as |
|---|---|---|---|---|
| 1 | primary: literal, name, `( … )`, `f( … )` | — | | |
| 2 | postfix `!` | left | `3!!` | `(3!)!` |
| 3 | `^` | right | `2^3^2` | `2^(3^2)` |
| 4 | paren-less application | right | `sin sin x` | `sin(sin(x))` |
| 5 | prefix `+` `-` | right | `-2^2` | `-(2^2)` |
| 6 | `×` `÷` `%` and juxtaposition | left | `8 ÷ 2 × 2` | `(8 ÷ 2) × 2` |
| 7 | infix `+` `-` | left | `1 - 2 - 3` | `(1 - 2) - 3` |
| 8 | comparisons `<` `≤` `>` `≥` `==` `≠` | none | `1 + 1 == 2` | `(1 + 1) == 2` |
| 9 | conversion `to`, `->` (§7.7) | none | `1 km + 1 m to m` | `(1 km + 1 m) to m` |

A quantity literal (`5 km/h`) is a single primary (§7.3.2), so `5 m / 2 s` is
`(5 m) ÷ (2 s)`.

Comparisons do not chain: `1 < 2 < 3` is an *unexpected token* error at the second `<`. Write
`(1 < 2) < 3` if that is really what you mean.

Two operands are looser than their level would suggest. They are parsed at `signed`, so they can
start with a sign:

- the right operand of `^`: `2^-1` is `2^(-1)`, and `2^sin x` is `2^(sin x)`;
- the argument of a paren-less application: `sin -x` is `sin(-x)`.

These follow from the table:

| Input | Parses as |
|---|---|
| `-3!` | `-(3!)` |
| `-2^2` | `-(2^2)` |
| `2^-2^2` | `2^(-(2^2))` |
| `sin 2^2` | `sin(2^2)` |
| `sin 2 × 3` | `sin(2) × 3` |
| `sin x!` | `sin(x!)` |
| `sin(x)^2` | `(sin x)^2` |
| `-sin x` | `-(sin x)` |
| `2 × 5 % 3` | `(2 × 5) % 3` |

## 2.4 Implicit forms

### 2.4.1 Juxtaposition (implicit multiplication)

Two operands next to each other, with no operator between, are multiplied. The tokens that **can
start an operand** are: number, constant, variable, function name (builtin or `#user`), `√`, `(`,
unit word or `°` (§7.3), and an unknown word (so that it is reported as *unknown name*).

Juxtaposition has the same precedence as `×` and associates to the left with it:

```
> 2 pi
[ 2π ] => 2π ≈ 6.283185307
> 1 2 3
[ 1 × 2 × 3 ] => 6
> 2(3 + 4)
[ 2 × (3 + 4) ] => 14
> (1 + 1)(2 + 2)
[ (1 + 1) × (2 + 2) ] => 8
> 2 sin(0) + 1
[ 2 × sin(0) + 1 ] => 1
> 3! 2
[ 3! × 2 ] => 12
> 1/2 4
[ 1 ÷ 2 × 4 ] => 2
> 2 -3
[ 2 - 3 ] => -1
```

### 2.4.2 Paren-less application

A function name followed by an operand applies the function to **one** argument. The argument is
a `signed` expression, so it ends before the next `×`, `÷`, `%`, `+`, `-` or juxtaposed operand:

```
> sin pi
[ sin(π) ] => 0
> sqrt 2^4 + 1
[ √(2⁴) + 1 ] => 5
> √ -4
error: sqrt needs a non-negative argument, got -4
  √ -4
  ^^^^
  hint: :set complex on, or with complex on, for a complex result
> sin 0 cos 0
[ sin(0) × cos(0) ] => 0
```

This is decided by syntax only. It does not depend on how many parameters the function takes.
Applying a function that takes two parameters to one argument parses, then fails at evaluation
with an *arity* error that suggests the parenthesized form (§6).

### 2.4.3 Bare calls

A function name that is not followed by `(` or by a token that can start an operand is a call
with no arguments:

```
> #two = 2
[ #two() = 2 ]
> #two + 1
[ #two() + 1 ] => 3
> 5 #two
[ 5 × #two() ] => 10
```

`#two 5` is an application with one argument. Calling a function with no parameters this way is
an *arity* error.

## 2.5 Statement grammar

```
line        = [ statement ] [ comment ] ;
statement   = command | list_vars | list_funcs | var_assign [ with ] | func_def | body [ with ] ;
command     = ":" name { argument } ;          (* see §2.5.1 *)
list_vars   = DOLLAR ;
list_funcs  = HASH ;
var_assign  = variable "=" body ;
func_def    = function params "=" body ;
params      = { variable } | "(" [ variable { "," variable } ] ")" ;
body        = block | expr [ where_clause ] ;     (* §2.5.2 *)
with        = "with" setting { "," setting } ;   (* §2.5.3 *)
```

An expression statement is a `body`, so it can have local bindings too.

The statement kind is decided from the first tokens:

| First tokens | Kind |
|---|---|
| `:` | command (§2.5.1) |
| `$` alone | list variables |
| `#` alone | list functions |
| `variable "="` | variable assignment |
| `function`, then any tokens, then `=`, with no `where` before that `=` | function definition. The tokens between the name and `=` MUST be `params`: variables, or variables in parentheses separated by commas, as the echo writes them (`#hyp($a, $b) = …`, `#two() = 2`) |
| anything else | expression |

Rules:

- `=` anywhere other than in the positions above, or in a binding (§2.5.2), is an *unexpected
  token* error at the `=`.
  Examples: `$x + 1 = 2`, `= 5`, `$a = $b = 1`.
- A definition with nothing after `=` is an *expected expression* error at the end of the statement.
- `#f(2) + $a where $a = 1` is an expression statement, because `where` comes before the first
  `=`.
- Each parameter of a function definition MUST be a `variable`. `#f x = x` is an error at `x`
  that suggests `$x`. Parameter names MUST be distinct (error: *duplicate parameter*).
- The body of a function definition is parsed **when it is defined**, so syntax errors are found
  at once. Names in the body are resolved when the function is called (§3.3, §3.6.2).

### 2.5.2 Local bindings: `where` and blocks

A statement body can name intermediate values. There are two spellings with the same meaning:

```
where_clause = "where" binding { "," binding } ;
block        = "{" [ sep ] { binding sep } expr [ sep ] "}" ;
sep          = ( ";" | NEWLINE ) { ";" | NEWLINE } ;
binding      = variable "=" expr ;
```

```
#hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2

#range $v $th = {
    $vx = $v cos $th          // horizontal speed
    $vy = $v sin $th
    $t  = 2 $vy / (9.81 m/s²) // time of flight
    $vx × $t
}
```

- A `where` clause comes **last** in the statement: `expr where b1, b2, …`. `where` binds looser
  than everything, including `to`: `$d to km where $d = 5000 m` converts `$d`. A top-level `,`
  after `where` separates bindings.
- A block is a sequence of bindings followed by **one result expression**, which MUST be the last
  item. A block that is empty, or whose last item is a binding, is a *block needs a result* error.
- Bindings and blocks are allowed **only** as the whole body of a statement: a function body, the
  right side of an assignment, or an expression statement. A block inside an expression
  (`2 × { … }`), a `where` inside a binding or a block, and `{ … } where …` are *unexpected token*
  errors.
- Each binding names a **local**:
  - its name MUST NOT be bound twice in one statement (*duplicate binding*);
  - its name MUST NOT be a parameter of the function being defined (*duplicate binding*);
  - its name MUST NOT be `$ans` (*reserved name*);
  - a local MUST NOT be used before its binding, in the same `where` clause or block
    (*used before bound*, a parse error). In `where`, "before" means in an earlier binding:
    `$a where $a = $b, $b = 1` is an error at `$b` in the first binding. The result expression
    of a `where` may use every binding.
- These checks use only the text of the statement, so G2 holds.
- **Echo** (§2.7): a block is shown on one line, with items separated by `; `:
  `{ $vx = $v × cos($th); $vy = $v × sin($th); $t = 2 × $vy ÷ (9.81 m/s²); $vx × $t }`. A
  `where` clause is shown as `… where $s = $a² + $b², …`. Comments are not shown.

### 2.5.1 Commands

A line whose first non-whitespace character is `:` is a **command**. Commands do not use the
expression lexer. After the `:`:

- `name` is the longest run of ASCII letters. It is matched without regard to case.
- The arguments are the remaining words, separated by whitespace, up to a `//` comment or the end
  of the line. Each argument is a variable (`$x`), a function (`#f`), a setting name, a setting
  value word (`fraction`, `hex`, `strict`, …), or a decimal integer, depending on the command.
  An integer may have `_` separators between digits, as a number may (§2.2): `1_000_000`.
- A program command (§3.9), such as `:load`, has one argument instead: the rest of the line up
  to a `//` comment, without leading and trailing whitespace, so a path may contain spaces. A
  path that contains `//` cannot be loaded.

The commands and what they do are in §3.9.

### 2.5.3 Settings for one statement: `with`

An expression or an assignment can end with `with` and one or more settings, separated by commas.
The settings hold while that statement is evaluated and shown; afterwards the session's settings
are as before, also when the statement fails.

```
> pi with precision 5
[ π ] => π ≈ 3.1416
  with: display.precision 5
> pi
[ π ] => π ≈ 3.141592654
> 2^100 with precision 3, exponent power
[ 2¹⁰⁰ ] => ≈ 1.27×10³⁰
  with: display.precision 3, display.exponent power
> 2/3 + 1/7 with format fraction, precision 3
[ 2 ÷ 3 + 1 ÷ 7 ] => 17/21
  with: display.format fraction
> pi with complex on
[ π ] => π ≈ 3.141592654
```

- A setting is a name and a value, as for `:set` (§3.9.1), with the same names, values and
  errors: any setting of the `display`, `compute` and `limits` namespaces, by its full or short
  name. The settings of `session`, and those of the program (§3.9.3), belong to the session:
  after `with`, they are an *invalid argument* error. If a name is given twice, the last value
  holds.
- The settings are read like command arguments (§2.5.1): words separated by whitespace, up to a
  `//` comment or the end of the line, and commas between settings.
- `with` changes how the result is computed and shown, not the value: after
  `$x = pi with precision 3`, `$x` and `$ans` are π, shown with the session's precision.
- `with` belongs to the whole statement, after a `where` clause or a block. A `with` inside
  brackets or a block is an *unexpected token* error, with a hint. `with` at the start of a
  statement, or after a function definition, is an *unexpected token* error too.
- The echo leaves out the `with` clause. The settings are shown on their own line below the
  result, indented by two spaces, after `with:` and as `:set` lists them: `with: display.base hex`,
  `with: display.format fraction, display.precision 3` (§5.6). The line comes before any `inputs:` line.
- **Only the settings that made a difference are shown**, in the order written, each name once
  with its last value. A setting is left out if the session already has that value, or if the
  result would be the same with the session's value:
  - A display setting (`display.*`) made a difference if the result text or the note (§6.4)
    would differ with the session's value: `1/2 with precision 3` is `0.5` either way.
  - A computation setting made a difference if a decision in the evaluation would have gone
    the other way with the session's value: `complex` if a real function was given a real
    argument outside its real domain (§3.10.3); `compare` and `compare_digits` if a comparison
    would have stopped at a different digit or been decided differently (§3.1.3); a limit
    (`limits.*`) if the statement went past the session's value of it: an exact number with more
    digits, deeper calls, a larger or deeper computed real, or more working digits (§3.1).
  - If no setting made a difference, there is no `with:` line.

- Nesting depth (parentheses, calls, applications, signs, powers) MUST be limited. The default is
  256. Going past it is an *expression too deep* error. It MUST NOT overflow the stack.
- Statement length is not limited by the spec. Implementations MAY reject statements over 64 KiB
  with an *input too long* error.

## 2.7 Canonical rendering (echo)

Each accepted statement is printed back in canonical form (goal G3). The rendering is produced
from the parsed structure, not from the source text, using these rules:

1. Each builtin is shown with its **primary symbol** (§4): `+ - × ÷ % ^ ! √ π τ φ e i` and
   `< ≤ > ≥ == ≠`. Builtin function names, keywords and target words are shown in lower case;
   `->` is shown as `to`, with one space on each side.
2. Juxtaposition is shown as an explicit ` × `, except before a unit (§7.5.4). A multiplication,
   implicit or explicit, is shown with no operator when its left operand is a decimal number,
   optionally signed, and its right operand starts with `π`, `τ`, `φ`, `e` or `√`, as in maths:
   `2π`, `-3√(2)`, `2.5τ^2`. Before `e` there is one space (`2 e`), so that it does not read as
   an exponent. This applies only when the number is the first operand of a product or follows
   `×`: `1/2 pi` is shown as `1 ÷ 2 × π`, never `1 ÷ 2π`, which would read as 1 ÷ (2π).
3. Paren-less applications and bare calls are shown as calls with parentheses: `sin(π)`,
   `#two()`. `√` is followed directly by `(`: `√(2)`.
4. Parentheses the user wrote are kept, including redundant ones: `((1))` is shown as `((1))`.
   No other parentheses are added.
5. Decimal numbers are shown in the literal format of §3.2.2: their exact value, normalised. `10.`
   becomes `10`, `1_000` becomes `1000`, `1e3` becomes `1000`. Based literals are shown as
   written, without `_` (§2.2.2).
6. Spacing:
   - one space on each side of infix `+ - × ÷ %` and of comparisons;
   - no space around `^`, before `!`, after a prefix sign, or between a function name and `(`;
   - in argument lists, `", "` between arguments and no space inside the parentheses.
7. Variables and functions keep their sigils and exact spelling: `$rate`, `#area`.
   Powers: a power whose exponent is a decimal integer literal, with or without `-`, is shown with
   superscripts, however it was written: `$r^2` as `$r²`, `10^-3` as `10⁻³`, `2^1e2` as `2¹⁰⁰`.
   Other exponents keep `^`: `2^0.5`, `$x^$n`, `2^(3)`, `2^0x10`. A power whose base already ends
   with a superscript keeps `^` (`m²^2`), because `²²` would read back as one power of 22.
8. Blocks are shown on one line, `{ item; item; result }`, and `where` clauses as
   ` where $a = …, $b = …` (§2.5.2). Quantities follow §7.5.4.
9. Settings for one statement are not part of the echo: they are shown below the result
   (§2.5.3).

**Round trip.** For every statement *s* that parses, parsing `render(s)` MUST give the same tree
as *s*, apart from two things: how calls were written (paren-less, bare or parenthesized), and
whether a multiplication was implicit or explicit. This property is tested (see design/testing.md).

The renderer gives each piece of output a **role**: number, operator, function, constant,
variable, unit, keyword, paren, punctuation. The CLI uses the role to choose a colour (§5.7). The core does not
choose colours.
