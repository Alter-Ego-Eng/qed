#!/usr/bin/env bash
# End to end: queries that follow associations (step 35d). Generate the
# service of model/fixtures/bom.tuml for the `local` profile, start it with
# Docker Compose and check the answers of its recursive queries against
# PostgreSQL, links that go round in a circle included. Needs Docker with
# the compose plugin, and Python 3.
# Usage: scripts/e2e-queries.sh [QED]
set -euo pipefail
cd "$(dirname "$0")/.."
qed=$(realpath "${1:-target/debug/qed}")
work=$(mktemp -d)
"$qed" gen local --model model/fixtures/bom.tuml --out "$work" >/dev/null
dir=$work/deploy-compose
compose=(docker compose -f "$dir/compose.yaml")
cleanup() {
  status=$?
  if [ $status -ne 0 ]; then "${compose[@]}" logs --no-color --tail 80 || true; fi
  "${compose[@]}" down -v --remove-orphans >/dev/null 2>&1 || true
  rm -rf "$work"
  exit $status
}
trap cleanup EXIT
sh "$dir/secrets.sh"
"${compose[@]}" up -d --build
python3 scripts/e2e_queries.py "$dir/secrets/api-token" "${compose[*]}"
echo "e2e queries: all checks passed"
