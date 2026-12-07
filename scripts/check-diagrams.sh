#!/usr/bin/env bash
# Render every Mermaid diagram in the review pages and the documentation with
# mermaid-cli, so a diagram qed generates (or a documented one) can never be
# broken for readers. Usage: scripts/check-diagrams.sh [MMDC]
# MMDC defaults to `npx -y @mermaid-js/mermaid-cli@11`; set PUPPETEER_CONFIG to
# a puppeteer JSON config (e.g. to use the system Chrome).
set -euo pipefail
cd "$(dirname "$0")/.."
mmdc=${1:-"npx -y @mermaid-js/mermaid-cli@11"}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
config=${PUPPETEER_CONFIG:-$out/puppeteer.json}
[ -f "$config" ] || echo '{"args":["--no-sandbox"]}' > "$config"
status=0
for page in model/review/*.md $(grep -rl '```mermaid' README.md docs --include=*.md | grep -v '^docs/book/' || true); do
  if $mmdc -q -p "$config" -i "$page" -o "$out/$(basename "$page")" > "$out/log" 2>&1; then
    echo "renders: $page"
  else
    echo "FAILS: $page"; grep -v '^    at ' "$out/log" | head -5
    status=1
  fi
done
exit $status
