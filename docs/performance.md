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
