#!/usr/bin/env python3
"""The corpus of the translation benchmark (roadmap step 20e): open-source
files that keep a state machine in the idiom `qed translate` reads, chosen
before qed is run on any of them.

Selection, fixed here and recorded in the corpus:

1. GitHub code search with the queries below, first pages only (the API
   returns at most 1000 results per query; best match order).
2. Each file is fetched at the commit the search names, and kept only if a
   syntactic filter that knows nothing of qed's lifter finds the idiom:
   - Python: a class deriving from `Enum`, `IntEnum` or `StrEnum`, and an
     assignment `self.NAME = THATCLASS.MEMBER` in a method;
   - C: an enumeration (`enum ... {`) and a `switch` on a field reached
     through a pointer (`switch (p->state)`).
   Files over 64 KiB and test files (path containing `test`) are left out.
3. One file per repository (the first in path order), so that no project
   weighs more than another; and one copy of each content (forks and
   vendored copies share files): the copy in the development split if
   there is one (it has been seen), the first by repository otherwise.
4. Each file goes to the development split when the SHA-256 of
   `repository/path` ends in a digit below 3 (about 3 in 16), to the
   held-out split otherwise. Lifter rules may be tuned on the development
   split only; the held-out split is measured with the rules frozen.

The corpus lists repositories, paths and commits only: the code itself is
never committed (`scripts/translate-bench.py` fetches it into the
git-ignored `downloads/`).

usage: translate-corpus.py OUT.json [--pages N]   (needs `gh`, signed in)
       translate-corpus.py OUT.json --dedupe IN.json   (step 3 only, offline)
"""
import hashlib
import json
import re
import subprocess
import sys
import time

QUERIES = {
    "python": [
        '"self.state = State." "(Enum)" language:Python',
        '"self.state = " "class State(Enum)" language:Python',
        '"(IntEnum)" "self.state = " language:Python',
    ],
    "c": [
        '"switch (" "->state)" "typedef enum" language:C',
        '"switch (" "->state)" "enum" "case" language:C',
    ],
}

MAX_BYTES = 64 * 1024


def gh(*args, raw=False):
    cmd = ["gh", "api"]
    if raw:
        cmd += ["-H", "Accept: application/vnd.github.raw"]
    out = subprocess.run(cmd + list(args), capture_output=True, text=not raw)
    if out.returncode != 0:
        return None
    return out.stdout


def search(query, pages):
    found = []
    for page in range(1, pages + 1):
        time.sleep(7)  # code search: 10 requests a minute
        text = gh("-X", "GET", "search/code", "-f", f"q={query}", "-f", "per_page=100", "-f", f"page={page}")
        if text is None:
            break
        items = json.loads(text).get("items", [])
        for it in items:
            m = re.search(r"[?&]ref=([0-9a-f]{40})", it["url"])
            if m:
                found.append((it["repository"]["full_name"], it["path"], m.group(1)))
        if len(items) < 100:
            break
    return found


ENUM_PY = re.compile(r"^class\s+(\w+)\s*\(\s*(?:enum\.)?(?:Enum|IntEnum|StrEnum)\s*\)", re.M)
SWITCH_C = re.compile(r"switch\s*\(\s*\w+\s*->\s*\w+\s*\)")
ENUM_C = re.compile(r"\benum\b[^;{]*\{")


def idiom(lang, text):
    if lang == "python":
        for name in ENUM_PY.findall(text):
            if re.search(rf"self\.\w+\s*=\s*{re.escape(name)}\.\w+", text):
                return True
        return False
    return bool(SWITCH_C.search(text) and ENUM_C.search(text))


def split(repo, path):
    digit = hashlib.sha256(f"{repo}/{path}".encode()).hexdigest()[-1]
    return "dev" if digit in "012" else "test"


def dedupe(files):
    """One copy of each content (step 3)."""
    best = {}
    for c in sorted(files, key=lambda c: (c["split"] != "dev", c["repository"], c["path"])):
        best.setdefault(c["sha256"], c)
    return sorted(best.values(), key=lambda c: (c["language"], c["repository"], c["path"]))


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    if "--dedupe" in sys.argv:
        with open(sys.argv[sys.argv.index("--dedupe") + 1]) as f:
            doc = json.load(f)
        before = len(doc["files"])
        doc["files"] = dedupe(doc["files"])
        print(f"{before} files, {len(doc['files'])} distinct", file=sys.stderr)
        with open(out, "w") as f:
            json.dump(doc, f, indent=2, sort_keys=True)
            f.write("\n")
        return
    pages = int(sys.argv[sys.argv.index("--pages") + 1]) if "--pages" in sys.argv else 3
    corpus = []
    for lang, queries in QUERIES.items():
        hits = {}
        for q in queries:
            for repo, path, ref in search(q, pages):
                hits.setdefault((repo, path), ref)
        print(f"{lang}: {len(hits)} files found", file=sys.stderr)
        chosen = {}
        for (repo, path), ref in sorted(hits.items()):
            if repo in chosen or "test" in path.lower():
                continue
            text = gh(f"repos/{repo}/contents/{path}?ref={ref}", raw=True)
            if text is None or len(text) > MAX_BYTES:
                continue
            text = text.decode("utf-8", "replace")
            if idiom(lang, text):
                chosen[repo] = {
                    "language": lang,
                    "repository": repo,
                    "path": path,
                    "commit": ref,
                    "sha256": hashlib.sha256(text.encode()).hexdigest(),
                    "split": split(repo, path),
                }
        print(f"{lang}: {len(chosen)} files in the idiom, one per repository", file=sys.stderr)
        corpus.extend(chosen.values())
    corpus = dedupe(corpus)
    doc = {
        "selected": time.strftime("%Y-%m-%d"),
        "queries": QUERIES,
        "pages": pages,
        "files": corpus,
    }
    with open(out, "w") as f:
        json.dump(doc, f, indent=2, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
