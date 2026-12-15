# Open questions

Each question lists options and a **recommendation**. When a question is settled, edit the spec,
add a record in `decisions/NNNN-*.md`, and remove the entry here.

Settled so far: Q1–Q15 ([0001](decisions/0001-initial-language-decisions.md)), Q16
([0002](decisions/0002-logical-functions.md)), Q17
([0003](decisions/0003-number-representation.md)), Q18 ([0004](decisions/0004-units.md)), Q19
([0005](decisions/0005-number-bases.md)), Q20 ([0006](decisions/0006-local-bindings.md)), Q21
([0007](decisions/0007-bitwise-functions.md)), Q22 ([0008](decisions/0008-work-limit.md)) and Q23
([0009](decisions/0009-prompt-templates.md)).

Open: Q24 (lists), Q25 (solving equations), Q26 (functions as values), Q27 (vectors and
matrices), Q28 (a NumPy-style API) and Q29 (complex numbers). Q25 and Q27 build on Q24, and Q28
on Q27; Q26 is optional for all of them. Q29 stands alone, but complex eigenvalues (Q27.9) and
complex roots (Q25) need it.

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
- **C** is the most general, and leads to `map`, plotting and more. It needs Q26, a much bigger
  change. B does not block it: if Q26 is accepted later, `roots(#h, A..B)` can be added next to
  `solve`, with the same search behind both.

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

**5. Complex eigenvalues: need complex numbers** (Q28: XL), whatever the route.

| Route | Needs besides matrix values | Gives |
|---|---|---|
| 1. Closed formulas | `trace`, `det`, lists | 2 × 2 and 3 × 3, often exact |
| 2. `solve` on det(*A* − λ*I*) | Q25, `det`, `eye` | any small size; real eigenvalues; exact when simple |
| 3. Exact polynomial and its roots | a builtin for the coefficients; roots of a polynomial | the same, with repeated eigenvalues found exactly |
| 4. Iterative | recursion or loops; indexing and building; `approx` | the largest eigenvalue easily; the full QR algorithm with difficulty |
| 5. Complex | complex numbers | rotations, oscillations |

**Recommendation.** Do not make the language more powerful just for eigenvalues. Once Q25
exists, route 2 lets users compute them for small matrices. If `eig` becomes a builtin, build it
on route 3: the exact characteristic polynomial and Q25's root search with exact candidates. That
gives exact answers such as `√2` and `φ`, which floating-point libraries cannot, and finds
repeated eigenvalues correctly. It stays real-only until complex numbers exist. Eigenvectors then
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
| complex results: `eig` of a rotation is complex | no complex numbers | `eig` only for real eigenvalues, or a complex number kind first |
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
  no mutation, no complex numbers, ranks 1 and 2 only.
- **Leave out for now:** complex numbers, `eig` and `svd`, slicing syntax and keyword arguments.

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

## Q29. Complex numbers

### 29.1 The question

Every number is real today: `sqrt(-4)`, `ln(-1)` and `asin 2` are domain errors (§6.1). Should
rustcalc3 support complex numbers, and should they replace those errors?

### 29.2 Use cases

| Use case | Example | Without complex numbers |
|---|---|---|
| Roots of polynomials | `x² + 1 = 0` has roots `±i` | no roots, or an error |
| Eigenvalues | a rotation matrix has eigenvalues `cos θ ± i sin θ` (Q27.9) | a domain error |
| AC circuits | the impedance of a resistor and an inductor: `(3 + 4i) Ω`, its size `5 Ω` and phase `53.13°` | two separate calculations |
| Signals | phasors, `e^(iωt)`, the FFT (Q28) | not possible |
| Mathematics | `e^(iπ) = -1`, `i^i`, the principal value of `ln(-1)` | domain errors |
| Quadratic formula | `#quad` that works for every discriminant | fails when it is negative |

### 29.3 Recommended design

**Literal.** `i` is a new constant, like `π` and `e`: `3 + 4i`, `2i`, `i^2`. `i` is free today:
it is not a unit or a builtin. `4i` already parses as `4 × i` by juxtaposition (§2.4.1), so no new
syntax is needed. The echo shows `3 + 4i`.

**Values.** A complex number is a pair of the existing numbers: real part and imaginary part,
each rational, form or computed real (§3.1). So:

- **Gaussian rationals are exact:** `(1 + 2i)(3 - i)` is `5 + 5i`, and `1 / (1 + i)` is
  `1/2 - i/2`.
- **Forms work in each part:** `sqrt(-2)` is `√2 i`, and `e^(iπ/2)` can be recognized as `i`.
- **The limit is the same as for real numbers:** a part that mixes two constants (`1 + √2`)
  is a computed real (§3.1.2).
- **A result whose imaginary part is exactly 0 is real,** and is shown and used as a real number.
  If the imaginary part is only decided to be 0 within the tolerance (§3.1.3), the result is real
  and marked.

**Operations.**

| Kind | Rule |
|---|---|
| `+ - × ÷`, `^` with an integer exponent | exact where the parts allow |
| `^` with another exponent, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `asin`, … | principal values, with the usual branch cuts (written in the spec, as in C99 and IEEE) |
| new builtins | `re`, `im`, `conj`, `arg` (the angle, in (−π, π]), `abs` (the modulus), `cis θ` (= cos θ + i sin θ) |
| `< ≤ > ≥`, `max`, `min`, `floor`, `round`, `sign`, `!`, bitwise functions | an *invalid argument* error for a non-real value: complex numbers have no order |
| `==`, `≠` | compare both parts |

**Real or complex mode.** This is the main choice, since it changes the meaning of existing input.

- **A. Always complex.** `sqrt(-4)` is `2i`. Simple, but a user who never wants complex numbers
  gets `2i` where an error would have caught a mistake. `(-8)^(1/3)` becomes the principal root
  `1 + √3 i`, not `-2`, which surprises most people.
- **B. A setting** *(recommended)*: `:set complex on` (off by default), also `with complex on`
  and `--complex on`. `i` and complex values always work, since writing `i` is a clear request.
  But a real function given a real argument outside its real domain only returns a complex result
  when the setting is on. Otherwise it stays a domain error, with a new hint: "`:set complex on`
  for a complex result". This keeps today's behaviour, and the hint makes the feature easy to
  find. Most scientific calculators work this way.
- **C. Separate functions,** such as `csqrt`, `cln`. No surprises, but twice the function names,
  and `^` cannot have a twin.

**Display.**

- Rectangular by default: `3 + 4i`, `-2i`, `≈ 0.5 + 0.8660254038i`. The exact form, then `≈` and
  the approximate one, as for real numbers: `1/2 + √3/2 i ≈ 0.5 + 0.8660254038i`.
- A polar display could be a setting value, such as `display polar`: `5∠53.13010235°`, or
  `5 e^(0.927i)`. See 29.5.
- One line in all places: plain value, `{ans}`, `inputs:`, `:copy`. `{ans}` rounds each part by
  the same rule (§5.10.1).
- Values in another base: each part in that base, or an error. See 29.5.

**Units.** A complex quantity has one unit: `(3 + 4i) Ω`. The number is put in parentheses
before a unit, as fractions are (§7.5.3). `abs` keeps the unit (`5 Ω`), and `arg` gives an angle
(§7). Temperatures cannot be complex.

**Interaction with other questions.**

- **Q25 `solve`** searches a real range, so it finds real roots only. Complex roots of polynomials
  need a separate algorithm (Durand–Kerner or Aberth), as a `roots` builtin for polynomials.
- **Q27.9 eigenvalues:** route 3 (the exact characteristic polynomial) gives all eigenvalues,
  complex ones included, with that polynomial algorithm.
- **Q28 NumPy:** `#np.sqrt(-1)` can return `i` regardless of the setting, as NumPy's complex
  functions do, which namespaces make possible.

### 29.4 Difficulty

**XL**, like the units system: a new kind of number through the whole core.

| Part | Size |
|---|---|
| The value: a pair of numbers, with exact arithmetic and the "is it real?" decision | M |
| Display: rectangular, exact and approximate, `{ans}`, units | M |
| Elementary functions with principal values and branch cuts, as computed reals | L |
| Domain rules for every builtin: which accept complex values, which give an error | M |
| The `complex` setting, hints, `with`, `--complex` | S |
| Spec: a new section of §3, and changes in §4, §5, §6 and §7 | L |
| Roots of polynomials (Durand–Kerner) | M |

**Recommended stages:**

1. Complex values, `i`, `+ - × ÷`, integer powers, `re`, `im`, `conj`, `abs`, `arg`, display.
   Exact Gaussian rationals.
2. Elementary functions with principal values, and the `complex` setting.
3. Roots of polynomials, then complex eigenvalues (Q27.9).
4. Polar display, if wanted.

### 29.5 Open sub-questions

1. **`i` or `j`.** Electrical engineers write `j`. Options: `i` only (recommended), both, or a
   setting.
2. **Mode:** option A, B (recommended) or C in 29.3.
3. **Odd roots of negative numbers** in complex mode: `(-8)^(1/3)` as the principal value
   `1 + √3 i`, as in mathematics software, or `-2`. `cbrt` stays real either way.
4. **Polar display:** a value of `display`, or a separate setting such as `complex polar`. Also
   the notation: `5∠53.13°` or `5 e^(0.927i)`.
5. **`arg` and angle units:** a number in radians, as `atan2` returns today, or an angle quantity.
6. **Other bases:** each part shown in the base, or an *invalid argument* error.
