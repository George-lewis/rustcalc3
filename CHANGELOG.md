# Changelog

All notable changes to rustcalc3. Versions follow [Semantic Versioning](https://semver.org/);
before 1.0, a minor version can change behaviour.

## Unreleased

### Changed

- Faster: exact and high-precision results are shown 2–7× sooner (`2000!` 11.2 → 1.5 ms,
  `pi with precision 1000` 12.4 → 6.0 ms), and other work about 1.3× sooner. Big numbers now
  use the `dashu` crates, release builds use thin LTO, and exact numbers are rounded without
  reducing fractions.
- Statements run on the main thread when its stack limit is big enough, which saves about
  0.2 ms at start and a thread round trip per statement. Suggestions for unknown names and
  square roots of exact numbers are faster. Built-in themes load without parsing their files.
  Without `--seed`, the random number generator is seeded when a statement first uses it.
- With colour off for both stdout and stderr, the config file's theme is not read, so problems
  with it give no warning (spec §5.10). A theme named with `--theme` is still checked.
- The Linux glibc downloads link glibc statically and start about 0.45 ms sooner. The Linux
  musl downloads use jemalloc, which makes heavy work 1.5–2× faster on them.
- Command-line options are parsed by rustcalc3 itself instead of clap: it starts about 13%
  sooner (0.59 → 0.52 ms) and the download is about 670 KiB smaller. Options behave as before;
  `-h` and `--help` now print the same help, without colour, and errors are not coloured.
- Release builds use profile-guided optimisation: user functions and scripts run 10–38%
  faster, big-number work 5–17%. User function calls are also about 1.4× faster from changes to
  the evaluator: smaller values, and whole numbers added without fractions.

### Fixed

- A computed real too large to write out, such as `31^(pi*1e12)`, crashed rustcalc3 when shown
  or compared. It is now shown to P digits (`≈ 9.58281635e4685250941194`); comparing it with a
  nonzero number, rounding it, taking its sine or showing it in full in another base is a *too
  complex* error.

## 0.1.2 - 2026-12-22

### Changed

- `:clear` now clears the screen, as Ctrl-L does. The old `:clear`, which removes all
  variables, functions and earlier results, is now `:reset`.

### Added

- `:version` prints the version, the git commit it was built from and the target, for bug
  reports: `rustcalc3 0.1.2 (72e3ce2fc 2026-12-22, x86_64-unknown-linux-gnu)`.
- `:about` prints a short description and the address of the repository.

## 0.1.1 - 2026-12-18

### Changed

- `--init` replaces `--init-rc` and `--init-config`. It writes the RC file and the config file
  from their templates, keeps files that exist, and prints one line per file (`created`,
  `exists`). `--init-rc` and `--init-config` are removed.
- `--init=overwrite` restores the templates. Each old file is kept as `NAME.bak`. A file that
  already holds the template is left alone, with no backup.

### Added

- On its first start, when the config folder does not exist, the REPL writes the RC file and
  the config file. They hold only comments, so nothing changes until you edit them. A file you
  delete later is not written again. One-shot and script mode never write files.

## 0.1.0 - 2026-12-18

First release. Binaries for Linux (x86_64 and aarch64, glibc and musl), macOS (Apple Silicon
and Intel) and Windows (x86_64), with shell and PowerShell installers.

- Exact rationals, and exact forms with π, e, roots and logarithms; computed reals to as many
  correct digits as asked for, marked `≈` when rounded.
- Units and dimensions on every value, with conversion by `to`.
- Variables (`$name`), user functions (`#name`) with recursion, `if`, `where` and blocks.
- Literals and output in bases 2 to 36, and bitwise functions.
- Complex numbers, exact where the parts are, with an optional polar display.
- REPL, one-shot and script modes; an RC file, `:load`, a config file, colour themes and
  custom prompts.
- `XDG_CONFIG_HOME` and `XDG_STATE_HOME` are used on every system when set; `~/` in `:load`
  uses `HOME` when set; file errors have the same words on every system.
