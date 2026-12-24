# 5. Command-line interface

The binary is `rustcalc3`.

## 5.1 Invocation

```
rustcalc3 [OPTIONS] [EXPRESSION…]
```

| Mode | Selected when | Behaviour |
|---|---|---|
| **One-shot** | one or more `EXPRESSION` arguments | Joins the arguments with single spaces and runs the result as **one** statement. Prints it as the REPL does, or only the plain value (§5.6). |
| **Script** | `-f FILE`, or stdin is not a terminal | Runs each statement of the file or stdin: one per line, except blocks (§5.4). |
| **REPL** | no arguments, and stdin is a terminal | Interactive session (§5.3). |

`-f` together with `EXPRESSION` arguments is a usage error.

## 5.2 Options

| Option | Meaning |
|---|---|
| `-f, --file FILE` | Script mode, reading `FILE` (`-` means stdin). |
| `--rc FILE` | Use `FILE` as the RC file. |
| `--no-rc` | Do not run any RC file. |
| `--precision N` | Significant digits in the result format, in [1, 1000] (§3.2.1). |
| `--format MODE` | `decimal` or `fraction`: how exact fractions are shown, as `:set format` (§3.2.1). |
| `--exponent MODE` | `e` or `power`: how decimal scientific notation is written, as `:set exponent` (§3.2.1). |
| `--polar MODE` | `off`, `angle` or `exp`: how complex numbers are shown, as `:set polar` (§3.10.4). |
| `--base BASE` | `dec`, `hex`, `oct`, `bin` or a base in [2, 36]: the default output base, as `:set base` (§3.2.3). |
| `--units MODE` | `written`, `best` or `base`: the default display unit, as `:set units` (§7.5.2). |
| `--complex` | Complex results where a real function has no real one, as `:set complex on` (§3.10.3). |
| `--seed N` | Seed the random number generator (§3.8). `N` is an unsigned 64-bit integer. |
| `--time` | Show how long each statement took, on stderr, as `:set timing on` (§5.12). |
| `--set NAME=VALUE` | Change any setting, as `:set NAME VALUE` (§3.9.1), including those of the program (§5.10), such as `--set call_depth=1000` or `--set "prompt={n}> "`. May be given more than once. |
| `--color WHEN` | `auto` (default), `always` or `never` (§5.7). |
| `--theme NAME` | Use the theme `NAME` (§5.10) for this run. |
| `--dump-theme[=NAME]` | Print the theme file of `NAME` (default `default`) to stdout and exit 0, so that it can be saved and edited. An unknown theme is an error (exit 2). |
| `--init[=MODE]` | Write the RC file (at its path after `--rc` / `RUSTCALC3_RC`, §5.5) and the config file (§5.10) from their commented templates, and exit. With no mode, or `missing`, a file that exists is not changed. With `overwrite`, a file that exists is replaced and the old file is kept as `NAME.bak` (an older `.bak` is replaced); a file that already holds the template is not written and gets no backup. One line on stdout per file: `created PATH`, `exists PATH`, `unchanged PATH` or `replaced PATH (old file: PATH.bak)`. Exit 0, or 2 if a file cannot be written. |
| `--echo[=WHEN]` | One-shot and script mode: `always` echoes each statement (§5.4, §5.6), `never` prints only plain values, and `auto` (default) echoes when stdout is a terminal. `--echo` without a value means `always`. The value must follow `=`, so that `--echo 2+2` is the option and then an expression. |
| `--no-echo` | The same as `--echo=never`. Of `--echo` and `--no-echo`, the last one given wins. |
| `-h, --help` | Print help and exit 0. |
| `-V, --version` | Print the version and exit 0. |

A number given to an option may have `_` separators between digits, as in a statement
(§2.2): `--seed 1_000_000`. An invalid option or value is a usage error: a message on stderr,
then exit code 2.

The common settings of §3.9.1 have options of their own, with the same values:
`--precision`, `--format`, `--exponent`, `--polar`, `--base`, `--units`, `--complex`, `--seed`
and `--time` (for `timing`). `--set` changes any setting; the `--set` options are applied after
the others, in the order given, so that the last one wins. Setting options are applied before
the RC file runs (§5.5), and again after it, so an option wins over a `:set` in the RC file.
Their source is `option` (§3.9.2). A value or a name that `:set` refuses is a usage error:
`error: invalid value for '--set <NAME=VALUE>': display.precision must be between 1 and 1000,
got 0`.

## 5.3 REPL

- **First start.** If the config folder (`$XDG_CONFIG_HOME/rustcalc3`, §5.9) does not exist
  when the REPL starts, the RC file and the config file are written there from their templates,
  as with `--init`, and a line `created RC file PATH` / `created config file PATH` is printed on
  stderr for each. The templates hold only comments, so nothing changes until they are edited.
  Once the folder exists, files are never written again: a file the user deletes stays deleted.
  One-shot and script mode never write them. If they cannot be written, the REPL starts
  without a message.
- Before the first prompt, the RC file runs (§5.5).
- The prompt is the `prompt` template of the config file (§5.10.1). By default it shows the
  time, the number of the next statement, how long the last statement took if it was 100 ms or
  more (§5.12), `✗` after a failure, the last result, and `❯`, in the colours of the theme:
  `14:05:07 [3] 0.667 ❯ `, or `14:05:07 [4] 1.2 s 0.667 ❯ ` after a slow statement. Line editing, history navigation and history
  search come from the line editor.
- The examples in this spec show the prompt as `> `, and the continuation prompt as `... `.
- The REPL turns the `show_inputs` setting on (§3.9, §5.6) before the RC file runs, so the RC
  file and `:set` can turn it off.
- **Colours while typing.** When colour is on for stdout (§5.7), the line being typed is shown in
  the colours of the theme (§5.10), and it is redrawn after each key. The line is split into
  tokens (§2.2), not parsed, so a line that is not finished is coloured too; a word is coloured
  by what it is on its own (`s` as a unit until it becomes `sqrt`). Unknown words, comments and
  lexical errors have no colour. A command name such as `:set` has the `command` style. If the
  character just before the cursor, or else the one under it, is `(`, `)`, `{` or `}` and its
  partner is on the same line, both have the `bracket_match` style. When the line is entered,
  it is drawn once more without `bracket_match`. Colours never change the text.
- Each line is one statement, except while a block is open (below). On success, the output (§5.6) goes to **stdout**. On error, the
  diagnostic (§6) goes to **stderr**. Both are followed by a newline. Then the prompt is shown
  again.
- Empty statements (§2.1) print nothing and are not added to history.
- **Blocks.** While a block is open (§2.1, §2.5.2), the prompt is the `continuation_prompt`
  template, by default the number of open blocks, `...` and `❯` (`1... ❯ `), and each line is
  added to the same statement. The
  statement runs when the block is closed. **Ctrl-C** discards the whole statement. **Ctrl-D** in
  an open block discards it and shows the prompt again; it does not exit.
- **`:copy`** puts the output of the last statement on the system clipboard. That is everything
  the last statement printed, on stdout and stderr in order, as plain text without colours and
  without the trailing line break: its echo and value, an inputs line, a note, the lines of a
  list or `:help`, or an error. Empty statements and `:copy` itself do not change what is
  copied. Before any output, `:copy` is an *invalid argument* error, `nothing to copy yet`.
  - The text goes to the terminal in an OSC 52 escape sequence (`ESC ] 52 ; c ; base64 BEL`),
    which the terminal puts on the clipboard. This works over SSH and needs no display server,
    but the terminal must support it; tmux needs `set-clipboard on`. The program cannot tell
    whether the terminal did so.
  - Its output is `Copied N lines`, with N the number of lines copied.
- **Ctrl-C** discards the current line and shows a new prompt. It does not exit. While a statement
  is running, Ctrl-C cancels it: the statement fails with the message `interrupted`, and the
  session is unchanged (§3.3). This is an escape for the user, not part of the semantics: the
  limits of §3.1 already make every statement finish.
- **Ctrl-D** on an empty line, or `:quit`, exits with code 0.
- **Ctrl-L**, or `:clear`, clears the screen. The session and the history are kept.
- Commands (§3.9) are available in every mode. In a script or the RC file, `:quit` stops reading
  that file.
- No banner is printed at startup.

### 5.3.1 History

- The location is `$XDG_STATE_HOME/rustcalc3/history`, or the platform equivalent. If the
  location cannot be found, history is kept for the session only.
- A statement with a block is one history entry; recalling it brings back all its lines.
- The format of the history file is internal and not specified. It can change between
  versions.
- Each accepted statement (successful or not, but not empty) is **appended at once**, so that
  history is not lost if the program ends abnormally. A statement that is the same as the one
  before it is not added again.
- At most 1000 entries are kept.
- A history file that cannot be read or written gives one warning on stderr. The REPL still
  starts. History problems MUST NOT stop the REPL.

## 5.4 Script mode

- Runs each statement in order, in one session, after the RC file.
- Whether statements are echoed is set by `--echo` (§5.2). By default they are when stdout is a
  terminal, and not when it is a pipe or a file.
- When echoing, successful statements print as in the REPL (§5.6). Otherwise only the plain value
  (§5.6) is printed for expressions and assignments, and definitions print nothing. List commands
  always print their list.
- When echoing, an empty statement (§2.1: a blank line or a line with only a comment) is copied
  to stdout as it is written, so that the output keeps the script's comments and sections. A
  comment after a statement is not copied: the echo is the canonical rendering (§2.7). Otherwise
  empty statements print nothing.
- When echoing, a command (§3.9) is shown before its output, as in the REPL (§5.6), so that the
  output cannot be mistaken for a line of the script. Otherwise only the output is printed.
- Errors print a diagnostic on stderr, with `FILE:LINE:` in front (lines count from 1), and
  **execution continues** with the next statement.
- For a statement that spans several lines (a block), `LINE` is the line that holds the start of
  the error's span, and the diagnostic shows that line. A block still open at the end of the file
  is an *unclosed block* error at the line of its `{`.
- The exit code is 0 if every statement succeeded, otherwise 1.

```
$ printf '$r = 2\npi $r^2\n' | rustcalc3 --no-rc | cat
2
12.56637061
```

## 5.5 RC file

- The default location is `$XDG_CONFIG_HOME/rustcalc3/rc`, or the platform equivalent. It can be
  changed with `--rc` or the environment variable `RUSTCALC3_RC`; `--rc` takes priority.
- It runs in REPL, script **and one-shot** mode, so that user functions and variables can be used
  everywhere. `--no-rc` turns it off.
- Its statements run like script lines, but **silently**: a successful statement prints nothing.
- An error prints `rc:LINE:` (lines count from 1, chosen as in §5.4), then the diagnostic, on
  stderr. Execution continues with the next statement. RC errors do not change the exit code of a one-shot or script
  run.
- If the default RC file does not exist, nothing happens and nothing is printed. The REPL
  writes a template on its first start (§5.3), and `--init` writes one on request. If a file named with `--rc` or `RUSTCALC3_RC` does not exist, that is an error
  (exit code 2).

Example RC file:

```
// constants I use
$g = 9.80665          // standard gravity
#fall $t = $g $t^2 / 2
```

## 5.6 Output of each statement

| Statement | REPL output (stdout) |
|---|---|
| expression | `[ <echo> ] => <value>` |
| variable assignment | `[ $<name> = <echo of body> ] => <value>` |
| function definition | `[ #<name>(<$params, …>) = <echo of body> ]` |
| `$` | one `[ $<name> => <value> ]` line per variable, sorted, or `No variables` |
| `#` | one `[ #<name>(<$params, …>) = <echo of body> ]` line per function, sorted, or `No functions` |
| command | `[ <command> ] => <output>`, or, when the output of §3.9 has several lines, `[ <command> ]` and then each line of the output indented by two spaces |

`<command>` is the command as written, without a trailing comment. Showing it makes clear that
the line after it is output of the program, and makes the output look the same in every mode.
A command without output, such as `:quit`, prints nothing.

A result that is marked approximately decided is followed by a note on **stderr** (§6.4).

**Settings.** A statement with a `with` clause (§2.5.3) is followed by a line, indented by two
spaces, that lists the settings that made a difference to the result, whatever `show_inputs`
is. It comes before the inputs line:

```
> 9.8 km/L to mi/gal with precision 3
[ 9.8 km/L to mi/gal ] => ≈ 23.1 mi/gal
  with: display.precision 3
```

**Inputs.** With the `show_inputs` setting on (§3.9), an expression or assignment is followed
by a line, indented by two spaces, that lists the values it read from the session:

```
> :set show_inputs on
[ :set show_inputs on ] => session.show_inputs = "on"
> $r = 2
[ $r = 2 ] => 2
> pi * $r^2 + _
[ π × $r² + _ ] => ≈ 14.56637061
  inputs: $r = 2, _ = 2
```

- The inputs are `$` variables (including `$ans`), `_N` and `@N` (§3.5), each once, in the
  order the statement first read them, written as in the statement.
- Names that the statement does not read from the session are not listed: block bindings
  (§2.5.2), parameters, and names read inside a user function that the statement calls.
- There is no line if the statement reads nothing from the session, or if its body is only one
  name (`$r`, `$y = $r`), whose value is the result.
- Each value is shown in brief: its result text (§3.2.1) if it fits in 14 columns, otherwise its
  exact form if that fits in 12 (`2√2`), otherwise a rounded decimal in 12 columns. An
  approximate value is written with `≈` in place of `=`: `_ ≈ 0.3333333333`.
- The REPL turns `show_inputs` on when it starts, before the RC file runs (§5.3). In every other
  mode it is off unless set. Without `--echo`, script and one-shot modes print only the plain
  value, with no inputs.

`<value>` uses the result format (§3.2.1). `<echo>` uses the canonical rendering (§2.7).

A one-shot argument can hold a whole block, written with `;` or with newlines inside the
argument: `rustcalc3 '{ $s = 2; $s^2 }'`.

In **one-shot** mode, the statement is echoed or not as set by `--echo` (§5.2). When echoing, it
prints as in the REPL. Otherwise only the plain
value is printed. A one-shot definition or list prints the same as in the REPL either way. Exit
codes are in §5.8.

The **plain value** is meant for programs. It is one number, in the result format
(§3.2.1) without `≈` and without an exact form, followed by the units: the exact decimal or
fraction if the value has one that is shown in full, otherwise the rounded decimal. Values in
another base (§3.2.3) and multiples (`6 × 30 min`, §7.7) are shown as usual. A note about an
approximately decided result still goes to stderr.

| Result | Plain value |
|---|---|
| `14` | `14` |
| `≈ 0.6666666667` | `0.6666666667` |
| `2√2 ≈ 2.828427125` | `2.828427125` |
| `9π cm² ≈ 28.27433388 cm²` | `28.27433388 cm²` |
| `18/77` (format fraction) | `18/77` |
| `≈ 1` (approximately decided) | `1`, and the note on stderr |

```
$ rustcalc3 '2 + 3 × 4'
[ 2 + 3 × 4 ] => 14
$ rustcalc3 '2 / 3' | cat
0.6666666667
$ rustcalc3 --echo=never 2 + 3 '*' 4
14
```

Shells give special meaning to `*`, `!`, `$`, `#`, `(`, `)`, `{`, `}`, `;` and `'`. Users SHOULD
quote the expression in single quotes. The help text MUST say so. A radix literal (`16'ff`)
contains `'`, so inside single quotes it must be written as `16'\''ff`; the `0x`, `0o` and `0b`
prefixes avoid this.

## 5.7 Colour

Colour is on when `--color always` is given. It is also on when `--color auto` is given (the
default), the output stream is a terminal, and the environment variable `NO_COLOR` is not set or
is empty. stdout and stderr are checked separately.

The styles come from the **theme** (§5.10). The `default` theme has these styles:

| Part | Style |
|---|---|
| number | default |
| operator | green, bold |
| function (builtin) | green, bold |
| function (user) | magenta, bold, `#` not bold |
| variable | green, bold, `$` not bold |
| constant | yellow |
| unit | yellow |
| keyword (`to`, `where`, target words) | cyan |
| paren | red |
| punctuation | default |
| `=` in definitions | cyan |
| result value | blue |
| an echoed command (§5.4) | cyan |
| diagnostics | as in §6.3 |

With colour off, the output MUST be exactly the plain text in the examples of this spec.

## 5.8 Exit codes

| Code | Meaning |
|---|---|
| 0 | success; REPL ended normally |
| 1 | one-shot statement failed, or any script statement failed |
| 2 | usage error, or an RC, script or theme file named explicitly could not be read |

## 5.9 Files and environment

| Item | Default |
|---|---|
| RC file | `$XDG_CONFIG_HOME/rustcalc3/rc` (platform equivalent on macOS and Windows) |
| History | `$XDG_STATE_HOME/rustcalc3/history` (platform equivalent) |
| Config file | `$XDG_CONFIG_HOME/rustcalc3/config.toml` (platform equivalent) |
| Themes | `themes/NAME.toml` in the folder of the config file |
| `RUSTCALC3_RC` | overrides the RC file path |
| `NO_COLOR` | turns off colour in `auto` mode |

`$XDG_CONFIG_HOME` and `$XDG_STATE_HOME` are used on **every** system when they are set to an
absolute path, so the layout is the same on macOS and Windows as on Linux. A relative value is
ignored. When they are not set, Linux uses `~/.config` and `~/.local/state`, and macOS and
Windows use the system's folders: `~/Library/Application Support/rustcalc3` on macOS, and
`%APPDATA%\rustcalc3\config` on Windows.

## 5.10 Config file and themes

The **config file** holds settings of the program itself, as opposed to the RC file (§5.5),
which holds statements. It is a TOML file with these settings, all strings:

| Key | Value |
|---|---|
| `theme` | the name of a theme, as for `--theme` |
| `prompt` | the template of the REPL prompt (§5.10.1); default `"{@paren}{time} [{@number}{n}{@paren}]{reset} {@hint}{elapsed:100ms}{reset} {@error}{status}{reset}{@result}{ans}{reset} {@keyword}❯{reset} "` |
| `continuation_prompt` | the template of the prompt while a block is open; default `"{@paren}{depth}...{reset} {@keyword}❯{reset} "` |

A missing config file is not a problem. A file that cannot be read or is not valid TOML, an
unknown key, a value that is not a string, or a theme that cannot be found gives one
**warning** on stderr for each problem, and the program continues with the `default` theme and
the default prompts. Problems with the config file MUST NOT stop
the program, and do not change the exit code. When colour is off for both stdout and stderr
(§5.7), no style can be shown, so the theme of the config file is not read and its problems
give no warning; a theme named with `--theme` is still read.

The program registers these settings with the session (§3.9.3), in the namespace `repl`:
`repl.theme`, `repl.prompt` and `repl.continuation_prompt`. `:config` lists them after the
session's settings, with the source `config file`, `option` (`--theme`, `--set`) or the place
of the `:set`. The prompts can change while the program runs: `:set prompt "{n}> "` takes effect
at the next prompt, and `:config reset prompt` brings back the default. A template with a
problem is an *invalid argument* error, and the prompt does not change. The theme cannot change
while the program runs, since output colours are chosen at the start: `:set theme` and
`:config reset theme` are *invalid argument* errors, with a hint to set it in the config file or
with `--theme`.

<!-- not tested -->
```
> :set prompt "[{n}] > "
[ :set prompt "[{n}] > " ] => repl.prompt = "[{n}] > "
[2] > :get repl
[ :get repl ]
  repl.theme               = "default"
  repl.prompt              = "[{n}] > "  (differs, from session)
  repl.continuation_prompt = "{@paren}{depth}...{reset} {@keyword}❯{reset} "
```

A **theme** is a TOML file that sets a style for each part of the output:

| Key | Part |
|---|---|
| `number` | number literals in the echo |
| `operator` | operators and comparisons |
| `function` | builtin function names and `√` |
| `user_function`, `user_function_sigil` | the name and the `#` of a user function |
| `variable`, `variable_sigil` | the name and the `$` of a variable |
| `constant` | `π`, `τ`, `φ`, `e` |
| `unit` | units |
| `keyword` | `to`, `where` and target words |
| `paren` | `( ) { }` |
| `punctuation` | `,` and `;` |
| `definition` | the `=` of a function definition |
| `result` | the value after `=>`, and a plain value (§5.6) |
| `command` | an echoed command (§5.4) |
| `error`, `caret`, `hint` | the word `error`, the carets, and the word `hint` (§6.3) |
| `bracket_match` | a bracket and its partner at the cursor, while typing (§5.3) |
| `heading` | the headings of `:help` and `:examples` (§3.9) |

- A **style** is a list of words separated by spaces: `bold`, `dim`, `italic`, `underline`; a
  colour, which is one of `black red green yellow blue magenta cyan white`, the same with
  `bright_` in front, `#rrggbb`, or a number 0–255; `on` followed by a colour, for the
  background; or `none` for no style.
- A part that a theme does not set keeps its style from the `default` theme.
- An unknown key, a value that is not a string, or a style that is not understood gives a
  warning, and that part keeps its default style.
- Spaces between items are never styled.

**Finding a theme.** A name that contains `/` or ends with `.toml` is a path to a theme file.
Otherwise `themes/NAME.toml` in the folder of the config file is used if it exists, then a
**built-in** theme with that name. The built-in themes are:

| Name | Description |
|---|---|
| `default` | the styles in §5.7 |
| `mono` | bold, dim, italic and underline only, for any terminal colours |
| `catppuccin-latte` | the Catppuccin Latte palette, for light backgrounds |
| `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha` | the other Catppuccin palettes, for dark backgrounds |

`--theme` wins over the config file. A theme named with `--theme` that cannot be found or read,
or that is not valid TOML, is an error (exit code 2). `--dump-theme` prints a built-in theme as
a complete, commented file, from which users can make their own.

### 5.10.1 Prompt templates

A prompt template is text with **brace groups**. Text outside braces is shown as written; `{{`
and `}}` show a brace. A brace group is one of:

| Group | Shows |
|---|---|
| `{time}`, `{time:FORMAT}` | the local time, by default `%H:%M:%S`; FORMAT is a `strftime` format |
| `{date}`, `{date:FORMAT}` | the local date, by default `%Y-%m-%d` |
| `{n}` | the number of the next statement, from 1; empty statements do not count (§3.5) |
| `{ans}`, `{ans:WIDTH}` | `$ans` in at most WIDTH display columns (below), by default 8; nothing if there is no `$ans` |
| `{status}`, `{status:TEXT}` | TEXT if the last statement failed, otherwise nothing; by default `✗ ` |
| `{elapsed}`, `{elapsed:MIN}` | how long the last statement took (§5.12), whatever the `timing` setting; nothing before the first statement, or if it took less than MIN. MIN is a number and a unit, `ns`, `us` or `µs`, `ms`, `s`, `min` or `h`, such as `500ms` or `1.5s`. Empty statements keep the time of the one before |
| `{precision}`, `{format}`, `{base}`, `{units}`, `{compare}` | the value of the setting, as `:set` shows it |
| `{vars}`, `{funcs}` | the number of variables, not counting `$ans`, and of user functions |
| `{depth}` | the number of open blocks; 0 in `prompt` |
| a style, such as `{bold green}` or `{#cba6f7}` | the text after it in that style, in the words of a theme (§5.10) |
| `{@PART}`, such as `{@keyword}` | the text after it in the style that the theme gives PART |
| `{reset}` | the text after it without a style |

- A style lasts until the next style group or `{reset}`, and the prompt always ends without a
  style. When colour is off (§5.7), style groups show nothing.
- Each value is shown on one line: a control character in a value is shown as a space.
- `{ans}` shows the plain value of `$ans` (§5.6), with the number in at most WIDTH columns
  where it can be. The units and the base prefix (`0x`, `16'`) are always shown in full, and do
  not count. A number that does not fit is rounded to fewer significant digits: for each number
  of digits P from `precision` down to 1, first in the usual notation (§3.2.1), then in
  scientific notation (`1.2e5`). The first number that fits is shown. `{ans:0}` shows the plain
  value without a limit.
- A number in another base is rounded the same way, in that base. Its scientific notation
  writes the power of the base in superscript, as `0x1×16¹⁶` or `16'1.8×16⁻³`, since `e` is a
  digit in some bases.
- Decimal scientific notation follows the `exponent` setting (§3.9): `1.07e301` or
  `1.07×10³⁰¹`.
- The sign and the exponent count, but are never dropped: if not even one digit fits, the number
  is shown with one digit in scientific notation, such as `1e301`, and is wider than WIDTH.

  | `$ans` | `{ans:4}` | `{ans}` |
  |---|---|---|
  | `2/3` | `0.67` | `0.666667` |
  | `2^1000` | `1e301` | `1.07e301` |
  | `123456` | `1e5` | `123456` |
  | `3 * pi cm^2` | `9.42 cm²` | `9.424778 cm²` |
  | `(2^1000) km/h` | `1e301 km/h` | `1.07e301 km/h` |
  | `2/3`, with `format fraction` | `2/3` | `2/3` |
  | `1/3`, with `base hex` | `16'0.55` | `16'0.555555` |
  | `2^64`, with `base hex` | `0x1×16¹⁶` | `0x1×16¹⁶` |
  | `2^64 + 2^60`, with `base hex` | `0x1×16¹⁶` | `16'1.1×16¹⁶` |

- When a value group shows nothing, such as `{ans}` before the first result, `{status}` after
  a success or `{elapsed:1s}` after a quick statement, one space directly after it is dropped. Style groups between them do not count. So
  `{status}{ans} ❯` shows `❯` with no gap before the first result.
- An unknown group, an unknown part, an argument to a group that takes none, a bad FORMAT or
  WIDTH, a lone `{` or `}`, or a line break is a problem with the template: the REPL gives a
  warning and uses the default prompt for that key. Templates are only read in the REPL, so
  these warnings are not given in other modes.
- The time is the local time of the system, read before each prompt is shown. Tests MUST NOT
  depend on it.

Example:

```toml
prompt = "{dim}{time:%H:%M}{reset} {@hint}{status}{reset}{@result}{ans}{reset} > "
continuation_prompt = "{dim}{depth}...{reset} "
```

## 5.11 Loading files

`:load PATH` (§3.9) runs the statements of a file in the current session, in every mode: the
REPL, script mode, one-shot mode, the RC file and files that are loaded. Variables, functions and
settings that the file makes stay afterwards, as if its lines had been typed.

- **The path.** `~/` at the start is the home folder (`$HOME` if it is set, on every system).
  A relative path starts from the folder of the file that holds the `:load`: the script, the RC
  file or a loaded file. In the REPL, in one-shot mode and for a script read from stdin, it
  starts from the current folder.
- **Running.** The file is split into statements and run as in script mode (§5.4). Errors are
  reported with `FILE:LINE:` in front, where FILE is the path as resolved, and running continues
  with the next statement. `:quit` in a loaded file stops reading that file only.
- **Output.** Statements print as in script mode: in the REPL with the echo, elsewhere as
  `--echo` says (§5.2); in the RC file, nothing. When the echo is on, a line on stderr follows
  the file's output: `loaded PATH: N statements`, with `, E failed` if any statement failed and
  `, interrupted` if Ctrl-C stopped it, and with the `timing` setting on, ` in TIME`, the time
  the file took (§5.12). A nested `:load` counts as one statement, and empty statements are not
  counted.
- **Failure.** The `:load` statement fails if any statement of the file failed: the exit code of
  a script or one-shot run is then 1, and in the REPL, `{status}` (§5.10.1) shows it.
- **Errors of the command.** A file that cannot be read, a file that is already being loaded (a
  loop, directly or through other files), or nesting deeper than 16 files is a *load failed*
  error (§6.1) at the path, and nothing of the file runs. The script and the RC file count as
  being loaded while they run. The reason a file cannot be read has the same words on every
  system for a missing file, a denied permission and a folder (`No such file or directory`,
  `Permission denied`, `Is a directory`); other reasons are the system's.
- **Ctrl-C** stops the statement that is running and the rest of the file, and of every file
  that loaded it. The statements that ran stay done.

```
$ cat lib/physics.calc
// Free fall.
$g = 9.80665
#fall $t = $g $t^2 / 2
$ rustcalc3
> :load lib/physics.calc
// Free fall.
[ $g = 9.80665 ] => 9.80665
[ #fall($t) = $g × $t² ÷ 2 ]
loaded lib/physics.calc: 2 statements
> #fall(3)
[ #fall(3) ] => 44.129925
```

## 5.12 Timing

The program can show how long a statement took. There are four ways to ask:

- **The `timing` setting** (§3.9): `:set timing on` shows the time of every expression and
  assignment, also when it fails. Definitions, lists and commands are not timed. `:load` is not
  timed itself: the statements of its file are, and with the echo, its summary line ends with
  the time the whole file took: `loaded lib.calc: 12 statements in 3.4 ms`. `timing` belongs to
  the session, like `seed`: after `with`, it is an *invalid argument* error (§2.5.3). It is off
  by default.
- **`:time STATEMENT`** runs one statement and shows its time, whatever the setting. The
  statement is any statement, also a command: `:time :load lib.calc` gives the time of the whole
  file. It does everything the statement does without `:time`, so `:time $x = 2^100` assigns
  `$x` and `$ans`. The echo, errors and carets show the statement without `:time`. History keeps
  the line as typed. `:time` with nothing after it, or only a comment, is an *invalid argument*
  error, "`:time` needs a statement", at `:time`. The statement must start on the line of
  `:time`; a block that it opens may go on over more lines (§2.1).
- **`--time`** (§5.2) is `:set timing on` as an option.
- **`{elapsed}`** in a prompt (§5.10.1) shows the time of the last statement in the REPL,
  whatever the setting.

**What is timed.** The time runs from when the statement is handed to the session until its
result text is ready: reading it, evaluating it and formatting the result, which for a computed
real is where most of its digits are computed (§3.1). Printing is not timed. For a command of
the program, such as `:load`, the time includes what the command does, and so also the output
of a loaded file. The time is the wall-clock time.

**Output.** The time is shown on **stderr** in every mode, so that stdout never depends on it:

- In the REPL and in one-shot mode, the line `  time: 4.56 ms`, indented by two spaces, after
  everything else that the statement printed: the result, `with:` and `inputs:` lines (§5.6), a
  note (§6.4) or the diagnostic. `:copy` (§5.3) leaves it out.
- In script mode and in loaded files, the line `FILE:LINE: time: 4.56 ms`, as for notes (§5.4).
- The RC file prints nothing, so it shows no times. `:set timing on` in the RC file turns timing
  on for the session that follows.

<!-- not tested -->
```
> :time 2000!
[ 2000! ] => ≈ 3.316275092e5735
  time: 712 µs
> :set timing on
[ :set timing on ] => session.timing = "on"
> pi with precision 1000
[ π ] => π ≈ 3.14159265358979323846…
  with: display.precision 1000
  time: 2.1 ms
$ rustcalc3 --time '3000!'
4.149359603e9130
  time: 1.31 ms
```

**The format of a time.** At most 3 significant digits, with trailing zeros after the point
dropped, in the largest of `ns`, `µs`, `ms` and `s` that keeps the number at least 1: `850 ns`,
`12.3 µs`, `4.5 ms`, `1.2 s`. A time that would round to 60 s or more is shown in whole minutes
and seconds, `2 min 5 s` or `1 min`, and from an hour in hours and minutes, `1 h 3 min` or
`1 h`.

- Times depend on the machine and change from run to run. Tests MUST NOT depend on them, only
  on where the lines are and on their form.
