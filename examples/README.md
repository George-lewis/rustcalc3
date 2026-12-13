# Examples

Each file is a rustcalc3 script. Run one with `--echo` to see each statement next to its result:

```
rustcalc3 -f examples/exact.calc --echo
```

| File | Shows |
|---|---|
| [exact.calc](exact.calc) | exact fractions, roots and π; big integers; comparisons of irrational numbers |
| [physics.calc](physics.calc) | quantities with units, conversion with `to`, functions on quantities, temperatures, data sizes |
| [functions.calc](functions.calc) | user functions: recursion, conditionals, local bindings, settings |
| [bases.calc](bases.calc) | literals and output in other bases, bitwise functions |

Lines that start with `//` are comments. A statement that fails prints an error and the script
continues with the next one.
