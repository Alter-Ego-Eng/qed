#!/usr/bin/env python3
"""No source file above 1000 lines (roadmap step 32e).

Large files are where parallel changes conflict and where readers, people
and LLMs alike, lose their way. Every tracked Rust, Lean, Python and shell
file outside `generated/` stays within LIMIT lines, except the files listed
in `scripts/file-sizes.allow` with their ceiling: a listed file may shrink,
never grow past its ceiling, and must leave the list once within the limit.
"""

import pathlib
import subprocess
import sys

LIMIT = 1000
ROOT = pathlib.Path(__file__).resolve().parent.parent
ALLOW = ROOT / "scripts" / "file-sizes.allow"
SUFFIXES = (".rs", ".lean", ".py", ".sh")


def allowed():
    out = {}
    for line in ALLOW.read_text().splitlines():
        line = line.split("#", 1)[0].strip()
        if line:
            path, ceiling = line.rsplit(None, 1)
            out[path] = int(ceiling)
    return out


def main():
    files = subprocess.run(
        ["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.split()
    allow = allowed()
    problems = []
    for f in files:
        if not f.endswith(SUFFIXES) or f.startswith("generated/"):
            continue
        n = len((ROOT / f).read_text(errors="replace").splitlines())
        ceiling = allow.pop(f, None)
        if ceiling is None and n > LIMIT:
            problems.append(f"{f}: {n} lines, more than {LIMIT}; split it by concern")
        elif ceiling is not None and n > ceiling:
            problems.append(f"{f}: {n} lines, above its ceiling of {ceiling}; split it")
        elif ceiling is not None and n <= LIMIT:
            problems.append(f"{f}: {n} lines, within {LIMIT}; remove it from {ALLOW.name}")
    problems += [f"{f}: listed in {ALLOW.name} but not tracked" for f in allow]
    for p in problems:
        print(p, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
