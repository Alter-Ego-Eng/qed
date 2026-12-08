#!/usr/bin/env bash
# Materials of the review study (docs/study/protocol.md): for each task of
# docs/study/tasks.tsv, the request and the change in each of the three
# conditions, then one booklet per group of the Latin square.
#   T  a text diff of the model (what a Git review shows)
#   R  the qed review page without hazards (QED_HAZARDS=off)
#   H  the qed review page with hazards
# Usage: scripts/study-materials.sh OUT   (needs target/debug/qed)
set -euo pipefail
out=${1:?usage: study-materials.sh OUT}
qed=${QED:-target/debug/qed}
mkdir -p "$out"
ids=()
while IFS=$'\t' read -r id before after request; do
  [[ -z "$id" || "$id" == \#* ]] && continue
  ids+=("$id")
  d="$out/tasks/$id"
  mkdir -p "$d"
  printf '%s\n' "$request" >"$d/request.txt"
  { echo '```diff'; git diff --no-index --no-color -U3 "$before" "$after" | sed '1,4d' || true; echo '```'; } >"$d/T.md"
  QED_HAZARDS=off "$qed" diff "$before" "$after" >"$d/R.md"
  "$qed" diff "$before" "$after" >"$d/H.md"
done <docs/study/tasks.tsv
# Latin square: group g sees task pair p in condition (p + g) mod 3.
conds=(T R H)
for g in 0 1 2; do
  b="$out/group-$((g + 1)).md"
  echo "# Review study, group $((g + 1))" >"$b"
  for i in "${!ids[@]}"; do
    id=${ids[$i]}
    c=${conds[$(((i / 2 + g) % 3))]}
    {
      echo
      echo "## Task $id (condition $c)"
      echo
      echo "**Request:** $(cat "$out/tasks/$id/request.txt")"
      echo
      sed '/^<!-- @generated/d' "$out/tasks/$id/$c.md"
      echo
      echo "**Your verdict:** accept / reject. If reject: which element, and why?"
      echo "**Confidence (1-5):**"
    } >>"$b"
  done
done
echo "study materials in $out: tasks/<id>/{request.txt,T.md,R.md,H.md}, group-1..3.md"
