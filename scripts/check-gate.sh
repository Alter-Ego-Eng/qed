#!/usr/bin/env bash
# The Lean gates: proofs use no `sorry`, valid models pass, broken fixtures
# (domain, platform and target) produce exactly the diagnostics recorded next
# to them, every target model passes the target gate,
# and every domain model lowers to a platform model that passes the platform gate.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
gate=lean/.lake/build/bin/qed-check
status=0

axioms=$(cd lean && lake env lean ../scripts/gate-axioms.lean)
echo "$axioms"
if grep -q sorryAx <<<"$axioms"; then echo "FAIL: the gate theorem depends on sorry"; status=1; fi

for f in model/domain/*.tuml model/self/*.tuml model/fixtures/gate/*.tuml; do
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
# Assemblies: the models of a directory checked together.
if QED_CHECK=$gate "$qed" check model/domain >/dev/null; then echo "assembly passes: model/domain"
else echo "FAIL (expected to pass): assembly model/domain"; status=1; fi
for d in model/fixtures/assembly/*/; do
  d=${d%/}
  if diff <(QED_CHECK=$gate "$qed" check "$d" --format json || true) "$d.expected.json"; then
    echo "assembly diagnostics as expected: $d"
  else
    echo "FAIL (assembly diagnostics differ): $d"; status=1
  fi
done
for f in model/fixtures/platform/*.psm.json; do
  expected=${f%.psm.json}.expected.json
  if diff <("$gate" --platform "$f" | python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, sort_keys=True))') "$expected"; then
    echo "platform diagnostics as expected: $f"
  else
    echo "FAIL (platform diagnostics differ): $f"; status=1
  fi
done
for f in model/fixtures/targets/*.target.json; do
  expected=${f%.target.json}.expected.json
  if diff <("$gate" --target "$f" | python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin), indent=2, sort_keys=True))') "$expected"; then
    echo "target diagnostics as expected: $f"
  else
    echo "FAIL (target diagnostics differ): $f"; status=1
  fi
done
for f in model/targets/*.tuml; do
  if QED_CHECK=$gate "$qed" check "$f" >/dev/null; then echo "target passes: $f"
  else echo "FAIL (target expected to pass): $f"; status=1; fi
done
# Every domain model lowers for every deployment profile, and the result
# passes the platform gate (`qed lower` runs it).
for f in model/domain/*.tuml; do
  for profile in local cloud; do
    if QED_CHECK=$gate "$qed" lower "$f" --profile "$profile" >/dev/null; then
      echo "lowers and passes the platform gate: $f ($profile)"
    else
      echo "FAIL (lowering): $f ($profile)"; status=1
    fi
  done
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
