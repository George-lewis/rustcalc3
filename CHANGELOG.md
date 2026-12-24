# Changelog

All notable changes to rustcalc3. Versions follow [Semantic Versioning](https://semver.org/);
before 1.0, a minor version can change behaviour.

## Unreleased

### Fixed

- Whole numbers in commands and options take `_` separators, as numbers in statements do:
  `:set exact_bits 1_000_000` and `--exact-bits 1_000_000` work.

### Added

- Timing. `:time STATEMENT` runs a statement and shows how long it took. `:set timing on`, or
  the `--time` option, shows the time of every expression and assignment, and the total time
  of `:load`. The `{elapsed}` prompt group shows the time of the last statement, or with
  `{elapsed:500ms}`, only a slow one. The default prompt shows it after a statement that took
  100 ms or more. Times go to stderr, so stdout does not change.

## 0.2.2 - 2026-12-24

### Fixed

- `:about` now names the C library on Windows (the Microsoft C runtime, linked statically) and
  on macOS (libSystem). Before, it named it only on Linux.

## 0.2.1 - 2026-12-23

### Added

- `:about` says how the program was built: the compiler, the target, the C library and whether
  it is linked statically (with the glibc version for the static Linux downloads), the
  allocator, and whether profile-guided optimisation was used.
- The downloads embed their dependency list, so `cargo audit bin rustcalc3` (and other
  scanners) can check a binary for crates with known vulnerabilities.

## 0.2.0 - 2026-12-23

### Changed

- Much faster. Measured against the 0.1.2 downloads for x86_64 Linux, with output identical on
  the spec examples, the bench scripts, 6,090 statements with typos, 598 high-precision results
  and 300 square roots (medians of 15 runs):

  | Workload | 0.1.2 glibc | 0.2.0 glibc | 0.1.2 musl | 0.2.0 musl |
  |---|---|---|---|---|
  | Startup (`rustcalc3 1+1`) | 1.28 ms | 0.56 ms | 0.82 ms | 0.58 ms |
  | `2000!` | 11.0 ms | 0.75 ms | 10.4 ms | 0.90 ms |
  | `pi with precision 1000` | 12.1 ms | 2.1 ms | 11.2 ms | 2.4 ms |
  | `exp(1) with precision 1000` | 16.7 ms | 1.4 ms | 18.0 ms | 1.8 ms |
  | `ln(10) with precision 1000` | 37.2 ms | 3.3 ms | 75.2 ms | 3.6 ms |
  | `sqrt(2) + sqrt(3) == sqrt(5 + 2 sqrt(6))` | 2.1 ms | 0.67 ms | 2.8 ms | 0.83 ms |
  | `#fib(18)` | 14.0 ms | 3.0 ms | 18.5 ms | 3.2 ms |
  | 524,287 user function calls | 600 ms | 125 ms | 915 ms | 124 ms |
  | 1,377-statement script | 142 ms | 27 ms | 207 ms | 27 ms |
  | 6,090 statements with typos | 1,223 ms | 199 ms | 2,537 ms | 208 ms |
  | 260 high-precision logs, trig and roots (script) | 936 ms | 90 ms | 1,443 ms | 92 ms |

  Where it comes from: big numbers use the `dashu` crates, and exact numbers are rounded
  without reducing fractions; π, e^q, ln and atan of small exact fractions are summed by binary
  splitting; the evaluator copies less (smaller values, literals worked out once, whole numbers
  added without gcds); "did you mean" checks only words that can be close; statements run on
  the main thread when its stack limit allows; built-in themes load from a table; options are
  parsed without clap; release builds use thin LTO and profile-guided optimisation. The Linux
  glibc downloads link glibc statically, and the musl downloads use jemalloc. Measurements of
  each change are in `docs/performance.md`.
- With colour off for both stdout and stderr, the config file's theme is not read, so problems
  with it give no warning (spec §5.10). A theme named with `--theme` is still checked.
- `-h` and `--help` now print the same help, and help and option errors are not coloured.
  Options themselves behave as before.
- Without `--seed`, the random number generator is seeded when a statement first uses it.
- The Linux glibc downloads include glibc's LGPL notice (`licenses/`), since glibc is linked
  into them.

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
