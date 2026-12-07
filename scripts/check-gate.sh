#!/usr/bin/env bash
# The Lean gate: proofs use no `sorry`, valid models pass, and broken fixtures
# produce exactly the diagnostics recorded next to them.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
gate=lean/.lake/build/bin/qed-check
status=0

axioms=$(cd lean && lake env lean ../scripts/gate-axioms.lean)
echo "$axioms"
if grep -q sorryAx <<<"$axioms"; then echo "FAIL: the gate theorem depends on sorry"; status=1; fi

for f in model/domain/*.tuml model/self/*.tuml; do
  if QED_CHECK=$gate "$qed" check "$f" >/dev/null; then echo "pass: $f"
  else echo "FAIL (expected to pass): $f"; status=1; fi
done

for f in model/fixtures/gate/*.ir.json; do
  expected=${f%.ir.json}.expected.json
  if diff <("$gate" "$f" | python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, sort_keys=True))') "$expected"; then
    echo "diagnostics as expected: $f"
  else
    echo "FAIL (diagnostics differ): $f"; status=1
  fi
done
for p in model/patches/*.tpatch; do
  expected=model/fixtures/$(basename "${p%.tpatch}").tuml
  if QED_CHECK=$gate "$qed" apply model/domain/shop.tuml "$p" --dry-run | diff - "$expected" >/dev/null; then
    echo "patch applies and passes the gate: $p"
  else
    echo "FAIL (patch): $p"; status=1
  fi
done
exit $status
