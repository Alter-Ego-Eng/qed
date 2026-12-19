#!/usr/bin/env bash
# The deterministic ceiling on Multi-SWE-bench (roadmap step 19b), for the
# languages qed lifts besides Python: Rust, C, C++, Go, Java and TypeScript. No LLM. Heavy (clones
# about a dozen repositories): run on `aec` or in CI, never on a laptop.
#
#   scripts/multi-swe-ceiling.sh LANG [WORKDIR]      LANG: rust | c | cpp | go | java | ts  (default WORKDIR: ./.swe)
#
# C tasks are lifted as C and C++ (their tests are often C++).
#
# QED_BENCH=PATH uses a prebuilt qed-bench (for a machine without Rust).
#
# Writes docs/benchmarks/results/multi-swe-ceiling-LANG.json.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
lang=${1:?usage: multi-swe-ceiling.sh rust|c|cpp|go|java|ts [WORKDIR]}
lift=$lang
[ "$lang" = c ] && lift=c,cpp
work=${2:-$root/.swe}
mkdir -p "$work/repos" "$work/multi-swe"
tasks=$work/multi-swe/$lang.jsonl
hub=https://huggingface.co/datasets/ByteDance-Seed/Multi-SWE-bench/resolve/main

if [ ! -s "$tasks" ]; then
  files=$(curl -sf "https://huggingface.co/api/datasets/ByteDance-Seed/Multi-SWE-bench/tree/main/$lang" |
    python3 -c 'import json,sys; print("\n".join(f["path"] for f in json.load(sys.stdin) if f["path"].endswith(".jsonl")))')
  : > "$tasks.part"
  for f in $files; do
    curl -sfL "$hub/$f" >> "$tasks.part"
  done
  mv "$tasks.part" "$tasks"
fi

for repo in $(python3 -c 'import json,sys; print("\n".join(sorted({(lambda r: r["org"]+"/"+r["repo"])(json.loads(l)) for l in open(sys.argv[1])})))' "$tasks"); do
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
"$bench" swe "$tasks" --repos "$work/repos" --lang "$lift" --out "docs/benchmarks/results/multi-swe-ceiling-$lang.json"
