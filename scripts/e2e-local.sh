#!/usr/bin/env bash
# End to end: start the shop generated for the `local` profile with Docker
# Compose (service, PostgreSQL, telemetry collector) and use its API as a
# client would. Needs Docker with the compose plugin, and Python 3.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=generated/local/shop/deploy-compose
compose=(docker compose -f "$dir/compose.yaml")
cleanup() {
  status=$?
  if [ $status -ne 0 ]; then "${compose[@]}" logs --no-color --tail 80 || true; fi
  "${compose[@]}" down -v --remove-orphans >/dev/null 2>&1 || true
  exit $status
}
trap cleanup EXIT
sh "$dir/secrets.sh"
"${compose[@]}" up -d --build
python3 scripts/e2e_local.py "$dir/secrets/api-token"
# Restart: the data and the schema version survive.
"${compose[@]}" restart shop
python3 scripts/e2e_local.py "$dir/secrets/api-token" --after-restart
# Logs are JSON, one object per line.
"${compose[@]}" logs --no-color --no-log-prefix shop | python3 -c '
import json, sys
lines = [l for l in sys.stdin if l.strip()]
assert lines, "no logs"
for l in lines:
    json.loads(l)
print(f"logs: {len(lines)} JSON lines")'
echo "e2e: all checks passed"
# Resources (QED_RESOURCES=FILE: a Markdown report): image size, memory after
# the checks, request latency.
if [ -n "${QED_RESOURCES:-}" ]; then
  {
    echo "### The generated shop service (local profile)"
    echo
    echo "| Measure | Value |"
    echo "| --- | ---: |"
    echo "| image \`shop:1\` | $(docker image inspect --format '{{.Size}}' shop:1 | awk '{printf "%.1f MB", $1/1e6}') |"
    echo "| memory of the service after the checks | $(docker stats --no-stream --format '{{.MemUsage}}' "$("${compose[@]}" ps -q shop)" | cut -d/ -f1) |"
    echo
    python3 scripts/measure_service.py "$dir/secrets/api-token" 300
    echo
    echo "Memory of the service after the load: $(docker stats --no-stream --format '{{.MemUsage}}' "$("${compose[@]}" ps -q shop)" | cut -d/ -f1)."
  } >"$QED_RESOURCES"
  cat "$QED_RESOURCES"
fi
