#!/usr/bin/env bash
# Rust and Lean must decode and re-encode every IR fixture to identical bytes.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
check=lean/.lake/build/bin/qed-check
status=0
for f in model/fixtures/*.ir.json model/fixtures/gate/*.ir.json; do
  if diff <("$qed" ir compact "$f") <("$check" --roundtrip "$f") >/dev/null; then
    echo "agree: $f"
  else
    echo "DISAGREE: $f"; status=1
  fi
done
exit $status
