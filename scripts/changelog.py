#!/usr/bin/env python3
"""Changelog fragments (roadmap step 32f).

Each change adds one file, `changes/unreleased/<section>/<date>-<slug>.md`,
with `<section>` one of `added`, `changed`, `fixed`, `removed`, `security`
or `deprecated` (Keep a Changelog), and the text of one list item (its first
line may start with `- `). Branches then never edit the same lines of
`CHANGELOG.md`; the fragments are joined at release.

  scripts/changelog.py --check            fragments are well formed
  scripts/changelog.py --print            the [Unreleased] section, joined
  scripts/changelog.py --release VERSION  write it into CHANGELOG.md under
                                          VERSION (today's date) and delete
                                          the fragments
"""

import datetime
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FRAGMENTS = ROOT / "changes" / "unreleased"
CHANGELOG = ROOT / "CHANGELOG.md"
SECTIONS = ["added", "changed", "deprecated", "removed", "fixed", "security"]
NAME = re.compile(r"^\d{4}-\d{2}-\d{2}-[a-z0-9]+(-[a-z0-9]+)*\.md$")


def fragments():
    """(section, path) of every fragment, sections in Keep a Changelog
    order, fragments by name (so by date)."""
    found, problems = [], []
    if FRAGMENTS.exists():
        for entry in sorted(FRAGMENTS.iterdir()):
            if entry.name == "README.md":
                continue
            if not entry.is_dir() or entry.name not in SECTIONS:
                problems.append(f"{entry}: not one of {', '.join(SECTIONS)}")
                continue
            for f in sorted(entry.iterdir()):
                if not NAME.match(f.name):
                    problems.append(f"{f}: name is not DATE-slug.md")
                elif not f.read_text().strip():
                    problems.append(f"{f}: empty")
                else:
                    found.append((entry.name, f))
    found.sort(key=lambda p: (SECTIONS.index(p[0]), p[1].name))
    return found, problems


def item(path):
    """The fragment as one Markdown list item, continuation lines indented."""
    lines = path.read_text().strip().splitlines()
    first = lines[0][2:] if lines[0].startswith("- ") else lines[0]
    rest = [("  " + l.strip()) if l.strip() else "" for l in lines[1:]]
    return "\n".join([f"- {first}"] + rest)


def joined():
    """Each section's items, by section."""
    found, _ = fragments()
    out = {}
    for section, path in found:
        out.setdefault(section, []).append(item(path))
    return out


def unreleased(text):
    """The span of the [Unreleased] section's body in CHANGELOG.md."""
    start = text.index("## [Unreleased]")
    body = text.index("\n", start) + 1
    end = text.find("\n## [", body)
    return body, (len(text) if end < 0 else end + 1)


def split(body):
    """The text before the first `###` heading, and the `###` blocks as
    written (a section title may occur more than once)."""
    blocks = re.split(r"(?m)^(?=### )", body)
    return blocks[0], [b.rstrip("\n") for b in blocks[1:]]


def merged(blocks, items):
    """The written blocks with the fragments' items appended to the first
    block of their section, or to a new block at the end."""
    blocks = list(blocks)
    titles = [b.splitlines()[0][4:].strip().lower() for b in blocks]
    for section in SECTIONS:
        if section not in items:
            continue
        text = "\n".join(items[section])
        if section in titles:
            i = titles.index(section)
            blocks[i] = blocks[i] + "\n" + text
        else:
            blocks.append(f"### {section.capitalize()}\n" + text)
            titles.append(section)
    return "\n\n".join(blocks) + "\n\n"


def main(args):
    found, problems = fragments()
    if args == ["--check"]:
        for p in problems:
            print(p, file=sys.stderr)
        return 1 if problems else 0
    if problems:
        for p in problems:
            print(p, file=sys.stderr)
        return 1
    text = CHANGELOG.read_text()
    body, end = unreleased(text)
    head, blocks = split(text[body:end])
    section = merged(blocks, joined())
    if args == ["--print"]:
        print("## [Unreleased]\n" + head + section, end="")
        return 0
    if len(args) == 2 and args[0] == "--release":
        version, today = args[1], datetime.date.today().isoformat()
        text = (
            text[:body]
            + head
            + f"## [{version}] - {today}\n\n"
            + section
            + text[end:]
        )
        CHANGELOG.write_text(text)
        for _, path in found:
            path.unlink()
        print(f"CHANGELOG.md: {version}, {len(found)} fragments joined")
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
