#!/usr/bin/env python3
"""Checks that two rustcalc3 builds print the same thing.

Usage: benches/compare.py OLD_BINARY NEW_BINARY

Runs, through both builds, as scripts:
- every input of the spec transcripts (docs/spec/*.md, lines starting with "> "),
- the bench scripts (benches/*.calc),
- typos: deterministic one- and two-edit mutations of the names in those scripts, and random
  words, which exercise the "did you mean" suggestions.
Prints the first differences and exits with 1 if there are any.
"""

import difflib
import pathlib
import random
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def scripts():
    spec = [
        line[2:]
        for md in sorted((ROOT / "docs/spec").glob("*.md"))
        for line in md.read_text().splitlines()
        if line.startswith("> ")
    ]
    yield "spec inputs", "\n".join(spec)
    for calc in sorted((ROOT / "benches").glob("*.calc")):
        yield calc.name, calc.read_text()
    yield "typos", "\n".join(typos())


def typos():
    rnd = random.Random(0)
    text = " ".join(c.read_text() for c in (ROOT / "benches").glob("*.calc"))
    words = sorted(set(re.findall(r"[A-Za-z_µ°][A-Za-z_0-9µ°]*", text)))
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
    out = []
    for w in words:
        for _ in range(3):
            t = list(w)
            for _ in range(rnd.choice([1, 1, 2])):
                op = rnd.choice("dis")
                i = rnd.randrange(len(t) + (op == "i"))
                if op == "d" and len(t) > 1:
                    del t[i]
                elif op == "i":
                    t.insert(i, rnd.choice(letters))
                elif t:
                    t[min(i, len(t) - 1)] = rnd.choice(letters)
            out.append("".join(t))
    for _ in range(500):
        out.append("".join(rnd.choice(letters) for _ in range(rnd.randint(1, 9))))
    # As a value, after a number (a unit position) and as a call.
    return [s for w in out for s in (w, f"3 {w}", f"{w}(2)")]


def run(binary, text):
    p = subprocess.run(
        [binary, "--no-rc", "--color", "never", "--seed", "0", "--echo=always", "-f", "-"],
        input=text, capture_output=True, text=True, timeout=600,
    )
    return f"{p.stdout}{p.stderr}exit {p.returncode}\n"


def main():
    old, new = sys.argv[1], sys.argv[2]
    failed = False
    for name, text in scripts():
        a, b = run(old, text), run(new, text)
        lines = text.count("\n") + 1
        if a == b:
            print(f"same     {name} ({lines} lines)")
            continue
        failed = True
        print(f"DIFFERS  {name} ({lines} lines)")
        diff = difflib.unified_diff(a.splitlines(), b.splitlines(), "old", "new", lineterm="", n=1)
        for line in list(diff)[:40]:
            print("   ", line)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
