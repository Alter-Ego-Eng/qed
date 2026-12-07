#!/usr/bin/env python3
"""A stand-in for an LLM behind `qed change --command`: it reads the JSON
request on standard input and answers with the recorded patch of that round
from the session directory given as argument, wrapped the way unconstrained
models often answer (prose and a Markdown fence), so the harness must extract
the patch. It also checks that the request carries the history and prompt.
Usage: qed change MODEL --command 'scripts/replay-llm.py SESSION_DIR' ..."""
import json, sys

session = sys.argv[1]
request = json.load(sys.stdin)
n = request["round"]
assert len(request["history"]) == n - 1, request["history"]
assert len(request["messages"]) == 2 * n - 1, len(request["messages"])
assert "patch =" in request["system"]
if n > 1:
    assert request["feedback"] and request["history"][-1]["feedback"] == request["feedback"]
patch = open(f"{session}/round-{n}.tpatch").read()
print(f"Here is the patch for round {n}:\n\n```tpatch\n{patch}```\n\nIt changes only what was asked.")
