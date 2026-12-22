# Changelog

All notable changes to rustcalc3. Versions follow [Semantic Versioning](https://semver.org/);
before 1.0, a minor version can change behaviour.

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
