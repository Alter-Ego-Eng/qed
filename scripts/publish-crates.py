#!/usr/bin/env python3
"""Publish the workspace's crates to crates.io, one by one, and resumably.

Run by `.github/workflows/crates.yml` on a tag, after
`scripts/vendor-crates.py`. Crates go in dependency order; a crate whose
version is already on crates.io is skipped, so a run that stopped (a rate
limit, a network error) is finished by running it again. crates.io limits
how many *new* crates an account publishes in a short time; when it answers
"try again after <time>", the script waits until then and goes on.

    scripts/publish-crates.py [--dry-run]

Needs CARGO_REGISTRY_TOKEN in the environment (not for --dry-run).
"""

import datetime
import email.utils
import json
import re
import subprocess
import sys
import time
import urllib.request

AGENT = "qedra-publish (https://github.com/Alter-Ego-Eng/qedra)"
SKIP = {"qedra-bench"}


def metadata():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)["packages"]


def order(packages):
    """The packages to publish, each after the workspace packages it needs
    (dev-dependencies excluded: cargo leaves them out of the package)."""
    mine = {p["name"]: p for p in packages if p["name"] not in SKIP}
    done, out = set(), []

    def visit(name, path=()):
        if name in done:
            return
        if name in path:
            sys.exit(f"a cycle of dependencies through {name}")
        for d in mine[name]["dependencies"]:
            if d["name"] in mine and d.get("kind") != "dev":
                visit(d["name"], path + (name,))
        done.add(name)
        out.append(mine[name])

    for name in sorted(mine):
        visit(name)
    return out


def published(name, version):
    req = urllib.request.Request(
        f"https://crates.io/api/v1/crates/{name}/{version}",
        headers={"User-Agent": AGENT},
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status == 200
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return False
        raise


def wait_until(text):
    """The time in crates.io's "try again after <time>", if any."""
    m = re.search(r"try again after ([^.]+GMT)", text)
    if not m:
        return None
    return email.utils.parsedate_to_datetime(m.group(1))


def main():
    dry = "--dry-run" in sys.argv[1:]
    for p in order(metadata()):
        name, version = p["name"], p["version"]
        if published(name, version):
            print(f"{name} {version}: already on crates.io", flush=True)
            continue
        while True:
            cmd = ["cargo", "publish", "-p", name, "--locked", "--allow-dirty", "--no-verify"]
            if dry:
                cmd.append("--dry-run")
            print(f"{name} {version}: publishing", flush=True)
            r = subprocess.run(cmd, capture_output=True, text=True)
            if not dry:
                sys.stderr.write(r.stderr)
            if r.returncode == 0:
                break
            if dry and "no matching package named" in r.stderr:
                # A dry run publishes nothing, so a crate that needs one
                # it would have published cannot be packaged yet.
                print(f"{name}: would follow its dependencies", flush=True)
                break
            until = wait_until(r.stderr)
            if until is None:
                sys.exit(f"{name}: cargo publish failed")
            now = datetime.datetime.now(datetime.timezone.utc)
            pause = max(0, (until - now).total_seconds()) + 10
            print(f"{name}: rate limited, waiting {int(pause)} s", flush=True)
            time.sleep(pause)
    print("every crate is on crates.io")


if __name__ == "__main__":
    main()
