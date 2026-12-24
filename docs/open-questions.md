# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)), Q17
([0003](decisions/0003-number-representation.md)), Q18 ([0004](decisions/0004-units.md)), Q19
([0005](decisions/0005-number-bases.md)), Q20 ([0006](decisions/0006-local-bindings.md)), Q21
([0007](decisions/0007-bitwise-functions.md)), Q22 ([0008](decisions/0008-work-limit.md)), Q23
([0009](decisions/0009-prompt-templates.md)) and Q29
([0010](decisions/0010-complex-numbers.md)).

Open: Q24 (lists), Q25 (solving equations), Q26 (functions as values), Q27 (vectors and
matrices), Q28 (a NumPy-style API), Q30 (money and currencies), Q31 (plotting) and Q32
(expressions as setting values) and Q33 (`:config`, namespaced settings and user limits). Q25 and Q27
build on Q24, and Q28 on Q27; Q26 is optional for all of them. Q31 shares its syntax and much of
its core work with Q25. Q30 stands alone. Complex numbers (§3.10)
exist; complex roots of polynomials and complex eigenvalues (Q27.9) still need a root finder for
polynomials.

## Q24. Lists

### 24.1 The question

Every value is one quantity: a number, exact or computed, with units. Should a value also be able
to be a **list** of quantities?

### 24.2 Why it comes up

- **Several answers.** Solving an equation (Q25) can give several roots. Without lists, only one
  of them can be a result, `$ans`, `_N` or `@N`.
- **Everyday data.** Sums, means and the largest of a set of measurements need a list today: write
  out `max(a, b, c, …)` or chain `+`.
- **Small step toward matrices.** Lists test the syntax, display and prompt questions that
  matrices would raise, at a smaller size.

### 24.3 Recommended design

**Syntax.** `[` and `]` are not used yet, so a list is `[a, b, c]`. The empty list is `[]`. Items
are expressions. Lists do not nest in the first version: an item that is a list is an *invalid
argument* error. Nesting can come later without breaking anything.

```
> [1, 2, 3] * 2
[ [1, 2, 3] × 2 ] => [2, 4, 6]
> $d = [1.2 m, 80 cm, 2 m]
[ $d = [1.2 m, 80 cm, 2 m] ] => [1.2 m, 80 cm, 2 m]
> sum $d
[ sum($d) ] => 4 m
> $d to cm
[ $d to cm ] => [120 cm, 80 cm, 200 cm]
```

**Meaning: operations work item by item ("broadcasting").**

| Form | Result |
|---|---|
| list `op` number, number `op` list | `op` on each item |
| list `op` list | `op` on items in the same position. Lengths must match, otherwise an *invalid argument* error that gives both lengths |
| `f(list)` for a builtin of one argument (`sqrt`, `sin`, `abs`, …) | `f` on each item |
| `#f(list)` for a user function | `#f` on each item. So `#f(_)` gives the values of `#f` at earlier roots |
| `list to unit` | conversion of each item |
| comparisons, `if`, `and`, `or`, `not` | an *invalid argument* error: "compare the items one at a time". A list of truth values is easy to misread |

Items keep their own units: `[1 m, 2 s]` is allowed. Broadcasting checks units for each item, so
`[1 m, 2 s] + 1 m` fails at the second item, with that item marked.

**New builtins:** `len`, `sum`, `mean`, `item(list, n)` (counted from 1), `sort`, `first` and
`last`. The existing `min` and `max` also accept one list: `max $d` is `max(1.2 m, 80 cm, 2 m)`.
Indexing syntax such as `$d[2]` is left for later: `item` covers it, and `[` after an operand
would make the echo harder to read.

**Limits.** At most 10,000 items, an *invalid argument* error. Each item still has the work limit
of 0008.

**Display.**

- The result format shows the exact list, then the approximate one if any item is approximate:
  `[1, √2] ≈ [1, 1.414213562]`, by the same rule as `2√2 ≈ 2.828427125` (§3.2.1).
- The plain value (§5.6) is the approximate list: `[1, 1.414213562]`.
- The echo is `[ [1, √(2)] ]`. The outer brackets are punctuation and the inner ones belong to the
  list. They are coloured differently, and the spaces inside the outer brackets keep them apart.
- `{ans}` (§5.10.1): items are rounded by the same rule as a single value, and items that do not
  fit become `…` with a count: `[1, 1.41, …+3]`. This is a new notation, but only in the prompt.
  See 24.4.

**Results and sessions.** A list can be stored in a variable, is `$ans`, and is kept in the earlier
results for `_N` and `@N`. The `inputs:` line shows a list in brief: `$d = [1.2 m, 80 cm, 2 m]`, or
`$d = [3 items]` when it is too long.

### 24.4 Open sub-questions

1. **`{ans}` for a long list.** Options: `[1, 1.41, …+3]` (recommended), `[5 items]`, or the
   first item only.
2. **Mixed units in a list.** Allowed (recommended, since a list is a container and not a
   vector), or one unit for the whole list, which matrices would need later.
3. **`sum []`, `mean []`.** 0 for `sum` and an error for `mean` (recommended), or errors for both.
   `sum []` has no unit, so `sum [] + 1 m` would fail; an error for both is stricter.
4. **`display fraction`, `base hex` and `exponent power`** apply to each item. Nothing to decide,
   but the spec has to say so.

## Q25. Solving equations

### 25.1 The question

Should rustcalc3 find where two expressions are equal, such as the points where two functions
intersect?

### 25.2 Recommended design

**Syntax options.** The examples use `#f $x = $x^2` and `#g $x = $x + 2`.

| | Form | Needs |
|---|---|---|
| A | `solve #f($x) == #g($x) for -10 ≤ $x ≤ 10` | keywords `solve`, `for`; a chained comparison, allowed only here |
| B | `solve #f($x) == #g($x) for $x in -10..10` | keywords `solve`, `for`; `in` as a keyword only directly after `for $x`; a range token `..` |
| C | `intersect(#f, #g, -10..10)`, `roots(#h, -10..10)` | functions as values (Q26); `..` |

- **A** reads like mathematics and needs no new tokens. But a chained comparison that is valid
  in one place and an error everywhere else (§2.3.1) is a trap, and open ends (`<`) are a fine
  point that few people need.
- **B** *(recommended)* reads like a sentence, and the parts are useful on their own:
  - **`in` stays the inch.** It is a keyword only in the position `for <variable> in`, the same way
    `hex` and `best` are target words only directly after `to` (§2.2.4). `5 in to cm` is
    unchanged.
  - **`..` becomes a range token.** `A..B` includes both ends. Today `1..2` is a *malformed
    number*, so no valid input changes meaning; the number lexer stops before `..`. With units,
    both ends need them: `0 s..10 s`. `0..10 s` is a *unit mismatch*, as `0 + 10 s` is, with a
    hint to write the unit on both ends.
  - Ranges can later make lists: `[1..5]` is `[1, 2, 3, 4, 5]`, and `sum [1..100]` works.
- **C** is the most general, and leads to `map` and other functions that take functions. It
  needs Q26, a much bigger change. B does not block it: if Q26 is accepted later,
  `roots(#h, A..B)` can be added next to `solve`, with the same search behind both. Plotting
  does not need C: B's `for $x in A..B` serves it as well (Q31).

```
> #f $x = $x^2
> #g $x = $x + 2
> solve #f($x) == #g($x) for $x in -10..10
[ solve #f($x) == #g($x) for $x in -10..10 ] => [-1, 2]
> #f(_)
[ #f(_) ] => [1, 4]
> solve $x^2 == 2 for $x in 0..5
[ solve $x² == 2 for $x in 0..5 ] => [√2] ≈ [1.414213562]
> solve sin($t / 1 s) == 0.5 for $t in 0 s..10 s
```

- **The equation** is one comparison with `==`. Other comparison operators are an *invalid
  argument* error, with a hint for `==`.
- **The range** is required. Without it, "all the roots" is not defined.
- **The variable** is local, like a `where` binding (§2.5.2). It hides a session variable with
  the same name while the equation runs, and is gone afterwards.
- **Where it can be used:** anywhere an expression can, including function bodies:
  `#cross($a) = solve …`. It cannot be nested inside another `solve` in the first version.
- **Echo:** `solve`, `for` and `in` (in that position) are keywords, coloured as such. `..` is
  shown with no spaces around it.

**Result.** A list (Q24) of the roots in increasing order, with no duplicates. An empty list `[]`
and a note, "no solutions between -10 and 10", when there are none: this is a valid answer, not
an error. With exactly one root, the result is still a list of one item, so `len` and `item`
always work. Open: 25.4.1.

**Units.** The range sets the unit of `$x`: both ends must have the same dimension, and the roots
are shown in the unit of the lower end. The two sides of `==` must have the same dimension, the
same error as for `+`.

### 25.3 Algorithm

Let *h*(*x*) = left side − right side.

1. **Sample.** Evaluate *h* at 256 evenly spaced points across the range, both ends included.
2. **Sign changes.** For each pair of neighbouring samples with opposite signs, or a sample that
   is exactly 0, refine the root by bisection with the existing comparisons. Stop when the root is
   known to P + 3 digits. `compare_digits` and `compare strict` (§3.1.3) apply as they do now: a
   sign that cannot be decided is treated like any undecidable comparison.
3. **Jumps are not roots.** `1/$x == 0` changes sign at 0 without a root. After refining, check
   that |*h*| really goes to 0 (it must be below 10^−P of the larger of the two sides). If not,
   skip it and add a note: "skipped a jump at $x ≈ 0".
4. **Touching roots.** `$x^2 == 0` touches 0 without a sign change. Where |*h*| has a local
   minimum between samples, look for a minimum below 10^−P. If there is one, it is a root,
   marked as approximate (§3.1.3). This can miss roots that are very close together; the note
   says so.
5. **Exact roots.** For each root, try the simple exact values near it: rationals with small
   denominators (from continued fractions), *a* + *b*√*c*, and rational multiples of π. If *h* is
   exactly 0 there, decided without the tolerance, the root is shown exactly: `√2`, not
   `≈ 1.414213562`.
6. **Limits.** At most 1,000 roots (`sin $x == 0` over a large range): stop with a note, "found
   1000 roots; narrow the range". The work limit (0008) applies to each evaluation, and Ctrl-C
   stops the search (§5.3).

### 25.4 Open sub-questions

1. **One root: a list or a number?** A list always (recommended), so results always have the
   same shape. Or a plain number when there is exactly one root, which reads better but forces
   every user of the result to handle both.
2. **Number of samples.** Fixed at 256 (recommended, deterministic, G7), or a setting.
3. **A version without lists.** If Q24 is postponed, `solve … for $x in A..B` could return only
   the first root, as a number. Later, `solve` without `first` would return all of them. This
   needs a way to ask for the first root that still works after lists exist, such as a
   `first(solve …)` call.
4. **Intersection points as pairs.** `solve` gives the *x* values, and `#f(_)` gives the *y*
   values. Points as pairs, `[[-1, 1], [2, 4]]`, need nested lists. Recommended: wait.
5. **More than one variable** (systems of equations). Out of scope: it needs matrices or nested
   lists, and different algorithms.

### 25.5 Recommendation

Do Q24 first, then Q25 on top of it. Lists are useful without `solve`, and `solve` needs them to
answer "all the intersections". If a quick result matters more, 25.4.3 gives a first version
without lists that does not get in the way of the full design.

## Q26. Functions as values

### 26.1 The question

Today a user function can only be called. A bare `#f` is a call with no arguments (§2.4.3).
Should a function also be a value that can be passed to builtins, stored in variables and listed?

### 26.2 What it would give

- `roots(#h, 0..10)` and `intersect(#f, #g, 0..10)` (Q25, option C).
- `map(#f, $list)`, `filter`, `integrate(#f, 0..1)`, `derivative(#f, 2)`, and plotting if the CLI
  ever draws graphs.
- Builtins as values too: `roots(sin, 0..10)`.

### 26.3 What it costs

- **The bare-call rule.** `#two + 1` calls `#two` today. Options:
  - **(a)** a bare `#f` is a value where a builtin expects a function, and a call everywhere else.
    No change for existing input, but the meaning depends on the position, which the echo must
    show;
  - **(b)** a new token for "the function itself", such as `&#f` or `@#f`. Clear, but more syntax.
    (`@` is already statement results, so `@#f` would be confusing.)
- **Anonymous functions.** Without them, every equation needs a named function first. A form like
  `$x => $x^2 - 2` clashes with the `=>` of the output. `->` is the conversion arrow. A keyword
  form, `fn $x: $x^2 - 2`, would need `:`, which is only a command marker now (§2.5.1).
- **Display and results.** A function value needs a result format (`#f`, or its source), rules
  for `$ans`, `_N`, `{ans}`, `inputs:`, comparisons (`#f == #g`?), units, and `:vars`.
- **Purity and recursion.** A function that takes a function can recurse in new ways. `max_depth`
  covers this, but the spec must say how.

### 26.4 Recommendation

Not now. B in Q25 covers solving without it. Revisit when there is a second need, such as `map`,
`integrate` or plotting. At that point (a) is the smallest change, together with a keyword form for
anonymous functions.

## Q27. Vectors and matrices

### 27.1 The question

Q24 adds lists: ordered values, operated on item by item. Should rustcalc3 also do geometry on
vectors and linear algebra on matrices, and if so, are they separate kinds of value or the same
one?

### 27.2 Three ideas, often mixed up

| | What it is | Typical operations | Units |
|---|---|---|---|
| **List** | any number of values, in order | `sum`, `mean`, `sort`, item by item | each item its own |
| **Vector** | 2–4 components of one quantity in space | `dot`, `cross`, `norm`, angle between | usually one unit for all |
| **Matrix** | rows × columns of numbers | product, `det`, inverse, transpose, solving `A x = b` | usually none; per row and column in physics |

In code, all three are arrays. The difference is which operations make sense and what `×`
means.

### 27.3 Use cases

| Use case | Example | Needs |
|---|---|---|
| Measurements | the mean and spread of 8 readings | lists, `mean`, `stdev` |
| Several answers | the roots from `solve` (Q25) | lists |
| Series and tables | `sum [1..100]`, a value at several inputs: `#f([0, 0.5, 1])` | lists, ranges |
| Unit tables | `[1, 2, 5] m to ft` | lists, item by item `to` |
| Forces and velocities | the sum of three forces, its size and direction | vectors with units, `norm`, angles |
| Geometry | the angle between two edges, the area of a triangle from its corners | `dot`, `cross`, `norm` |
| Small linear systems | 3 equations in 3 unknowns, with exact fractions as the answer | matrices, solve `A x = b` |
| Circuits | node voltages from conductances | matrices with units per row and column |
| Transformations | rotate a point by 30° | matrix × vector |
| Markov chains, graphs | the state after 10 steps: `P^10 × s` | matrix powers |
| Least squares | the best-fit line through points | matrices, transpose, inverse |
| Modular arithmetic | Hill cipher, matrix inverse mod 26 | integer matrices, `mod` |
| Eigenvalues | vibration modes, PageRank | `eig`; numeric, from Q25's root finding |

The first four need lists only. The next two need a few vector functions. Only the rest need
matrices.

### 27.4 Options for the model

**A. Lists only, with vector and matrix functions.** A vector is a list, and a matrix is a list of
lists. Geometry and linear algebra are builtins: `dot(u, v)`, `cross(u, v)`, `norm v`,
`matmul(A, B)`, `det A`, `inv A`, `transpose A`. `×` always works item by item, as in Q24. Simple
and consistent, but `matmul(matmul(A, B), v)` is hard to read.

**B. One array kind, with ranks 1 and 2** *(recommended)*. As A, but the array knows its shape: a
list is rank 1, a matrix is rank 2, and every row must have the same length. Rules such as
"`det` needs a square matrix" are checked once, and the display can show a grid. A vector is a
list of 2 or 3 items; it is not a separate kind.

**C. Separate list, vector and matrix kinds.** Each kind has its own rules: `×` of two vectors is
an error, `×` of two matrices is the matrix product. Precise, but there are three sets of rules to
learn, and conversions between the kinds.

### 27.5 What `×` means between two arrays

This is the most important choice. Q24 already says `[1, 2] × [3, 4]` is `[3, 8]`.

| | Rule | Matrix product | Notes |
|---|---|---|---|
| i | `×` is always item by item; products are functions: `dot`, `matmul` *(recommended for now)* | `matmul(A, B)` | consistent with Q24; NumPy works this way |
| ii | `×` is the matrix product for rank 2, item by item for rank 1 | `A × B` | natural for matrices, but the rule depends on the shape, and a list of lists behaves differently from a list |
| iii | `×` is always the linear-algebra product; item by item has its own operator | `A × B` | the MATLAB way; breaks Q24's `[1, 2] × 2`-style rules for two lists, and needs a new operator |

A new operator for the matrix product is hard: `·` already joins units (`kg·m`), `⋅` and `*`
are aliases of `×`, and `@` is statement results. Choosing (i) now keeps that question open: a
product operator can be added later without changing the meaning of anything.

### 27.6 Syntax

- **Rows:** `[1, 2; 3, 4]`, with `;` between rows, is the same as `[[1, 2], [3, 4]]`. `;` is only
  used in blocks today (§2.5.2), so it is free inside `[ ]`. Rows of different lengths are an
  *invalid argument* error that marks the first wrong row.
- **Column vectors:** `[1; 2; 3]` is a 3 × 1 matrix. `[1, 2, 3]` is a list (rank 1), and `matmul`
  treats it as a column.
- **Transpose:** a function, `transpose A`. A postfix `ᵀ` or `'` would need new tokens, and `'` is
  already the base separator (`16'7f`).
- **Name clash:** Q25's keyword `solve` and solving `A x = b` must not share a name. Options:
  `linsolve(A, b)`, or `inv(A) × b` only. Recommended: `linsolve`.

### 27.7 Units

**Each item keeps its own unit** *(recommended)*. Matrix operations are built from `+` and `×` on
items, so the unit checks come for free: `det` of a matrix with mixed units works if its terms
have one dimension, and fails with the usual *unit mismatch* otherwise. The circuit and physics
cases need exactly this. The alternative, one unit per array, is simpler to show, but cannot do
those cases.

Displaying mixed units in a grid is wide. The display can move a shared unit out of the array:
`[1, 2; 3, 4] m`.

### 27.8 Exactness

- **Rationals stay exact.** Determinants, inverses and `linsolve` of rational matrices are exact
  with fraction-free elimination (Bareiss): `inv [2, 1; 1, 1]` is `[1, -1; -1, 2]`, and
  `linsolve` returns fractions, not `0.333333`.
- **Radicals and `π` usually do not.** The number model keeps a single form exact (`√6`), but
  `√2 + 1` is already a computed real (§3.1.2). A rotation matrix by 45° has exact entries, but
  most products of it are approximate. This is correct, but users may expect more.
- **Decisions.** Elimination chooses pivots by comparing with 0. For computed reals, that is a
  decision that may not be decidable (§3.1.3), and `compare strict` can make `inv` fail. The error
  must say which pivot.
- **Eigenvalues** are roots of a polynomial, so they depend on Q25's root search. See 27.9.

### 27.9 Eigenvalues: what the language can do

Could eigenvalues be computed in rustcalc3 itself, once matrices are values, or do they need a
builtin? The routes, from the simplest:

**1. Closed formulas: works with today's language.** A 2 × 2 matrix only needs the quadratic
formula, written with `where`:

```
#eig2($A) = [($t + $r) / 2, ($t - $r) / 2]
    where $t = trace $A, $d = det $A, $r = sqrt($t^2 - 4 $d)
```

A 3 × 3 matrix can use the trigonometric form of the cubic formula: `acos`, `cos` and `cbrt`
exist. The only new pieces are matrix values, lists, `trace` and `det`. Results are exact where
the formula allows: `#eig2([2, 1; 1, 2])` is `[3, 1]`. Complex eigenvalues, as for a rotation,
give the usual error for the square root of a negative number. Formulas stop at 4 × 4, and in
practice at 3 × 3.

**2. Roots of the characteristic polynomial: needs `solve` (Q25).** The eigenvalues are the roots
of det(*A* − λ*I*) = 0:

```
solve det($A - $l * eye 3) == 0 for $l in -10..10
```

- `det` of a rational matrix is exact, so the function that is searched has no rounding error.
- The exact candidates of Q25 step 5 give exact eigenvalues: `[1, 1; 1, 0]` gives `(1 + √5)/2`
  and `(1 − √5)/2`.
- The range can be computed from the matrix: every eigenvalue lies in a Gershgorin disc.
- **Repeated eigenvalues** touch 0 without a sign change: the identity has λ = 1 twice. They
  depend on Q25 step 4, which is approximate and can miss close pairs.
- **Only real eigenvalues** are found.
- **Cost:** each sample and each bisection step computes a determinant. Fine up to about 10 × 10.

So `solve` is what makes eigenvalues of any size possible in the language itself.

**3. The exact characteristic polynomial: a builtin, then polynomial roots.** A builtin can
compute the coefficients of det(*A* − λ*I*) exactly (Faddeev–LeVerrier, or Bareiss on a matrix of
polynomials). Then:

- **multiplicities are known exactly,** from the polynomial and its derivative, so repeated
  eigenvalues are never missed;
- the roots can be bounded and separated exactly before searching, so no sampling is needed;
- the exact check of Q25 step 5 still applies.

**4. Iterative methods (power iteration, the QR algorithm): what floating-point libraries use,
and a poor fit here.**

- **No loops.** Iteration becomes recursion, limited by `max_depth` (256 by default, at most
  10,000). Power iteration, for the largest eigenvalue, is short:

  ```
  #power($A, $v, $k) = if($k == 0, $v, #power($A, #unit($A × $v), $k - 1))
  ```

  The QR algorithm also needs column access and matrices built column by column: recursion over
  indices and `append`-style builtins. Possible, but slow and hard to read.
- **Exactness makes iteration grow.** Rationals get larger at every step: 50 steps of power
  iteration pass `exact_bits`. Computed reals build a deeper expression at every step and reach
  the work limit (0008). Iterative numerics need a way to round to P digits and continue, such
  as `approx(x, digits)`. That function does not exist, and it would be a deliberate break from
  exactness.
- **Stopping** compares computed reals near the limit, which can be undecidable. `compare
  tolerant` handles it, at a cost per step.

**5. Complex eigenvalues** use the complex numbers of §3.10, and need a root finder for
polynomials (Durand–Kerner or Aberth), whatever the route.

| Route | Needs besides matrix values | Gives |
|---|---|---|
| 1. Closed formulas | `trace`, `det`, lists | 2 × 2 and 3 × 3, often exact |
| 2. `solve` on det(*A* − λ*I*) | Q25, `det`, `eye` | any small size; real eigenvalues; exact when simple |
| 3. Exact polynomial and its roots | a builtin for the coefficients; roots of a polynomial | the same, with repeated eigenvalues found exactly |
| 4. Iterative | recursion or loops; indexing and building; `approx` | the largest eigenvalue easily; the full QR algorithm with difficulty |
| 5. Complex | complex numbers (§3.10) and a root finder for polynomials | rotations, oscillations |

**Recommendation.** Do not make the language more powerful just for eigenvalues. Once Q25
exists, route 2 lets users compute them for small matrices. If `eig` becomes a builtin, build it
on route 3: the exact characteristic polynomial and Q25's root search with exact candidates. That
gives exact answers such as `√2` and `φ`, which floating-point libraries cannot, and finds
repeated eigenvalues correctly. It stays real-only until there is a root finder for polynomials, which also finds the complex
eigenvalues. Eigenvectors then
come from the null space of *A* − λ*I*, exact for rational λ.

### 27.10 Display

- **One line** everywhere it has to fit: plain value, `inputs:`, `{ans}`, `:copy`, scripts:
  `[1, 2; 3, 4]`.
- **A grid in the REPL** for rank 2, when stdout is a terminal:

  ```
  > inv [2, 1; 1, 1]
  [ inv([2, 1; 1, 1]) ] =>
    ⎡ 1  -1⎤
    ⎣-1   2⎦
  ```

  Columns are aligned on the decimal point. Approximate items have the grid's `≈` before it. A
  matrix too wide for the terminal falls back to one line.
- **Limits:** at most 10,000 items in all, as for lists, and a size check before multiplying, so
  `matmul` of two 100 × 100 matrices is fine and 10,000 × 10,000 is refused before it starts.

### 27.11 Recommended stages

1. **Lists (Q24).** This covers the first four use cases.
2. **Vector functions on lists:** `dot`, `cross` (3 items), `norm`, `angle(u, v)`. Small, and it
   covers geometry and forces.
3. **Matrices (option B, rule i):** `;` rows, `matmul`, `det`, `inv`, `transpose`, `linsolve`,
   integer `matpow`, exact with rationals. The grid display comes with this stage.
4. **Later, if wanted:** a matrix product operator, eigenvalues, decompositions (LU, QR), `mod`
   arithmetic for matrices.

Each stage is useful on its own, and none of them changes what an earlier stage means.

### 27.12 Open sub-questions

1. **The product of two arrays:** rule (i), (ii) or (iii) in 27.5.
2. **`[1, 2, 3]` as a column or a row** when `matmul` needs one.
3. **Grid display:** in the REPL only (recommended), or also in scripts when stdout is a terminal.
4. **Statistics functions** with lists: `stdev`, `median`, `var`. Which ones, and are they
   sample or population statistics?

## Q28. A NumPy-style API

### 28.1 The question

If matrices come (Q27), should rustcalc3 follow NumPy's API, the de facto standard for arrays,
so that people who know it can use it at once? And should that API be **builtins** in the core, or
a **library** written in rustcalc3 and loaded with `:load`?

### 28.2 What "NumPy's API" covers

NumPy has several hundred functions. The parts a calculator could use:

| Area | Examples | Fits rustcalc3? |
|---|---|---|
| Creation | `array`, `zeros`, `ones`, `eye`, `full`, `diag`, `arange`, `linspace` | yes |
| Shape | `shape`, `reshape`, `transpose`, `flatten`, `concatenate`, `stack`, `hstack`, `vstack` | yes |
| Item-by-item maths ("ufuncs") | `sqrt`, `sin`, `exp`, `abs`, … on arrays, with broadcasting | yes, this is Q24's rule |
| Reductions | `sum`, `prod`, `mean`, `std`, `var`, `min`, `max`, `argmax`, `cumsum`, each with `axis` | yes, `axis` needs thought (28.4) |
| Sorting and sets | `sort`, `argsort`, `unique` | yes |
| Selection | `where`, `any`, `all`, masks, slices `a[1:3, ::2]` | partly: needs new syntax |
| Linear algebra | `dot`, `matmul`, `outer`, `cross`, `linalg.norm`, `det`, `inv`, `solve`, `matrix_power`, `matrix_rank`, `lstsq`, `pinv` | yes, exact for rationals (Q27.8) |
| Decompositions | `eig`, `svd`, `qr`, `cholesky` | numeric only; `eig` needs complex numbers |
| Random, FFT, polynomials, I/O, dtypes | `random`, `fft`, `polyfit`, `loadtxt`, `float32` | mostly no |

### 28.3 Where rustcalc3 cannot match NumPy

Matching names is easy. Matching behaviour is not, because rustcalc3 has different goals.

| NumPy | rustcalc3 | Consequence |
|---|---|---|
| floating point: `0.1 + 0.2` is `0.30000000000000004` | exact: `0.3` | Results differ, usually for the better, but "same as NumPy" is not true |
| `log` is the natural log | `log` is base 10, `ln` is natural | Same name, different function. One of them has to give way |
| `round(2.5)` is `2.0` (half to even) | `round 2.5` is `3` | Same |
| `where(cond, a, b)` | `where` is a keyword (§2.5.2) | Needs another name: `select` |
| `a.T`, `a.reshape(2, 3)`: methods and attributes | no methods; `T` is the tesla | Function forms only: `transpose a`, `reshape(a, [2, 3])` |
| `np.linalg.inv`: modules and dotted names | one flat namespace; `.` is part of numbers | `inv`, or prefixed names such as `linalg_inv` |
| keyword arguments: `sum(a, axis=0)` | positional arguments only | `sum(a, 0)`, or a new keyword-argument syntax |
| arrays of any rank, with dtypes | ranks 1 and 2 (Q27, option B); numbers have no dtype | 3-D arrays and dtypes are out |
| indexes from 0, negative indexes from the end | Q24 proposed `item(list, n)` from 1 | A choice to make: following NumPy means 0 |
| mutation and views: `a[0] = 5` changes `a` | values never change; variables are reassigned | No in-place updates; `put`, `fill` and views are out |
| `nan`, `inf`, warnings | errors (§6.1) | `1/0` stops the statement and does not return `inf` |
| complex results: `eig` of a rotation is complex | complex numbers (§3.10), but only with `complex on` for real input | `#np.sqrt(-1)` can give `i` whatever the setting; `eig` needs a root finder for polynomials |
| units: none | units on every value (§7) | An addition: `mean([1 m, 50 cm])` is `75 cm` |

Namespaces (28.5) remove the name clashes in this table: `#np.log`, `#np.round` and `#np.where`
can follow NumPy while the builtins keep their meaning. The other rows remain.

So the realistic goal is **NumPy-flavoured**: the same names, argument order and broadcasting
rules where they make sense, and documented differences where rustcalc3's exactness, units and
immutability win.

### 28.4 Options for how it is delivered

**A. Builtins in the core.** The functions are written in Rust, next to the
existing builtins (§4), and listed in the spec.

- Fast: one call per operation, not one per item.
- Exactness, units and work limits (0008) come from the existing number and unit types.
- Errors point at the right argument, as for every builtin.
- Cost: every function is spec text, code and tests, and the builtin list grows from about 40
  functions to over 100.

**B. A library written in rustcalc3**, loaded with `:load numpy.calc` or from the RC file.

The language cannot do this today, and the features it would need are large:

- **Loops or recursion over arrays.** There are no loops. Recursion is limited to `max_depth`
  (256), so a function cannot walk a list of 1,000 items.
- **Building arrays.** A library cannot make an array of a computed size without primitives such
  as `range`, `append` or `map`, which would be builtins anyway.
- **Functions as values** (Q26) for `apply_along_axis` and similar.
- **Namespaces**, so that a library's names do not clash with the user's: `np.zeros` or
  `#np_zeros`.
- **Speed.** Every item would pass through the evaluator, with exact arithmetic, for each
  operation. A 100 × 100 matrix product is 1,000,000 multiplications in Rust. As interpreted
  calls, it would be much slower.

Even with all of that, `det`, `inv` and `eig` need careful algorithms with pivoting and decisions
(Q27.8), which are much easier to get right in Rust.

**C. Core primitives with a library on top** *(recommended, with namespaces: 28.5)*. The core
supplies arrays, shapes, broadcasting, reductions and linear algebra. A small library file,
shipped with rustcalc3, adds NumPy's names as thin wrappers: `#linspace($a, $b, $n) = …`. The library is easy to change and read, and it
needs no loops, since they are inside the builtins. It does need namespaces and optional
arguments, both described in 28.5.

**D. Embedding real NumPy (Python) or a Rust array crate.** Embedding Python is out: it gives up
exactness, units, a single static binary and determinism (G7). Rust crates (`ndarray`,
`nalgebra`) are a possible implementation detail of option A, not a different option. They are
built for floating point, so their linear algebra needs work before it can run on exact values
with units. Where an exact algorithm is needed anyway (Bareiss elimination), writing it
directly is simpler.

### 28.5 Namespaces

A namespace puts a library's names under a prefix: `#np.dot`, `#np.linalg.inv`, `$np.e`. It
helps every option above, and it changes the balance between them.

**Syntax.** A user name may have parts separated by dots:

```
function = "#" ident { "." ident } ;
variable = "$" ident { "." ident } ;
```

Today `#np.dot` is a *malformed number* error at the `.`, so no valid input changes meaning. The
dot must come directly between two identifiers: `#np. dot` and `#np.` are errors. The echo shows
the name as written, coloured as one function name.

**Where the prefix comes from.**

- **`:load FILE as NAME`** puts everything the file defines under `NAME`: its `#dot` becomes
  `#np.dot`, and its `$e` becomes `$np.e`. The user chooses the prefix, so two libraries never
  clash. `:load FILE` without `as` works as today.
- **Libraries shipped with rustcalc3** are rustcalc3 files built into the binary: `:import numpy
  as np`. A separate command keeps file paths and built-in names apart. It can go in the RC
  file.
- **Writing a dotted name directly** also works: `#np.dot($a, $b) = …` at the prompt defines it.
  A namespace is only a prefix, so this adds a function to it.

**Resolving names inside a library.** In a function body defined under `np`, a call to `#dot`
means `#np.dot` if that exists, otherwise the global `#dot`. The function remembers its
namespace, so this works however it is called. Variables work the same way. Outside the library,
the full name is always needed.

**Listing and removing.** `:funcs` groups names by namespace. `:funcs np` lists one namespace.
`:unset #np.dot` removes one function, and `:unload np` removes a whole namespace.

**What this does for NumPy.**

- **The clashes in 28.3 go away.** `#np.log` can be the natural log and `#np.round` can round half
  to even, while `log` and `round` keep their meaning. `#np.where` is one function name, so it
  does not clash with the keyword `where`. `#np.linalg.inv` gives NumPy's dotted names.
- **The sigil marks what is NumPy.** `#np.` names are library functions with NumPy's behaviour.
  Plain names are rustcalc3's builtins with rustcalc3's behaviour. Users can see which rules
  apply.
- **It makes option C practical.** The core supplies fast, exact array primitives as ordinary
  builtins (`matmul`, `det`, `reshape`, `sum`). The `numpy` library maps NumPy's names, argument
  order and conventions onto them, written in rustcalc3. The library needs no loops: the
  loops are inside the builtins.

**What a library still needs** that the language does not have:

- **Optional arguments.** `np.sum(a)` and `np.sum(a, axis)` are one function in NumPy. The
  smallest way to support this is to allow several definitions with different numbers of
  parameters: `#sum($a) = …` and `#sum($a, $axis) = …`. Today a second definition replaces the
  first. The alternative, default values (`$axis = 0`), needs a value meaning "none".
- **Shapes as lists.** NumPy takes shapes as tuples: `np.zeros((2, 3))`. Lists stand in for them:
  `#np.zeros([2, 3])`. Nothing new is needed.
- **Keyword arguments** (`axis=0`) stay out. Positional arguments are enough when the library
  defines them in NumPy's order.

### 28.6 Difficulty

Rough sizes, compared with work already done: **S** is like adding `:copy`, **M** is like the
`with` clause, **L** is like the prompt templates, and **XL** is like the units system.

| Part | Size | Notes |
|---|---|---|
| Lists (Q24) | L | display, results, prompt, broadcasting |
| Ranks 1–2 and shapes (Q27, option B) | M | |
| Creation and shape functions | M | mostly simple; `reshape` and `concatenate` need clear errors |
| Reductions with `axis` | M | the `axis` argument in every reduction |
| Exact `det`, `inv`, `solve`, `matrix_power`, `matrix_rank` | M | Bareiss elimination; pivot decisions |
| `lstsq`, `pinv`, `norm` | M | `norm` of a computed real is a square root: usually approximate |
| Slicing syntax `a[1:3, ::2]` | M | new syntax in the parser and echo; `:` must become legal inside `[ ]` |
| Keyword arguments `axis=0` | M | new call syntax, for builtins only |
| Namespaces (28.5): dotted names, `:load … as`, `:import`, name resolution, `:unload` | M | the lexer change is small; resolution inside libraries and the listing commands are most of it |
| Several definitions by number of parameters | M | needed for optional arguments in a library |
| The `numpy` library itself (option C) | M | many short functions, each a thin wrapper; its tests are the bulk |
| `eig` (real only), by Q27.9 route 3 | M | exact characteristic polynomial and Q25's root search; needs Q25 |
| `svd`, `qr` (real only) | L | iterative algorithms on computed reals: need rounding to P digits to stay within the work limit (Q27.9, route 4) |
| Complex numbers | XL | a new number kind through the whole core; needed for full `eig`, `fft`, `roots` |
| A library mechanism (option B) | XL | loops or `map`/`fold`, Q26, namespaces, variable arguments |

### 28.7 Recommendation

- **Option C with namespaces.** The core gets array primitives as builtins with rustcalc3's
  rules: creation, shape, reductions, sorting and exact linear algebra (Q27, stage 3). A
  `numpy` library, shipped in the binary and loaded with `:import numpy as np`, gives NumPy's names
  and conventions as `#np.…`.
- **Namespaces first** (28.5), as their own feature. They are useful without NumPy, for example
  `:load physics.calc as phys`, and every later library depends on them.
- **Keep the builtins' meanings:** `log` stays base 10 and `round` rounds half away from zero.
  NumPy's differing behaviour lives in `#np.log` and `#np.round`.
- **Write the remaining differences down** in the library's documentation: exactness, units,
  no mutation, ranks 1 and 2 only.
- **Leave out for now:** `eig` and `svd`, slicing syntax and keyword arguments.

### 28.8 Open sub-questions

1. **Indexing from 0 or 1.** With namespaces, both can exist: builtins count from 1, as Q24's
   `item` does, and `#np.` functions count from 0. Or one rule everywhere.
2. **`:import` or `:load` for shipped libraries.** A separate command (recommended), or a
   reserved path such as `:load std:numpy as np`.
3. **Nested namespaces.** `#np.linalg.inv` needs more than one dot. Allow any depth
   (recommended), or one level only.
4. **The global names of a library.** If `numpy` defines a helper `#_shape_ok`, the user sees it
   as `#np._shape_ok`. A rule could hide names that start with `_`.
5. **Libraries that load libraries.** A library that runs `:import` inside its file: the inner
   names become `#np.other.…`, or are shared. Recommended: not allowed in the first version.

## Q30. Money and currencies

### 30.1 The question

Should rustcalc3 understand amounts of money: `12.50 USD`, prices per unit such as `1.89 EUR/L`,
and conversion between currencies such as `100 USD to EUR`? The unit system (chapter 7) already
carries dimensions through arithmetic, so money fits it. But currencies differ from physical
units in two ways:

- **Exchange rates change.** Every factor in the unit table is exact and fixed by definition
  (§7.2.1). A rate is a measured value that is different tomorrow.
- **Money is shown in whole minor units.** `33.33 USD` and `33 JPY`, not `33.33333333 USD`.

### 30.2 Use cases

| Use case | Example input | Needs |
|---|---|---|
| Prices and totals | `3 * 4.99 USD + 2.50 USD` | a money dimension |
| Unit prices | `1.89 EUR/L * 45 L`, `0.31 USD/kWh * 450 kWh` | money in compound units |
| Rates of pay | `52000 USD/yr to USD/h` | compound units, `yr` |
| Splitting a bill | `184.70 USD / 3` | display in cents |
| Conversion | `100 USD to EUR`, `2500 JPY to GBP` | exchange rates |
| Mixed amounts | `120 USD + 80 EUR` | rates, used implicitly |
| Interest | `1000 USD * 1.05^10` | nothing new |
| Fuel cost | `350 km * 6.5 L/(100 km) * 1.89 EUR/L` | compound units |

### 30.3 What exists today

- **No conflicts with ISO 4217 codes.** All 30 common codes tested (`USD`, `EUR`, `GBP`, `JPY`,
  `CHF`, `CAD`, …) are unknown names today. Unit symbols match case exactly (§7.2.3), so `USD`
  cannot be confused with a prefixed unit. The build test that checks unit words against
  each other (§7.2.3) would check the codes too.
- **`pound` is already the unit `lb`.** Sterling cannot use that long name.
- **`$` is the variable sigil** (§2.2): `$5` is an error today. A dollar sign cannot be a
  currency without a lexer rule such as "`$` followed by a digit".
- **`€`, `£`, `¥` and `¢` are not valid characters** today, so they are free.
- **The core does no I/O and is deterministic** (G7). Rates must reach it as data.

### 30.4 Options for the model

**A. One `money` dimension, with a rate table** *(recommended)*. Money becomes a ninth base
dimension. Each currency is a unit of that dimension, and its factor comes from a **rate table
in the session** rather than from the fixed unit table. Then `+`, `to` and comparisons between
currencies convert at the table's rate, and `EUR/L` works as any compound unit does.

- For: everything in 30.2 works, with the rules of chapter 7 unchanged.
- Against: a conversion uses a rate that the user may not have meant. The remedy is
  transparency: a `rates:` line under the result, like `inputs:` (§5.6), whenever a statement
  converted between currencies:

  ```
  > 120 USD + 80 EUR
  [ 120 USD + 80 EUR ] => 206.65 USD
    rates: 1 EUR = 1.0831 USD (2026-12-14)
  ```

- A currency with no rate in the table works on its own (`5 CHF + 2 CHF`), but converting it is
  an error that names it: `no exchange rate for CHF`, with a hint for `:rate`.

**B. One dimension per currency.** `USD` and `EUR` are as different as metres and seconds:
`120 USD + 80 EUR` is a *dimension mismatch*, and a conversion needs an explicit rate value,
`100 USD * 0.92 EUR/USD`. Nothing is implicit, and no rate table is needed. But the number of
dimensions is no longer fixed, `to EUR` cannot work, and every conversion repeats the rate.

**C. User-defined units only.** No currency support in the core. Once `:unit` exists (§7.11),
users write `:unit USD = ...`. Least work, but each user rebuilds the same table, and minor-unit
display (30.6) is not possible.

### 30.5 Exchange rates

Where the rate table comes from, from most to least explicit:

1. **`:rate EUR = 1.0831 USD`** sets one rate in the session. `:rates` lists the table, with
   where and when each rate came from. Spec transcripts use this, so they stay deterministic.
2. **`:rates load FILE`** reads a file of rates, for example one saved by a script. `--rates FILE`
   does the same at start-up, for reproducible scripts.
3. **`:rates fetch`** (terminal program only) downloads current reference rates and saves them
   in the state folder (§5.3.1), and the REPL loads that file when it starts. Rates never change
   unless the user fetches them; there is no automatic network access.

A candidate source is the European Central Bank's daily reference rates: about 30 currencies,
updated on working days, free and without an API key, as a small XML file. They are reference
rates, not the rate a bank charges. The `rates:` line shows the date, so stale rates are
visible.

Rates are **exact decimals** as quoted (`1.0831`), so conversions are exact rationals (§3.1).
Converting through the table's base currency (EUR for the ECB) uses the two rates involved,
and the `rates:` line lists both.

### 30.6 Display

- **Minor units.** A value whose display unit is a single currency is shown with that currency's
  number of decimals (ISO 4217: 2 for USD, 0 for JPY, 3 for KWD), marked `≈` if rounded:
  `184.70 USD / 3` is `≈ 61.57 USD`. The value is kept exactly. Compound units (`USD/h`,
  `EUR/L`) use the normal result format: `0.0042 EUR/L` must not become `0.00 EUR/L`.
- **Codes after the number** by default: `12.50 USD`, as for every other unit. A later setting
  could show symbols (`$12.50`, `12,50 €`); locale rules for separators are out of scope.
- **No prefixes and no automatic changes.** Currencies are not prefixable (`kUSD` is not a unit),
  and `units best` never changes the currency (§7.5.2). `units base` and `to base` convert to a
  **home currency**, a new setting: `:set currency USD`.

### 30.7 Names

| Form | Recommendation |
|---|---|
| ISO codes `USD`, `EUR`, … | yes, case exactly as written, all ~150 active codes |
| Long names | only unambiguous ones: `euro`, `yen`, `sterling`. Not `dollar` (USD, CAD, AUD, …), `pound` (the unit `lb`), `franc`, `peso` or `krone` |
| `€`, `£` after the number | yes: `5 €`, `5 £`. They are unambiguous enough and are free characters |
| `€5`, `£5` before the number | possible, as a new quantity-literal form; a sub-question |
| `$` | no: it is the variable sigil, and also means CAD, AUD, MXN, … |
| `¥` | no: JPY or CNY |
| `¢`, `cent` | a sub-question: a cent of which currency? |

### 30.8 Difficulty

**L.** Less than complex numbers, since the unit system does most of the work.

| Part | Size |
|---|---|
| The `money` dimension, codes in the unit table, factors from the session's rate table | M |
| `:rate`, `:rates`, `:rates load`, `--rates`, the `rates:` line | M |
| Minor-unit display, and the `currency` setting for `base` | S |
| `:rates fetch`: an HTTP client and XML parsing in the terminal program, a cached file | M |
| Spec: a new section of chapter 7, and changes in §3.9, §5 and §6 | M |

`:rates fetch` adds the project's first network access and an HTTP and TLS dependency. It
stays out of the core library.

**Recommended stages:**

1. Model A with `:rate` and `:rates`: codes, compound units, conversion, the `rates:` line,
   minor-unit display.
2. `:rates load`, `--rates`, the `currency` setting.
3. `:rates fetch`.
4. Symbols in output, prefix symbols (`€5`), if wanted.

### 30.9 Related

- **Percentages.** Prices, taxes and tips want `15%` and `+ 8%`. `%` is the remainder operator
  today (§4.1), so this is a separate question.
- **Rounding to a step.** Rounding a result to cents, or to 0.05 CHF, needs a rounding function
  with a step (`round(x, 0.01 USD)`). Rounding functions take one argument today (§4.2.4).

### 30.10 Open sub-questions

1. **Model:** A (recommended), B or C in 30.4.
2. **Implicit conversion:** with model A, should `120 USD + 80 EUR` convert (recommended, with
   the `rates:` line), or be an error that asks for `to`?
3. **Rate source for `:rates fetch`:** the ECB (recommended: free, no key, documented), another
   free service, or none (only `:rate` and files).
4. **Minor-unit display:** always for single-currency values (recommended), only with a setting,
   or never (use `round`).
5. **Home currency:** a `currency` setting (recommended), or use the rate table's base currency.
6. **Symbols:** `€` and `£` after the number (recommended), also before the number, or ISO codes
   only.
7. **Cryptocurrencies** (`BTC`, 8 decimals) and historical rates (`100 USD on 2020-01-01`): out of
   scope for now (recommended).

## Q31. Plotting

### 31.1 The question

Should rustcalc3 draw graphs of functions of one variable: `plot $x^2 - 2 for $x in -3..3`? And
how should the work be split between the core and the programs that show the result?

The terminal program is the only front end today, but a TUI or a graphical front end may come
later (31.3). So the core's part is designed as an **API for any front end**: the terminal
program's text plot is its first user, not its shape.

### 31.2 Use cases

| Use case | Example input |
|---|---|
| See the shape of a function | `plot sin($x) / $x for $x in -20..20` |
| Find where two functions meet, before `solve` | `plot #f($x), #g($x) for $x in -10..10` |
| Check a formula with units | `plot #fall($t) for $t in 0 s..3 s` (a distance over time) |
| Spot poles and gaps | `plot tan($x) for $x in -3..3`, `plot sqrt($x) for $x in -1..4` |
| Explore: zoom into a feature, pan along the axis | a graphical front end, redrawing as the view changes |
| Data for another program | `rustcalc3 -f curve.calc > curve.csv`, then gnuplot or a spreadsheet |

### 31.3 Front ends and the non-goal

- **§1.3** lists "graphical or TUI interfaces beyond a line editor" as a non-goal. Reversing it
  is under consideration, so a TUI or a graphical front end may be built later. Plotting must not
  depend on the terminal: anything a text plot needs from the core, a graphical plot gets from the
  same API, and a graphical front end needs nothing from the terminal program.
- **G7** stays: the core does no I/O and draws nothing. It returns data that describes the plot,
  and computes samples when asked.
- If the non-goal is kept, plots printed as text (31.6) and written to files still fit it, with
  a small rewording: they are output, not an interface.

### 31.4 Syntax

The same as `solve` in Q25 (option B): an expression with a bound variable over a range.

```
plot <expr> { "," <expr> } for <variable> in <low>..<high>
```

- `plot` is a new keyword at the start of a statement. Like a command, it is a statement of its
  own, not part of an expression.
- Several expressions give several curves in one plot, with one shared range.
- No functions as values (Q26) are needed: the variable is bound as in a `where` clause
  (§2.5.2), and user functions are called with it as usual.
- The range sets the unit of the variable, as in Q25.2: `0 s..3 s`.
- The range is the **initial view**. A front end that can zoom or pan asks for other ranges
  (31.5) without a new statement.

### 31.5 The core's part: a plot API

1. **A plot result.** The statement returns a new outcome, a **plot**, that holds:

   - the echo of each expression, as rendered pieces with roles (as the echo is today), so that
     a front end can colour the legend;
   - the compiled code of each expression, with its bound variable;
   - the initial range, and the unit of each axis (item 5);
   - a **snapshot** of the session values it reads (variables, functions, settings), so that it
     draws the same curve later even if `$a` changes. A front end that wants a live plot runs the
     statement again.

   It does not hold samples: only the front end knows its size.

2. **Sampling on request, for any view.** A front end asks for samples of one curve over any
   range of `x`, at any resolution: the initial range at the terminal's width, or a zoomed range
   at a window's width in pixels. The same call serves a braille plot, a TUI and a GUI. Each
   sample is one of:

   - a value, with a guaranteed bound on its error;
   - **undefined**, where the expression is a domain error (`sqrt` of a negative number, `1/0`);
   - **too complex**, where a work limit (0008) was reached.

   An error at one point is a gap in the curve, not an error for the whole plot. A plot where every
   point fails is an error, with the message of the first point.

3. **Fast, interruptible, in steps.** An interactive front end redraws while the user zooms, so:

   - **Low precision.** A sample only needs to be good to about one pixel. The ball arithmetic
     engine (0008) can evaluate at a fixed low precision, about 20 bits, instead of refining to
     *P* digits. Results are not marked `≈`: a plot is approximate by nature.
   - **Coarse first.** Sampling can be asked for in passes (every 8th pixel, then every 4th,
     ...), so a front end shows a rough curve at once and refines it.
   - **Cancellable.** A request can be stopped when the view changes, using the core's existing
     interrupt check (§5.3).
   - **Off the main thread.** The plot and its snapshot can be moved to a worker thread
     (`Send`), so a graphical front end does not freeze. Today's session state uses `Rc` and
     `RefCell`, so the snapshot needs its own thread-safe form, or each worker gets a copy.

4. **Deterministic.** The same plot, range and resolution give the same samples, so the API is
   testable without a screen (G7). `randf` in a plotted expression is an *invalid argument*
   error: a curve that changes on every redraw is not useful.

5. **One unit for each axis.** All samples of a curve are in one display unit: the expression's
   written unit (§7.5.2), or one best unit chosen for the initial range, never one per point.
   Curves with different dimensions in one plot are a *dimension mismatch*, with a hint to plot
   them separately. The API gives the units as data; the front end draws the labels.

6. **No drawing decisions.** Ticks, breaks, the legend's place, colours and fonts belong to the
   layout and the renderers (31.6), outside the core.

Items 1 and 2 share most of their work with `solve` (Q25): the bound variable, the range, and
evaluating an expression at many points of a range. Whichever comes first builds it.

### 31.6 Rendering: pluggable back ends

Plots must come out in several forms: braille text in a terminal, PNG images, vector graphics
(SVG, PDF), CSV data, and later the window of a TUI or graphical front end. So drawing is split
into two layers, and the second one is **pluggable**:

```
core: plot API (31.5)  →  layout: a scene  →  renderer: braille | SVG | PNG | PDF | …
                       →  data export: CSV
```

1. **Layout** turns plot data and a size into a **scene**: a description of the drawing in
   abstract coordinates, with no output format in it. A scene holds:

   - the plot area and the axes, with tick positions and their labels ("nice" values,
     1, 2, 5 × 10ⁿ, in the axis unit);
   - each curve as runs of points, broken at gaps (undefined samples) and at poles, and, with
     reliable plotting (31.7), a filled band per column;
   - the legend: each curve's echo, as rendered pieces with roles, and a style slot per curve
     (curve 1, curve 2, …), not a colour.

   Layout is done once, for every renderer, so all formats show the same ticks, labels and
   breaks.

2. **Renderers** draw a scene. Each one implements one small interface (a trait): it is given a
   scene, a size in its own units (character cells, pixels, points) and a **style** (colours,
   line widths, fonts), and produces its output: text for braille, a string for SVG, bytes for
   PNG and PDF. A GUI front end can implement the same trait over its own drawing toolkit, or
   reuse the SVG or PNG renderer.

3. **Styles** map the style slots to colours and lines. The terminal's style comes from the
   theme (§5.10), so a plot matches the REPL's colours; file formats have a default style, which a
   theme can also set.

4. **Data export** (CSV) is not a renderer: it writes the samples, not a picture, so it skips the
   layout. It sits next to the renderers and is chosen the same way.

**Where the layers live.** Layout and renderers are not part of the core: they draw, and PNG and
PDF need image and font libraries. A separate library crate, such as `rustcalc3-plot`, holds the
layout, the renderer trait and the built-in renderers. Each heavy renderer is a cargo feature, so
a build without PNG or PDF has none of their dependencies. The core stays free of drawing, and
every front end (the terminal program, a TUI, a GUI) depends on the plot crate.

**Choosing a renderer** (31.10):

- In the terminal program, by default: braille when stdout is a terminal, CSV otherwise (G6).
- To a file: the format follows the file name, `.svg`, `.png`, `.pdf`, `.csv`. The syntax is
  open: a command after the plot (`:save plot.svg`), a target on the statement
  (`plot … to "plot.svg"`, which needs strings, which the language does not have), or an option
  for scripts (`--plot-out plot.svg`).
- A setting for the terminal format, `plot braille|sixel|kitty|csv`, for terminals that show
  images.

**Braille** (U+2800–U+28FF, 2 × 4 dots per cell) is the first renderer: it works in every
terminal that shows Unicode, prints as text (so `:copy` works and §1.3 allows it as it is), and
needs no dependencies. Its limit is resolution: an 80-column plot is 160 × 4·rows dots.

### 31.7 Reliable plotting (optional)

A point sample can miss what happens between two points: a narrow spike, or a pole that makes the
curve jump from top to bottom. The engine has an advantage here. It works with balls (0008), and
its operations already accept wide input balls. Evaluating with `$x` as the whole interval of one
pixel column, not one point in it, gives a range of `y` that is **guaranteed** to contain the
curve over that column. Spikes cannot be missed, a pole shows as a column that fills the plot,
and the drawing never joins the two sides of a pole by mistake. This is how "reliable plotting"
tools such as GrafEq work.

In the API, this is a second kind of request: "the range of `y` over each of these `x`
intervals", next to "the value of `y` at each of these points". The layout asks for one interval
per column of the output's resolution: per dot column for braille, per pixel column for PNG or a
window. Vector formats have no pixels; for them the layout picks a column width from the size of
the drawing.

Two limits:

- **Comparisons on a wide ball are often undecided.** `if($x < 0, …)` over a column that
  contains 0 has no single answer. Today a comparison refines until it decides (§3.1.3); here it
  needs a three-way answer (less, greater, unknown), and an unknown column falls back to point
  samples.
- **Wide balls grow.** For `$x - $x` the ball of the column does not cancel, so the range is wider
  than the curve. That is still correct, just less tight; splitting the column in two narrows it.

### 31.8 Difficulty

**M** for point plots in the terminal, if Q25 exists; **L** without it. Reliable plotting adds
**M**. A graphical front end is a separate project, outside this question.

| Part | Size |
|---|---|
| `plot` statement, bound variable, range (shared with Q25) | M |
| Plot outcome, snapshot, sampling API, per-point results | M |
| Low-precision evaluation with error bounds | S |
| Passes, cancelling, a thread-safe snapshot | M |
| Plot crate: layout (ticks, breaks, legend), the scene, the renderer trait, styles | M |
| Braille renderer | S |
| SVG renderer | S |
| PNG and PDF renderers, behind cargo features | M |
| CSV export | S |
| Choosing a format; saving to a file | S |
| Interval requests, three-way comparisons | M |
| Spec: a new section, changes in §1.3, §2, §5.6, and the public API | M |

### 31.9 Recommended stages

1. After Q25's bound variable and range exist: the plot API (31.5, items 1, 2, 4 and 5), the
   plot crate with layout and the renderer trait, and the first renderers: braille in the
   terminal, CSV elsewhere.
2. What an interactive front end needs: passes, cancelling, a thread-safe snapshot. Worth doing
   before a TUI or GUI starts, and testable without one.
3. Reliable plotting with interval requests.
4. More renderers: SVG, then PNG and PDF; sixel or kitty images in terminals that show them;
   saving to a file.
5. Later, if wanted: polar and parametric plots (`for $t in …` giving `x` and `y`), and the TUI
   or graphical front end itself, on the same plot crate.

### 31.10 Open sub-questions

1. **Renderers in the first version:** braille and CSV (recommended), with SVG, PNG and PDF
   after, or all at once.
2. **Saving to a file:** a command (`:save plot.svg`, recommended, since the language has no
   strings), a target on the statement, or only a command-line option for scripts.
3. **The plot crate:** a separate crate (recommended), or a module of the terminal program that a
   GUI would have to split out later.
4. **The non-goal:** reverse it for a future TUI or GUI, or reword it only to allow plots printed
   as text and written to files. Either way, the plot API of 31.5 is the same.
5. **Statement or value:** `plot` as a statement of its own (recommended), or a value that can be
   stored in a variable (`$p = plot …`) and drawn again, which a GUI could list and reopen.
6. **Snapshot or live:** a plot keeps the session values from when it ran (recommended), or
   follows later changes to `$a` and `#f`, which a GUI could use for sliders.
7. **Public API:** the plot API becomes part of the core library's public interface, with the
   same stability as `Session` and `Outcome`. Which types are public, and how stable they are.
8. **Height in the terminal:** a setting (`plot_height`), a fixed fraction of the width, or as
   tall as the terminal.
9. **Reliable plotting** in the first version, or point samples first (recommended).
10. **Range of `y`:** the whole range of the samples, or clipped to leave out poles (recommended:
   clip to the central range of the finite samples, and mark clipped columns).

## Q32. Expressions as setting values

### 32.1 The question

Should `:set` and `with` take an expression where a setting needs a whole number, as
`:set exact_bits 2^20` or `:set precision $p`? Today the value must be written as digits, with
`_` separators allowed (`1_000_000`).

### 32.2 Proposal

- **Only the numeric settings:** `precision`, `exact_bits`, `compare_digits`, `max_depth`, `seed`
  and `base N`. Word values (`hex`, `fraction`, `on`) stay words, so `:set base hex` never reads
  a name.
- **The value must be an exact whole number in range.** `1/3`, `sqrt 2` and `5 m` are
  *invalid argument* errors: "precision must be a whole number, got 1/3".
- **Variables work**, and the expression does not change `$ans` or the earlier results:
  commands never do (§3.9).
- **`with`:** a comma inside brackets, as in `max(10, 20)`, must not end the setting.
- **Errors** inside the expression point into the command line, with spans shifted to it.
- **Options** keep plain numbers: they are read before the session exists, and an expression
  would need quoting in the shell.

### 32.3 Difficulty

Small: the session already evaluates expressions, and commands already have spans. The comma
rule of `with` is the only new parsing. About an hour or two with the spec and tests.

**Recommendation:** do it when it is wanted; nothing depends on it.

## Q33. `:config`, namespaced settings and user limits

### 33.1 Settled so far

- **`:config`** lists every setting with its current value and its default, marks those that
  differ, and says where each value came from: `default`, `option`, `rc:LINE`, `FILE:LINE`
  (a loaded file) or `session`. **`:config get NAME`** shows one; **`:config set NAME VALUE`**
  changes one. `:config reset [NAME]` puts settings back to their defaults.
- **Namespaces:** `display.*` (`precision`, `format` (now `display`), `exponent`, `polar`,
  `base`, `units`), `compute.*` (`complex`, `compare`, `compare_digits`), `limits.*` and
  `session.*` (`seed`, `show_inputs`, `timing`).
- **Short names** work wherever they are unambiguous: `:config set precision 5`,
  `pi with precision 5`. Output and errors always show the full name.
- **`:set` and `:get` stay**, as shortcuts for `:config set` and `:config get`; `:set` alone is
  `:config`. Existing RC files and scripts keep working.
- **Every work limit becomes a setting** (replacing decision 0008's "not settings"), in decimal
  digits where the unit is digits, under `limits.*`: `exact_digits` (now `exact_bits`, 19,728),
  `call_depth` (now `max_depth`, 256), `real_size` (operations in a computed real, 100,000),
  `real_depth` (nesting of a computed real, 10,000), `work_digits` (digits of one step,
  78,913) and `written_digits` (a computed real made exact, 5,050,446). Old names stay as
  aliases (`exact_bits` in bits). Each has a hard top: the stack bounds `real_depth` and
  `call_depth`, memory the others.
- **Errors teach the limits:** each names the setting, what was needed when it can be worked out,
  and the fix: `hint: 9000! with exact_digits 40000, or :set exact_digits 40000`.
- Possible additions: `--set NAME=VALUE` for every setting; a `limits normal|large|huge` preset.
- Order: the `:config` redesign first, then the limits, so they get their final names at once.
- **The core describes its settings as data:** for each, the full name, the type and allowed
  values or range, the default, the current value, where it came from, and a one-line
  description. `:config`, the limit hints and a future GUI's settings panel all read this; none
  of them parse text or repeat the definitions.
- **Front-end settings are registered by name.** At startup the front end gives the core its
  namespace and names, such as `repl` with `theme` and `prompt`; a GUI would register `gui.*`
  the same way. The core keeps them as plain strings and uses them only to:
  - **resolve names and give hints across both sets:** `theme` finds `repl.theme`, `thme` gets
    "did you mean `repl.theme`?", and a short name that two settings share is an error that
    asks for the full name. A clash is refused when the names are registered, so the REPL's
    names are checked by a test;
  - **pass front-end settings on:** `:config get/set` of a registered name returns an outcome
    with the full name, the value as written and its span, as `:load` returns
    `Outcome::Command`. The front end checks the value, applies it, and reports errors at the
    span.
  - **refuse them after `with`,** which changes only how a result is computed and shown.

  The core never checks, stores or reads front-end values, and knows nothing of themes,
  prompts or `config.toml`. For the list, the core gives its entries and the front end adds
  its own. The front end keeps its values where it likes (the CLI in `config.toml`).
  Considered and not chosen: no registration, with front-end settings always written in full
  and every unknown namespace passed on. It is simpler, but loses short names, hints across
  both sets and clash checks.

### 33.2 The name clash with the config file (settled)

"Config file" already means `config.toml` (theme, prompts). **The command is `:config`, and it
shows both:** the calculator settings, and the front end's own settings through the
registration above. The CLI's appear as `repl.theme` and `repl.prompt`, with the source
`config file`. `repl.prompt` can change live; `repl.theme` is read-only at first, since output
colours are fixed at startup. The README's note that calculator settings go in the RC file, not
the config file, stays true: `config.toml` holds only the front end's settings.

Considered and not chosen: naming the command `:settings` (no clash, but the theme and prompt
would not be visible from inside the calculator), merging calculator settings into
`config.toml`, and renaming the file.
