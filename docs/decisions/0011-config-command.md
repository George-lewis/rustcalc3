# 0011 — `:config`, namespaced settings and user limits

- **Status:** accepted (Q33). Supersedes the "not settings" part of decision 0008.
- **Date:** 2026-12-24
- **Spec:** §2.5.3 (`with`), §3.1 (size and work limits), §3.6.4 (recursion), §3.9 (commands,
  settings, the list, settings of the program), §5.2 (options), §5.10 (the `repl` settings),
  §6.1 (`size-limit`, `too-complex`, `recursion-limit`)

## Context

Settings had flat names (`precision`, `display`, `exact_bits`, `max_depth`), and `:set` alone
listed values without saying which had been changed or where. The work limits of computed reals
(decision 0008) were fixed constants: a statement such as `9000!` or a deep recursion failed,
and the only way forward was a setting whose unit (bits) and name did not say what it did. The
theme and prompts, the settings of the program, could only be read in `config.toml`.

## Decision

1. **`:config`** lists every setting with its value; one whose value is not its default, or that
   was set, shows the default and where the value came from: `option`, `config file`, a file and
   line (`rc:3`), or `session`. `:config get NAME` shows one setting with what it does and the
   values it takes, or the settings of a namespace. `:config set NAME VALUE` changes one, and
   `:config reset [NAME]` puts settings back. `:set` and `:get` stay as short forms, and `:set`
   or `:get` alone is `:config`.
2. **Namespaces.** `display.*` (precision, format, exponent, polar, base, units), `compute.*`
   (complex, compare, compare_digits), `limits.*` and `session.*` (seed, show_inputs, timing).
   A short name works wherever a setting is named; output and errors use the full name.
   `display` as a setting became `display.format`.
3. **Every work limit is a setting**, under `limits.*`, in decimal digits where the unit is
   digits: `exact_digits` (19,728, the digits of 2^65536), `call_depth` (256), `real_size`
   (100,000), `real_depth` (10,000), `work_digits` (78,913, 2^18 bits) and `written_digits`
   (5,050,446, 2^24 bits). The defaults are the old fixed values. Each has a top set by memory:
   neither deep calls nor deep reals use the native stack, so a real a million operations deep
   takes about 7 s and 240 MB.
4. **Errors teach the limits.** The message names the setting; the hint gives a value that lets
   the statement go further, with the statement itself when it is short:
   `hint: 9000! with exact_digits 32000, or :set exact_digits 32000`. The value is the need,
   when it is known, or twice the current value, rounded up to two significant digits.
5. **The core describes settings as data** (`SETTINGS`: name, values, what it does; entries with
   value, default and source), so that `:config`, the hints and a future settings panel read one
   definition.
6. **Settings of the program are registered by name.** The CLI registers `repl.theme`,
   `repl.prompt` and `repl.continuation_prompt`. The session resolves their names, gives hints
   across both sets, refuses clashes at registration and refuses them after `with`, and passes
   `:config get/set/reset` of them back to the program. It never checks or keeps their values.
   The prompts can change while the program runs; the theme cannot.
7. **Options.** `--set NAME=VALUE` changes any setting. Only the common settings keep options of
   their own: `--precision`, `--format`, `--exponent`, `--polar`, `--base`, `--units`,
   `--complex`, `--seed`, `--time`.
8. **No compatibility.** This is release 0.3.0. The old names (`display` as a setting,
   `exact_bits`, `max_depth`) and options (`--display`, `--strict`, `--compare`,
   `--compare-digits`, `--exact-bits`, `--max-depth`) are unknown, with no pointer to the new
   ones beyond the usual "did you mean" hints.

## Considered and not chosen

- **Merging the calculator settings into `config.toml`**, or renaming it: the RC file holds
  statements, and settings are statements there.
- **Naming the command `:settings`:** no clash with "config file", but the theme and prompt would
  not be visible from inside the calculator.
- **No registration**, with program settings always written in full and every unknown namespace
  passed on: simpler, but no short names, no hints across both sets and no clash checks.
- **Aliases for the old names:** kept the old units (bits) alive and doubled every list.
- **A `limits normal|large|huge` preset:** maybe later.

## Consequences

- RC files and scripts that use `:set display`, `exact_bits` or `max_depth` must be changed.
- `with` reports a limit only when the session's value would have stopped the statement.
- `Config` in the core has `limits: Limits` in place of `exact_bits` and `max_depth`, and
  `Outcome` has `Settings` and `FrontEnd`.
