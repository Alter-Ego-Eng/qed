#!/usr/bin/env bash
# Run the pinned qed (scripts/pin-qed.sh) with its pinned Lean gate; for
# coding agents working on qed itself. Without a pinned copy, fall back to
# the development build; with neither, the guard lets edits through (it is a
# guardrail, the gate and CI are the checks) and other commands fail.
root="$(cd "$(dirname "$0")/.." && pwd)"
if [ -x "$root/.qed-pinned/qed" ]; then
  export QED_CHECK="${QED_CHECK:-$root/.qed-pinned/qed-check}"
  exec "$root/.qed-pinned/qed" "$@"
elif [ -x "$root/target/debug/qed" ]; then
  exec "$root/target/debug/qed" "$@"
elif [ "${1:-}" = guard ]; then
  exit 0
fi
echo "qed is not built: run scripts/pin-qed.sh" >&2
exit 2
