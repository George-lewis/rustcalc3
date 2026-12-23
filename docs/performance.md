# Performance

Measured times for typical workloads, so that later changes can be compared against them. Rerun
the measurements with `benches/run.sh` (see the comment at the top of that file).

## 2026-12-23: dashu, thin LTO and integer-only formatting

This compares two builds:

- **before**: commit `aa2b4b2`, with num-bigint and num-rational and no LTO.
- **after**: commit `1fbcfa8`. It has thin LTO (`b5fdf14`), dashu for big numbers (`2c3cb34`)
  and integer-only formatting (`1fbcfa8`).

The bloodcalc column is a Blood rewrite of rustcalc3 (commit `dc4dabe`). It is for reference
only.

Each time is the median of at least 15 runs (5 for the full test script), measured with
hyperfine 1.19.0 on an AMD Ryzen 7 3800X in an LXC container. Starting the process takes about
1 ms of each time. Both rustcalc3 builds gave the same output on every workload.

| Workload | before | after | Speedup | bloodcalc |
|---|---|---|---|---|
| Startup (`1+1`) | 1.2 ms | 1.2 ms | 1.0× | 0.8 ms |
| `2000!` | 11.2 ms | 1.5 ms | 7.3× | 1.5 ms |
| `pi with precision 1000` | 12.4 ms | 6.0 ms | 2.1× | 5.3 ms |
| `exp(1) with precision 1000` | 14.9 ms | 8.0 ms | 1.9× | 8.7 ms |
| `sqrt(2) with precision 1000` | 5.5 ms | 1.9 ms | 2.9× | 1.7 ms |
| `ln(2)^sin(3) with precision 300` | 7.0 ms | 3.3 ms | 2.1× | 6.1 ms |
| `atan(1/7) * cosh(3/5) with precision 500` | 11.8 ms | 4.8 ms | 2.5× | 10.8 ms |
| `(1/3 + 1/7)^200 == (10/21)^200` | 1.5 ms | 1.3 ms | 1.2× | 0.8 ms |
| `12345 km/h to mi/s with precision 50` | 1.3 ms | 1.3 ms | 1.0× | 0.8 ms |
| `sqrt(2) + sqrt(3) == sqrt(5 + 2 sqrt(6))` | 2.1 ms | 1.5 ms | 1.4× | 0.9 ms |
| `30!^(1/3) with precision 200` | 3.2 ms | 2.1 ms | 1.6× | 2.0 ms |
| `benches/fib.calc`: recursive `#fib(18)` | 15.4 ms | 11.1 ms | 1.4× | 16.6 ms |
| `benches/calls.calc`: about 500,000 user-function calls | 767 ms | 598 ms | 1.3× | 827 ms |
| `benches/tests_light.calc`: 1,377 statements | 163 ms | 123 ms | 1.3× | 94 ms |
| `benches/tests.calc`: the same, plus `#f(22)` | 12.36 s | 8.71 s | 1.4× | 12.80 s |

### Where the time went

Before this change, num-rational reduced every fraction with num-bigint's binary GCD. That GCD
was 80–98% of the time spent showing `2000!` or `pi with precision 1000`. On a large number
against a small one, it is 50–900 times slower than dashu's GCD.

After the change, the GCD takes at most 7% of any workload. The time now goes to the series
kernels for high-precision results and to process startup for short ones.

## 2026-12-23: linking and allocators for the Linux builds

Release builds compared on commit `33f2766` (all output identical). Medians of 20–100 runs,
in one session; run-to-run noise was ±5–14%.

| Workload | glibc, dynamic | glibc, static | musl + jemalloc (static) |
|---|---|---|---|
| Startup (`1+1`) | 1.35 ms | 0.89 ms | 1.14 ms |
| `2000!` | 1.31 ms | 1.02 ms | 1.30 ms |
| `pi with precision 1000` | 5.37 ms | 5.25 ms | 5.36 ms |
| `exp(1) with precision 1000` | 8.08 ms | 7.90 ms | 8.04 ms |
| `sqrt(2) with precision 1000` | 1.77 ms | 1.31 ms | 1.59 ms |
| `atan(1/7) * cosh(3/5) with precision 500` | 4.38 ms | 4.06 ms | 4.39 ms |
| `(1/3 + 1/7)^200 == (10/21)^200` | 1.27 ms | 0.92 ms | 1.19 ms |
| `30!^(1/3) with precision 200` | 1.76 ms | 1.46 ms | 1.73 ms |
| `benches/fib.calc` | 10.8 ms | 9.4 ms | 11.0 ms |
| `benches/tests_light.calc` | 106 ms | 110 ms | 105 ms |
| `benches/calls.calc` | 490 ms | 494 ms | 572 ms |

Decisions taken from this:

- **The Linux glibc releases link glibc statically** (`.github/build-setup.yml`): 0.3–0.45 ms
  faster on every short run, the same on long ones. The archives carry glibc's LGPL notice
  (`licenses/`). A static glibc still loads its NSS modules for user lookups; rustcalc3 only
  makes one when `$HOME` is unset, to find the home folder.
- **The musl releases use jemalloc.** On aarch64 its C code is built with
  `-mno-outline-atomics` (`.cargo/config.toml`): GCC's default there calls atomics helpers in
  libgcc that need glibc's `__getauxval`, which musl lacks. musl's own allocator made heavy work 1.5–2× slower
  (`benches/calls.calc` 888 ms, `atan·cosh` 9.7 ms). On musl, jemalloc was faster overall than
  mimalloc 2 and 3; snmalloc needs a musl C++ compiler and rpmalloc crashed there. On glibc,
  jemalloc, mimalloc 2 and 3, snmalloc and rpmalloc all started 0.2–0.7 ms slower than the
  system allocator, so the glibc builds keep it.

## 2026-12-23: startup, suggestions, constants and the evaluator

Each change was measured against the commit before it, on plain release builds (glibc,
dynamic), with output checked identical by `benches/compare.py` (spec inputs, bench scripts,
6,090 statements with typos) and, from `b9dbaac`, 598 high-precision results and 300 square
roots. Medians of 15–40 runs; the sessions differ, so compare within a row, not across rows.

### Startup

| Commit | Change | Measured |
|---|---|---|
| `31862c0` | Statements run on the main thread when `RLIMIT_STACK` allows (2 MiB release), instead of a 64 MiB thread and a channel | `1+1` 1.25 → 1.04 ms; `2000!` 1.45 → 1.30 ms; `benches/tests_light.calc` 84.5 → 61.5 ms |
| `cd17e79` | Built-in themes come from a generated table; no theme is loaded when colour is off on both streams | `1+1` 1.03M → 0.67M instructions, 1.13 → 1.07 ms |
| `34c2492` | The random number generator is seeded on first use, not at start | `1+1` 1.06 → 1.03 ms (static build 0.59 → 0.56 ms) |

### "Did you mean" and exact square roots

| Commit | Change | Measured |
|---|---|---|
| `efe4588` | Candidates whose length rules them out are skipped | typos 1,298 → 634 ms; `benches/tests_light.calc` 107 → 83 ms |
| `236f0f5` | The edit distance reuses its rows and stops early; unit spellings are built only for the winner | typos 539 → 215 ms; `benches/tests_light.calc` 70 → 58 ms; one typo 1.04 → 0.93 ms |
| `279bcc8` | The trial-division primes are a table plus a sieve built once, not a sieve per call | `sqrt(2) + sqrt(3) == sqrt(5 + 2 sqrt(6))` 4.5M → 1.5M instructions (1.56 → 1.35 ms); 300 square roots 37.7 → 13.7 ms |

### Constants and series (binary splitting)

| Commit | Change | Measured, `with precision 1000` unless noted |
|---|---|---|
| `b9dbaac` | π and ln 2 summed by binary splitting, one division at the end | `pi` 6.5 → 2.6 ms; `exp(1)` 8.1 → 6.8 ms |
| `8f95aa8` | e^q for exact \|q\| ≤ 1 by binary splitting | `exp(1)` 6.9 → 2.0 ms; `atan(1/7) * cosh(3/5)` (500 digits) 4.3 → 2.7 ms |
| `acefadd` | atan(p/q) for \|p/q\| ≤ 1/2 and ln(p/q) by binary splitting | `atan(1/3)` 5.5 → 2.6 ms; `ln(10)` 7.0 → 4.1 ms; `atan(1/7) * cosh(3/5)` 2.7 → 1.8 ms |

### The evaluator

`benches/calls.calc` makes 524,287 calls of a function that adds whole numbers;
`benches/fib.calc` is `#fib(18)`. A profile of the first showed the time in copying values
(a `Quantity` was 312 bytes and moved for every value), in gcds for whole-number sums, and in
redoing per-instruction work.

| Commit | Change | `calls.calc` | `fib.calc` |
|---|---|---|---|
| `1bce9a8` | Instructions run by reference, not cloned each time | 488 → 419 ms | 8.9 → 8.0 ms |
| `185e88a` | Each literal's value is kept with its instruction, per `exact_bits` | 420 → 330 ms | 8.0 → 7.2 ms |
| `5b20f8a` | The rare `to [number] units` pin is boxed: `Quantity` 312 → 192 bytes | 329 → 292 ms | 6.3 → 5.6 ms |
| `cbd9288` | Whole numbers are added, subtracted and multiplied without gcds | 292 → 227 ms | unchanged |
| `075a103` | Two rationals are subtracted without negating a copy | 228 → 220 ms | |
| `72f4e56` | Operators write their result over the operand on the stack | 222 → 211 ms | |
| `be70416` | Display units are stored only when there are some: `Quantity` → 160 bytes | 211 → 202 ms | |
| `83b76a6` | A number's constant form (π·r, √n, ...) is boxed: `Quantity` → 112 bytes | 204 → 190 ms | |
| `1a1f6a3` | A parameter's last read moves it instead of cloning it | 190 → 186 ms | unchanged |

Boxing makes values with units or constant forms allocate; recursion on them was unchanged
within noise. Sharing values through `Rc` was considered and not done: every arithmetic result
is a new value, so it would add an allocation per operation to save a clone per parameter read.

## 2026-12-23: profile-guided optimisation

Every release build is now built twice: first instrumented, to record which code
`benches/pgo/train.calc` and the spec transcript inputs run and how often, then with that
profile (`benches/pgo/profile.sh`, run from `.github/build-setup.yml`). The training input is
kept apart from the bench scripts, so the figures below are not measured on what was trained.

Release builds of the same commit, built as the CI builds them, without and with PGO (all
output identical). Medians of 15 runs, in one session.

| Workload | glibc static | + PGO | musl + jemalloc | + PGO |
|---|---|---|---|---|
| Startup (`1+1`) | 0.70 ms | 0.64 ms | 0.74 ms | 0.70 ms |
| `2000!` | 0.81 ms | 0.72 ms | 1.03 ms | 0.85 ms |
| `pi with precision 5000` | 0.58 ms | 0.56 ms | 0.84 ms | 0.70 ms |
| `benches/fib.calc` | 3.58 ms | 2.63 ms | 3.73 ms | 2.73 ms |
| `benches/calls.calc` | 202 ms | 125 ms | 186 ms | 125 ms |
| `benches/tests_light.calc` | 31.5 ms | 28.3 ms | 29.9 ms | 26.7 ms |
| 300 square roots | 9.24 ms | 8.65 ms | 9.55 ms | 8.96 ms |
| 195 high-precision results | 56.6 ms | 53.4 ms | 57.8 ms | 54.2 ms |
| 6,090 statements with typos | 211 ms | 200 ms | 214 ms | 212 ms |

Notes:

- The interpreter gains most (25–38%): its dispatch and the small-number paths are laid out for
  the cases that happen. Big-number work gains 5–17%.
- Each target is built on a runner that can run it, so every release job makes its own
  profile. This adds one more build (about a minute) to each job.
- The instrumented build for a static glibc keeps termios functions alive that the real build
  drops, and the `libc` crate links them by versioned name, which a static glibc lacks. The
  script aliases them to the plain names so that the instrumented build is static too.

## 2026-12-23: option parsing without clap

clap built a model of all 24 options on every start: about a third of the instructions of
`rustcalc3 1+1` in the release build, and 670 KiB of the binary. `crates/rustcalc3/src/cli.rs`
now parses the options itself, on top of `lexopt` (one small file, no dependencies), with a
fixed help text. On 89 argument lists, the exit codes and stdout are the same as with clap.

| Static glibc + PGO | clap | lexopt |
|---|---|---|
| Startup (`1+1`) | 0.594 ms | 0.516 ms |
| `--help` | 0.646 ms | 0.449 ms |
| Instructions for `1+1` | 387k | 250k |
| Binary | 5,425 KiB | 4,756 KiB |

An empty statically linked Rust program starts in 0.372 ms on the same machine.

## 2026-12-23: a bump allocator (rejected)

The allocator takes 2–12% of the instructions (12% on `benches/tests_light.calc`, 3% on
`benches/calls.calc`). The best a bump allocator could do was measured with one that never
frees (a throwaway experiment outside the repository: `GlobalAlloc` needs `unsafe`, which the
workspace forbids). Output was identical, but it was slower everywhere:

| Plain release build | System allocator | Bump, never frees |
|---|---|---|
| Startup (`1+1`) | 0.84 ms | 1.10 ms |
| `benches/calls.calc` | 187 ms | 218 ms |
| `benches/tests_light.calc` | 32.0 ms | 38.8 ms |
| 195 high-precision results | 57.0 ms | 84.9 ms (peak memory 4.0 → 69.2 MiB) |

glibc gives a freed block back to the next request of its size, so rustcalc3 works in a few
kilobytes that stay in the cache. Memory that is never reused misses the cache and costs a
page fault per new page. A bump allocator that resets after each statement would bound the
memory, but variables, `ans` and functions outlive a statement, so it would be unsound.
