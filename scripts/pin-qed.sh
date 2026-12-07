#!/usr/bin/env bash
# Pin the qed tools that coding agents use while working on qed itself
# (.mcp.json, .claude/settings.json): copy the current qed and Lean gate into
# .qed-pinned/ (git-ignored). Run it after the checks pass, so a half-finished
# change in the working tree never breaks the agent's own tools.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p qed-cli
(cd lean && lake build -q qed-check)
mkdir -p .qed-pinned
cp target/debug/qed .qed-pinned/qed
cp lean/.lake/build/bin/qed-check .qed-pinned/qed-check
echo "pinned qed $(git rev-parse --short HEAD)$(git diff --quiet || echo '+changes')" | tee .qed-pinned/VERSION
