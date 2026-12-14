# 0009 — Prompt templates

- **Status:** accepted (Q23). Q23a: prompts can use theme styles with `{@part}`. Q23b: `{ans}`
  is limited to a width by rounding, by default 5 columns.
- **Date:** 2026-12-14

## Context

The REPL prompt is fixed: `> `, and `… ` while a block is open (§5.3). Users who customise their
shell prompt expect to do the same here: show the time, colour the prompt to match the theme, or
show state such as the last result or the current precision.

The config file (§5.10) already holds settings of the terminal program, so it is the place for the
prompt. Themes (§5.10) already define a style syntax (`bold #cba6f7`), which prompts can reuse.

Three technical points shape the design:

- **Cursor position.** rustyline measures the prompt to place the cursor. Escape codes in the
  prompt text make it measure wrongly, and line editing breaks. rustyline's `Highlighter` has a
  `highlight_prompt` hook: the editor is given the plain prompt, and the hook returns the styled
  version for display only.
- **Local time.** The standard library cannot find the local time zone. A date-time crate is
  needed.
- **Determinism.** Tests must not depend on the clock or the machine's time zone.
- **Themes.** A style written directly in a prompt (`{bold #cba6f7}`) does not change with the
  theme: a pale colour chosen for a dark theme is hard to read after a switch to a light one.

## Options considered

| Option | For | Against |
|---|---|---|
| **A. Fixed strings** (`prompt = "calc> "`) | trivial | no time, no state, no colour |
| **B. Shell-style escapes** (`\t`, `\u`, `\[\e[1m\]`) | familiar to bash users | cryptic; bash needs `\[ \]` around escape codes, a common source of bugs; the codes are bash's, not ours |
| **C. Placeholders in braces** (`{time}`, `{bold green}`) | readable; one syntax for values and styles; styles reuse the theme syntax; the program, not the user, keeps escape codes out of the measured width | a small parser to write and test |
| **D. A script or command that prints the prompt** | unlimited | slow on every line; can hang or fail; needs a process per prompt |

## Decision

**Option C: templates with placeholders.**

### Config keys

```toml
# config.toml
prompt = "{dim}{time:%H:%M}{reset} {status}{bold}calc{reset}> "
continuation_prompt = "{dim}{depth}...{reset} "
```

Both keys are optional. The defaults are `"> "` and `"... "`. (The continuation prompt was `"… "`,
with U+2026, when this record was written. It was later changed to three ASCII full stops.)
Later still, the defaults became templates that show the time, the statement number, the status,
`{ans}` and the block depth (§5.10). There is no command-line option: the prompt is only shown by the REPL, so the config file
is enough.

### Syntax

- `{name}` or `{name:argument}` is a **placeholder**: it is replaced by a value. The argument is
  everything after the first `:`, up to the `}`.
- `{style words}` is a **style**, with the words of a theme style (§5.10): `{bold green}`,
  `{#cba6f7}`, `{underline 208 on 17}`. It applies until the next style or `{reset}`.
- `{@part}` is the style that the current theme gives a part (§5.10): `{@keyword}`,
  `{@result}`, `{@hint}`. It also applies until the next style or `{reset}`. A prompt written
  with `{@…}` follows the theme: `{@keyword}calc` is cyan with `default`, underlined with `mono`,
  `#cba6f7` with `catppuccin-mocha` and `#8839ef` with `catppuccin-latte`. An unknown part is a
  warning, as for an unknown placeholder.
- `{reset}` returns to plain text.
- `{{` and `}}` are literal braces.
- A brace group that is neither a placeholder nor a valid style is a **warning** when the REPL
  starts (`` `prompt`: unknown placeholder or style `{tiem}` ``). That prompt then uses its default. An
  unclosed `{` is treated the same way.
- A newline in a template is a warning, and the default is used. rustyline handles prompts of
  several lines poorly.

### Placeholders

| Placeholder | Value | Argument |
|---|---|---|
| `{time}` | the local time when the prompt is shown; default format `%H:%M:%S` | a strftime format (jiff `strtime`) |
| `{date}` | the local date; default format `%Y-%m-%d` | a strftime format |
| `{n}` | the number of the next statement: 1 at start, plus 1 for each statement that is run (empty lines do not count) | |
| `{ans}` | the value of `$ans` in a limited width (below); empty if there is none | the most columns, default 5; `0` for no limit |
| `{status}` | empty after a statement that succeeded (and at start); `✗ ` after one that failed | the text to show after a failure: `{status:ERR }` |
| `{precision}`, `{display}`, `{base}`, `{units}`, `{compare}` | the current setting, as `:set` shows it | |
| `{vars}`, `{funcs}` | the number of variables (not counting `$ans`) and of functions | |
| `{depth}` | the number of blocks open; 0 in the main prompt | |

A strftime format that jiff cannot use is found when the config is loaded, by formatting the
current time once, and is a warning.

### How `{ans}` is shown (Q23b)

`$ans` can be very long. With `:set display fraction`, `2^1000` is shown with all 302 digits,
and `:set precision 1000` gives results of 1000 digits. A long prompt wraps onto the next line
and makes editing awkward. The options were (examples with `display fraction`):

| Option | 2/3 | 2^1000 | 3π cm² | Against |
|---|---|---|---|---|
| **A. The plain value** (§5.6) | `2/3` | all 302 digits | `9.424777961 cm²` | long values wrap |
| **B. Cut to a width**, then `…` | `2/3` | `1071508607186267…` | `9.424777961 cm²` | misleading: the cut value looks like a number of 16 digits, and a cut can fall inside the units |
| **C. Rounded to N significant digits** | `0.666667` | `1.07151e301` | `9.42478 cm²` | a number of digits does not control the width |
| **D. Limited to a width, by rounding** | see below | | | needs the core to format `$ans` at another precision |

**Decision: D**, with a default of **5 columns**. The argument is the most columns, units
included:

1. The plain value (§5.6) is used as it is if it fits: `14`, or `2/3` with `display fraction`.
2. Otherwise, for each number of significant digits P from the session's precision down to 1,
   the value is formatted in the usual notation, then in scientific notation. The first text
   that fits is used. Scientific notation is needed because the usual notation of a large
   integer does not get shorter with fewer digits: 123456 at one digit is `100000`, 6 columns,
   but `1e5` is 3.
3. If no text fits (a long unit), or the value is shown in another base, where decimal rounding
   would change what the user sees, the plain value is cut and ends with `…`, as a last resort.

| `$ans` | `{ans}` (5) | `{ans:8}` | `{ans:12}` |
|---|---|---|---|
| 2/3 | `0.667` | `0.666667` | `0.6666666667` |
| 2^1000 | `1e301` | `1.07e301` | `1.071509e301` |
| 123456 | `1.2e5` | `123456` | `123456` |
| 3π cm² | `9 cm²` | `9.42 cm²` | `9.424778 cm²` |
| 14 | `14` | `14` | `14` |

The value is never wrong, only less precise, as on the display of a pocket calculator. There is no
`≈`: the prompt is a reminder, and the full value is one `$ans` away. Five columns keep a prompt
short and still show three significant digits of a small decimal. `{ans:0}` shows the plain value
without a limit (option A).

**Conditional text** (`{if error}…{end}`) is not included. `{status:…}` covers the main case. It
can be added when a use case needs it.

### Behaviour

- Templates are parsed once, when the program starts. Each prompt is rendered just before the
  line is read. The time is the time the prompt appears, as in shells; it does not tick while
  waiting.
- rustyline is given the plain text. The styled text is drawn by `Highlighter::highlight_prompt`.
- With colour off for stdout (§5.7: `--color never`, `NO_COLOR`, or not a terminal), styles are
  left out and only the text is shown.
- Values never contain escape codes or newlines; any that would are replaced by a space.

### Implementation

- A module `prompt.rs` in the `rustcalc3` crate:
  - `Template`: a list of pieces (text, style, part, reset, placeholder with argument), parsed
    with the style parser that themes use;
  - `Context`: the values a template needs, including the current time as a
    `jiff::ZonedDateTime`;
  - `Template::render(&mut Context, &Theme, colour) -> (plain, styled)`.
- The REPL loop builds a `Context` before each read. Settings come from `Session::config()`. The
  statement count and the last status are kept by the loop.
- The core gives `Session::summary(width)`: `$ans` as a plain value in at most `width` columns,
  and the numbers of variables and functions. It runs on the evaluation thread, where `$ans`
  is, as a second kind of request. `Session::open_blocks` gives `{depth}`.
- Tests build a `Context` with a fixed time and time zone, so they do not depend on the clock or
  the machine.
- **Dependency:** `jiff` 1.x (Unlicense OR MIT), default features. `ZonedDateTime::now()` uses the
  system time zone (`TZ`, or `/etc/localtime`, or the Windows settings). If none can be found,
  jiff uses UTC.

## Consequences

- The spec gains a prompt section, §5.10.1 (keys, syntax, placeholders, warnings). §5.3 says
  the prompts can be changed.
- `config.toml` gets two keys, and the `--init-config` template shows an example.
- The config file is read by its own module (`config.rs`), separate from themes.
- One new dependency, `jiff`.
- Not included: commands run from the prompt, a prompt on the right side, prompts of several
  lines, and conditional text.
