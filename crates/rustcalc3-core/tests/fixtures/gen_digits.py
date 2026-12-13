"""Reference digits for the number engine tests (docs/design/testing.md §2).

Run with mpmath installed:  python gen_digits.py > digits.txt

Each line is `<case>\t<digits>e<exponent>`: the first 1060 significant digits, truncated, of the
value 0.<digits> × 10^<exponent> (sign first if negative). The tests round them to 1000 digits.
"""
import mpmath

mpmath.mp.dps = 1200

def q(s):
    n, _, d = s.partition("/")
    return mpmath.mpf(n) / mpmath.mpf(d or 1)

CASES = [
    ("pi", lambda: mpmath.pi),
    ("exp 1", lambda: mpmath.e),
    ("exp -5/2", lambda: mpmath.exp(q("-5/2"))),
    ("exp 100", lambda: mpmath.exp(100)),
    ("exp 1/1000", lambda: mpmath.exp(q("1/1000"))),
    ("sqrt 2", lambda: mpmath.sqrt(2)),
    ("sqrt 1/3", lambda: mpmath.sqrt(q("1/3"))),
    ("ln 2", lambda: mpmath.log(2)),
    ("ln 3", lambda: mpmath.log(3)),
    ("ln 1/7", lambda: mpmath.log(q("1/7"))),
    ("ln 1000000", lambda: mpmath.log(1000000)),
    ("sin 1", lambda: mpmath.sin(1)),
    ("cos 1", lambda: mpmath.cos(1)),
    ("sin 100", lambda: mpmath.sin(100)),
    ("sin 10000000000", lambda: mpmath.sin(10**10)),
    ("cos 1/1000", lambda: mpmath.cos(q("1/1000"))),
    ("sin -3", lambda: mpmath.sin(-3)),
    # sin/cos edge paths: tiny arguments, and arguments just past a multiple of π/2
    ("sin 1/1000000000000000000000000000000", lambda: mpmath.sin(q("1/1000000000000000000000000000000"))),
    ("cos 1/1000000000000000000000000000000", lambda: mpmath.cos(q("1/1000000000000000000000000000000"))),
    ("sin 1/1000000", lambda: mpmath.sin(q("1/1000000"))),
    ("sin 355/113", lambda: mpmath.sin(q("355/113"))),
    ("cos 355/226", lambda: mpmath.cos(q("355/226"))),
    ("sin 103993/33102", lambda: mpmath.sin(q("103993/33102"))),
    ("cos 7/4", lambda: mpmath.cos(q("7/4"))),
    ("atan 1/2", lambda: mpmath.atan(q("1/2"))),
    ("atan 10", lambda: mpmath.atan(10)),
    ("atan -1/1000", lambda: mpmath.atan(q("-1/1000"))),
    ("inv 7", lambda: 1 / mpmath.mpf(7)),
]

for name, f in CASES:
    x = f()
    sign = "-" if x < 0 else ""
    x = abs(x)
    exponent = int(mpmath.floor(mpmath.log10(x))) + 1
    digits = mpmath.floor(x * mpmath.mpf(10) ** (1060 - exponent))
    print(f"{name}\t{sign}{int(digits)}e{exponent}")
