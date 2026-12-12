#!/usr/bin/env python3
"""The translation benchmark (roadmap step 20e): `qed translate` on the
open-source files of `bench/translate/corpus.json` (chosen by
`scripts/translate-corpus.py` before qed ran on them).

For each file of a split: fetch it at its commit (C: with the local headers
it includes) into the git-ignored `downloads/translate/`, check its SHA-256,
run `qed translate`, and sort the outcome:

- `accepted`: the source, the model, the generated C and the generated
  Rust agree on every test;
- `differs`: lifted and gated, but a conformance run differs or could not
  run (which side, and why, is recorded);
- `unrunnable`: lifted and gated, but the source cannot be imported where
  the benchmark runs (a module it imports is not installed, or is a sibling
  in its repository, which is not fetched);
- `gate`: lifted, but the gate refuses the model;
- `refused`: the lifter refuses the file, with the reason sorted into the
  categories below (the first that matches the message).

Recorded for lifted files: states, transitions, assumptions, choices and
the conformance lines. The results go to OUT.json; a summary is printed.

`--lift-only` lifts and gates only (outcome `gated` instead of the
conformance outcomes): nothing downloaded is executed, so it is safe to run
outside a sandbox. Without it, conformance imports the Python and compiles
and runs the C of the corpus: run it only in a disposable sandbox (an
ephemeral CI runner), never on a workstation.

`--fetch-only` fetches the files into `downloads/translate/` and stops
(to measure on a machine without `gh`).

usage: translate-bench.py --split dev|test|all OUT.json [--qed PATH] [--jobs N] [--lift-only]
       translate-bench.py --split dev|test|all --fetch-only
       (needs gh, the Lean gate built; without --lift-only also gcc, python3, rustc)
"""
import concurrent.futures
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

LIFT_ONLY = "--lift-only" in sys.argv
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CORPUS = os.path.join(ROOT, "bench/translate/corpus.json")
CACHE = os.path.join(ROOT, "downloads/translate")

# Why a file is refused, by the lifter's message. Order matters: first match.
CATEGORIES = [
    ("no object in the idiom", r"no class sets a field to a member of an Enum|no structure has a field of an enumeration type|no function starts an object"),
    ("reserved word in a name", r"is reserved in models"),
    ("name a model cannot use", r"gives no name a model can use|has no name a model can use|gives no state name"),
    ("__init__ with parameters", r"__init__ takes parameters"),
    ("starting values not constant", r"sets a field to something other than a constant|does more than set fields to constants|sets the state to something other than"),
    ("field set outside __init__", r"is set outside __init__|is read but never set in __init__"),
    ("call", r"a call\b|a call to"),
    ("local variable", r"local variable"),
    ("loop or other statement", r"`(for|while|try|with|del|global|nonlocal|lambda|yield|await|async|def|class|import|from)` in a method|break` or `continue|loops, `goto`"),
    ("text", r"text: not lifted|string or character literal"),
    ("floating point", r"floating-point"),
    ("None (absent values)", r"with None|None"),
    ("collections, indexing, attributes", r"an index|attribute of a value|a tuple|`in` something other|bitwise|division|a power"),
    ("type not lifted", r"has the type|is annotated|is a second enumeration|is a pointer|signed bits|returns \w+: only"),
    ("no type evidence", r"nothing in the code shows the type"),
    ("range one-sided or unknown", r"is compared (only with|with no number)|no value in the code bounds"),
    ("state read otherwise", r"the state is (read|tested)|state compared with something"),
    ("outcomes mixed", r"some event functions return bool and others void|return value other than true or false"),
    ("changes then refuses", r"changes the object(,| and) (then raises|returns false)"),
    ("conditional effects", r"do different things"),
    ("dispatch not read", r"is not a switch on the state|switch inside a case|falls through|statements after the switch"),
    ("parameter forms", r"default value|variable or marked parameters|takes no self|has the name of a field"),
    ("syntax not read", r"expected|not read|indentation|does not end|indented block|statement in the body"),
]


def gh_raw(repo, path, ref):
    out = subprocess.run(
        ["gh", "api", "-H", "Accept: application/vnd.github.raw", f"repos/{repo}/contents/{path}?ref={ref}"],
        capture_output=True,
    )
    return out.stdout if out.returncode == 0 else None


def fetch(f):
    """The local directory holding the file (and its local headers)."""
    d = os.path.join(CACHE, f["repository"].replace("/", "__"), f["commit"][:12])
    target = os.path.join(d, os.path.basename(f["path"]))
    if not os.path.exists(target):
        data = gh_raw(f["repository"], f["path"], f["commit"])
        if data is None:
            return None, "not fetched"
        os.makedirs(d, exist_ok=True)
        with open(target, "wb") as h:
            h.write(data)
        if f["language"] == "c":
            folder = os.path.dirname(f["path"])
            for inc in re.findall(rb'#\s*include\s*"([^"]+)"', data):
                inc = inc.decode()
                if "/" in inc or os.path.exists(os.path.join(d, inc)):
                    continue
                h_data = gh_raw(f["repository"], f"{folder}/{inc}".lstrip("/"), f["commit"])
                if h_data is not None:
                    with open(os.path.join(d, inc), "wb") as h:
                        h.write(h_data)
    with open(target, "rb") as h:
        text = h.read().decode("utf-8", "replace")
    if hashlib.sha256(text.encode()).hexdigest() != f["sha256"]:
        return None, "changed since selection"
    return target, None


def category(message):
    # Sorted by the first reason; the events also set aside come after it.
    message = message.split(" (also set aside: ")[0]
    for name, pattern in CATEGORIES:
        if re.search(pattern, message):
            return name
    return "other"


def run(f, qed):
    entry = {k: f[k] for k in ("language", "repository", "path", "commit", "split")}
    target, problem = fetch(f)
    if target is None:
        entry.update(outcome="unavailable", reason=problem)
        return entry
    with tempfile.TemporaryDirectory() as out:
        env = dict(os.environ, QED_CHECK=os.path.join(ROOT, "lean/.lake/build/bin/qed-check"))
        try:
            p = subprocess.run(
                [qed, "translate", target, "--out", out] + (["--lift-only"] if LIFT_ONLY else []),
                capture_output=True, text=True, timeout=600, env=env, cwd=ROOT,
            )
        except subprocess.TimeoutExpired:
            entry.update(outcome="differs", reason="timeout")
            return entry
        text = p.stdout + p.stderr
        lifted = "lifted " in p.stdout
        if not lifted:
            msg = next((l for l in text.splitlines() if l.startswith("qed: ")), text.strip()[:300])
            msg = re.sub(r"^qed: [^:]*:\d+: ", "", msg)
            entry.update(outcome="refused", category=category(msg), reason=msg[:2000])
            return entry
        model = next((os.path.join(out, x) for x in os.listdir(out) if x.endswith(".tuml")), None)
        binding = next((os.path.join(out, x) for x in os.listdir(out) if x.endswith(".binding.json")), None)
        if model:
            m = open(model).read()
            states = re.search(r"- states: (.*)", m)
            entry["states"] = len(states.group(1).split(",")) if states else 0
            entry["transitions"] = len(re.findall(r"^  - on ", m, re.M))
        if binding:
            b = json.load(open(binding))
            entry["assumptions"] = len(b["assumptions"])
            entry["attributes"] = len(b["attributes"])
            entry["events"] = len(b["events"])
        sides = {}
        for side in ("source Python", "source C", "generated C", "generated Rust"):
            m = re.search(rf"^{side}: (.*)$", p.stdout, re.M)
            if m:
                sides[side.split()[0] if side.startswith("source") else side.split()[1]] = m.group(1)
        entry["conformance"] = sides
        if p.returncode == 0 and LIFT_ONLY:
            entry["outcome"] = "gated"
        elif p.returncode == 0:
            entry["outcome"] = "accepted"
        elif "does not pass the gate" in text:
            rules = sorted(set(re.findall(r"error\[([A-Za-z]+\.[A-Za-z]+)\]", p.stdout + p.stderr)))
            entry.update(outcome="gate", rules=rules)
        elif re.search(r"No module named|ImportError", sides.get("source", "")):
            entry["outcome"] = "unrunnable"
            entry["reason"] = sides["source"][-200:]
        else:
            entry["outcome"] = "differs"
            bad = {k: v for k, v in sides.items() if "agrees" not in v}
            entry["reason"] = "; ".join(f"{k}: {v[:200]}" for k, v in bad.items()) or text.strip()[-300:]
        return entry


def main():
    args = sys.argv[1:]
    if "--split" not in args or len(args) < 3:
        sys.exit(__doc__)
    which = args[args.index("--split") + 1]
    if "--fetch-only" in args:
        corpus = json.load(open(CORPUS))
        files = [f for f in corpus["files"] if which == "all" or f["split"] == which]
        missing = [f["repository"] for f in files if fetch(f)[0] is None]
        print(f"{len(files) - len(missing)} of {len(files)} files fetched", file=sys.stderr)
        return
    out = [a for i, a in enumerate(args) if not a.startswith("--") and args[i - 1] not in ("--split", "--qed", "--jobs")][-1]
    qed = args[args.index("--qed") + 1] if "--qed" in args else os.path.join(ROOT, "target/debug/qed")
    jobs = int(args[args.index("--jobs") + 1]) if "--jobs" in args else 2
    corpus = json.load(open(CORPUS))
    files = [f for f in corpus["files"] if which == "all" or f["split"] == which]
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
        results = list(ex.map(lambda f: run(f, qed), files))
    summary = {}
    for r in results:
        key = r["language"]
        s = summary.setdefault(key, {"files": 0, "outcomes": {}, "refusals": {}})
        s["files"] += 1
        s["outcomes"][r["outcome"]] = s["outcomes"].get(r["outcome"], 0) + 1
        if r["outcome"] == "refused":
            s["refusals"][r["category"]] = s["refusals"].get(r["category"], 0) + 1
    doc = {"split": which, "corpus_selected": corpus["selected"], "summary": summary, "files": results}
    with open(out, "w") as h:
        json.dump(doc, h, indent=2, sort_keys=True)
        h.write("\n")
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
