#!/usr/bin/env bash
# Embedded C: every embedded model generates C11 that compiles without a
# warning under strict flags, the hand-written behaviour tests pass, and the
# MISRA C:2012 checker of cppcheck reports nothing beyond the documented
# deviations (docs/guide/embedded.md).
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
flags=(-std=c11 -Wall -Wextra -Wpedantic -Wconversion -Wsign-conversion -Wshadow -Wcast-qual
       -Wstrict-prototypes -Wmissing-prototypes -Wundef -Werror)
# Deviations: 8.7 (advisory), the functions are the API of a library, called
# from the application, so they have external linkage.
deviations=(--suppress=misra-c2012-8.7)
# QED_MISRA_ADDON: the path of misra.py when cppcheck does not find it by name.
status=0
for model in model/domain/pump.tuml; do
  name=$(basename "$model" .tuml)
  out=$work/$name
  "$qed" gen embedded --model "$model" --out "$out" >/dev/null
  src=$out/c-embedded
  test=crates/cartridges/c-embedded/tests/c/${name}_test.c
  for opt in -O0 -O2; do
    gcc "${flags[@]}" $opt -I "$src" "$src/$name.c" "$test" -o "$work/$name-test"
    "$work/$name-test"
  done
  if command -v cppcheck >/dev/null; then
    if cppcheck --addon="${QED_MISRA_ADDON:-misra}" --std=c11 --enable=style,warning,portability --quiet \
         --error-exitcode=1 "${deviations[@]}" "$src/$name.c"; then
      echo "MISRA C:2012 (cppcheck): no findings beyond the deviations: $model"
    else
      echo "FAIL: MISRA C:2012 findings: $model"; status=1
    fi
  else
    echo "cppcheck not found: MISRA check skipped (it runs in CI)"
  fi
done
exit $status
