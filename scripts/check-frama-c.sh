#!/usr/bin/env bash
# Deductive proofs of the generated C, with Frama-C's WP and Alt-Ergo, from
# the ACSL contracts the c-embedded cartridge writes. For every embedded model:
#   - no run-time error: no signed overflow, no unsigned wrap, no narrowing
#     cast that loses a value, no access outside an array, no invalid pointer
#     (-wp-rte with the unsigned warnings on);
#   - every function meets its contract: PREFIX_rules_hold returns true only
#     for a valid object (and for every one when every rule is stated), every
#     event keeps a valid object valid, leaves it unchanged when it does not
#     succeed, and, when every rule is stated in ACSL and no integrator's
#     function is called, never fails its own rule check: the gate's proof,
#     done again on the C;
#   - every loop terminates.
# Then a self-test: a weakened guard must make the proof fail, so the proof
# cannot pass vacuously.
# Frama-C from PATH, else the official image (QED_FRAMA_C_IMAGE, default
# framac/frama-c:33.0) through Docker. Heavy: CI or `aec`.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=${QED:-target/debug/qed}
image=${QED_FRAMA_C_IMAGE:-framac/frama-c:33.0}
timeout=${QED_WP_TIMEOUT:-30}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
chmod 777 "$work"

# wp DIR FILE: prove one C file; print the summary; fail unless every goal is proved.
wp() {
  local dir=$1 file=$2 out
  local args=(-wp -wp-rte -warn-unsigned-downcast -warn-unsigned-overflow
              -wp-prover alt-ergo -wp-timeout "$timeout" -wp-par "$(nproc)"
              -wp-cache none -cpp-extra-args="-I$dir" "$dir/$file")
  if command -v frama-c >/dev/null; then
    out=$(cd "$work" && frama-c "${args[@]}" 2>&1)
  else
    out=$(docker run --rm -v "$work:/w" -w /w "$image" \
          sh -c 'why3 config detect >/dev/null 2>&1; frama-c "$@"' frama-c "${args[@]}" 2>&1)
  fi
  local summary
  summary=$(grep -E 'Proved goals:' <<<"$out" || true)
  grep -E '\[wp\] \[(Timeout|Unknown|Failed)\]|User Error|error' <<<"$out" || true
  echo "$summary"
  [[ $summary =~ Proved\ goals:\ +([0-9]+)\ /\ ([0-9]+) ]] && [[ ${BASH_REMATCH[1]} == "${BASH_REMATCH[2]}" ]]
}

status=0
for model in model/domain/pump.tuml model/domain/sampler.tuml model/domain/probe.tuml \
             model/fixtures/rounds.tuml model/fixtures/basket.tuml \
             model/fixtures/pool.tuml; do
  name=$(basename "$model" .tuml)
  "$qed" gen embedded --model "$model" --out "$work/$name" >/dev/null
  if wp "$name/c-embedded" "$name.c"; then
    echo "Frama-C WP: every goal proved: $model"
  else
    echo "FAIL: Frama-C WP left goals unproved: $model"; status=1
  fi
done

# Self-test: loosen the guard that keeps the remaining volume above a dose
# (`remaining > 100` to `remaining > 0`). The C still compiles, but a tick
# can now take the remaining below zero: WP must fail. (Loosening the other
# guard, `delivered <= 4900`, would not do: the rule "never more than
# programmed" already implies it, and WP uses the rule.)
c=$work/pump/c-embedded/pump.c
guard='((int32_t)self->remaining > 100)'
grep -qF "$guard" "$c" || { echo "FAIL: self-test guard not found"; exit 1; }
# The first occurrence in the code, not in a contract (the postconditions'
# `ensures` repeat the guard under \old).
awk '!done && !/ensures/ && sub(/\(int32_t\)self->remaining > 100/, "(int32_t)self->remaining > 0") { done = 1 } { print }' "$c" >"$c.new" && mv "$c.new" "$c"
grep -q "remaining > 0" "$c" || { echo "FAIL: self-test guard not loosened"; exit 1; }
if wp pump/c-embedded pump.c >/dev/null; then
  echo "FAIL: a loosened guard was proved: the proof is vacuous"; status=1
else
  echo "Self-test: a loosened guard is not proved"
fi
exit $status
