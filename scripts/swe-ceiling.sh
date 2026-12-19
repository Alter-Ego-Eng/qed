#!/usr/bin/env bash
# The deterministic ceiling on SWE-bench Verified (roadmap step 19): what
# qed's structure lift contributes, measured with no LLM. Heavy (clones about
# a dozen repositories): run on `aec` or in CI, never on a laptop.
#
#   scripts/swe-ceiling.sh [WORKDIR [--split dev|test]]     (default: ./.swe, all tasks)
#
# QED_BENCH=PATH uses a prebuilt qed-bench (for a machine without Rust).
#
# Writes docs/benchmarks/results/swe-ceiling.json.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
work=${1:-$root/.swe}
shift || true
out=docs/benchmarks/results/swe-ceiling${1:+-${2:-}}.json
mkdir -p "$work/repos"
tasks=$work/verified.jsonl

if [ ! -s "$tasks" ]; then
  python3 - "$tasks" <<'PY'
import json, sys, time, urllib.request
out = open(sys.argv[1], "w")
base = "https://datasets-server.huggingface.co/rows?dataset=princeton-nlp%2FSWE-bench_Verified&config=default&split=test"
offset = 0
while True:
    for attempt in range(5):
        try:
            with urllib.request.urlopen(f"{base}&offset={offset}&length=100", timeout=60) as r:
                rows = json.load(r)["rows"]
            break
        except Exception:
            time.sleep(5 * (attempt + 1))
    else:
        sys.exit("could not fetch the dataset")
    if not rows:
        break
    for row in rows:
        out.write(json.dumps(row["row"], sort_keys=True) + "\n")
    offset += len(rows)
print(f"{offset} tasks", file=sys.stderr)
PY
fi

for repo in $(python3 -c 'import json,sys; print("\n".join(sorted({json.loads(l)["repo"] for l in open(sys.argv[1])})))' "$tasks"); do
  dir=$work/repos/${repo//\//__}
  [ -d "$dir/.git" ] || git clone -q "https://github.com/$repo.git" "$dir"
done

cd "$root"
bench=${QED_BENCH:-}
if [ -z "$bench" ]; then
  cargo build -q --release -p qedra-bench
  bench=target/release/qed-bench
fi
mkdir -p docs/benchmarks/results
"$bench" swe "$tasks" --repos "$work/repos" "$@" --out "$out"
