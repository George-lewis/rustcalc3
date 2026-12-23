#!/bin/bash
# Times rustcalc3 builds against each other with hyperfine: the workloads of
# docs/performance.md. Usage: benches/run.sh NAME=BINARY [NAME=BINARY ...]
# Example: benches/run.sh main=/tmp/rustcalc3-main new=target/release/rustcalc3
# Writes one hyperfine JSON file per workload to benches/results/ and prints medians.
set -u
D=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$D/results"
names=(startup factorial pi1000 e1000 sqrt2_1000 lnpow300 atancosh500 rational_pow units50
       hidden_zero cbrt30 fib18 calls18 tests_light tests_script)
args=("1+1" "2000!" "pi with precision 1000" "exp(1) with precision 1000"
      "sqrt(2) with precision 1000" "ln(2)^sin(3) with precision 300"
      "atan(1/7) * cosh(3/5) with precision 500" "(1/3 + 1/7)^200 == (10/21)^200"
      "12345 km/h to mi/s with precision 50" "sqrt(2) + sqrt(3) == sqrt(5 + 2 sqrt(6))"
      "30!^(1/3) with precision 200" "-f $D/fib.calc" "-f $D/calls.calc"
      "-f $D/tests_light.calc" "-f $D/tests.calc")
for i in "${!names[@]}"; do
  a=${args[$i]}
  if [[ $a == -f* ]]; then q="$a"; else q="-- '$a'"; fi
  runs=15; [[ ${names[$i]} == tests_script ]] && runs=5
  cmds=()
  for nb in "$@"; do cmds+=(-n "${nb%%=*}" "${nb#*=} --no-rc --seed 0 $q"); done
  # -i: tests.calc and tests_light.calc contain statements that fail on purpose.
  hyperfine -N -i --warmup 2 --min-runs $runs --style none \
    --export-json "$D/results/${names[$i]}.json" "${cmds[@]}" > /dev/null 2>&1 \
    || echo "failed: ${names[$i]}"
done
python3 - "$D/results" "${names[@]}" <<'PY'
import json, sys
d, names = sys.argv[1], sys.argv[2:]
def fmt(s): return f"{s * 1000:.1f} ms" if s < 10 else f"{s:.2f} s"
rows = [{x["command"]: x["median"] for x in json.load(open(f"{d}/{n}.json"))["results"]} for n in names]
cols = list(rows[0])
print(f"{'workload':13}" + "".join(f"{c:>12}" for c in cols))
for n, r in zip(names, rows):
    print(f"{n:13}" + "".join(f"{fmt(r[c]):>12}" for c in cols))
PY
