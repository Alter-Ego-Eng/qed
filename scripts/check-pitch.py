#!/usr/bin/env python3
"""Check that the HTML deck (docs/pitch/index.html) follows the Beamer deck.

- the HTML parses;
- it has one <h1> (the title slide) and its <h2> titles, in order, equal the
  frame titles of docs/pitch/qed-pitch.tex with the LaTeX markup removed.

Exit 1 with a message on any mismatch.
"""
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEX = ROOT / "docs/pitch/qed-pitch.tex"
HTML = ROOT / "docs/pitch/index.html"


def braced(text, start):
    """The contents of the {...} group opening at text[start]."""
    assert text[start] == "{"
    depth = 0
    for i in range(start, len(text)):
        if text[i] == "{" and text[i - 1] != "\\":
            depth += 1
        elif text[i] == "}" and text[i - 1] != "\\":
            depth -= 1
            if depth == 0:
                return text[start + 1 : i]
    raise ValueError("unbalanced braces")


def plain(latex):
    """A frame title as plain text."""
    s = latex
    s = re.sub(r"\\(?:texttt|textbf|emph|textit|alert)\{([^{}]*)\}", r"\1", s)
    s = s.replace("\\_", "_").replace("\\&", "&").replace("\\%", "%")
    s = s.replace("``", "\u201c").replace("''", "\u201d").replace("--", "\u2013")
    s = re.sub(r"\\[a-zA-Z]+\s*", "", s).replace("{", "").replace("}", "")
    return " ".join(s.split())


def tex_titles(text):
    text = re.sub(r"(?m)(?<!\\)%.*$", "", text)
    titles = []
    for m in re.finditer(r"\\begin\{frame\}(\[[^\]]*\])?", text):
        pos = m.end()
        while pos < len(text) and text[pos] in " \t":
            pos += 1
        if pos < len(text) and text[pos] == "{":
            titles.append(plain(braced(text, pos)))
        else:
            titles.append(None)  # no frame title: the title slide
    return titles


class Headings(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack = []
        self.h1 = []
        self.h2 = []
        self.current = None
        self.sections = 0

    def handle_starttag(self, tag, attrs):
        if tag == "section":
            self.sections += 1
        if tag in ("h1", "h2"):
            self.current = (tag, [])

    def handle_endtag(self, tag):
        if self.current and tag == self.current[0]:
            text = " ".join("".join(self.current[1]).split())
            (self.h1 if tag == "h1" else self.h2).append(text)
            self.current = None

    def handle_data(self, data):
        if self.current:
            self.current[1].append(data)


def main():
    errors = []
    titles = tex_titles(TEX.read_text(encoding="utf-8"))
    expected = [t for t in titles if t is not None]
    parser = Headings()
    try:
        parser.feed(HTML.read_text(encoding="utf-8"))
        parser.close()
    except Exception as e:  # html.parser is lenient; report anything it raises
        errors.append(f"{HTML}: does not parse: {e}")
    if len(parser.h1) != 1:
        errors.append(f"{HTML}: expected one <h1> (the title slide), found {len(parser.h1)}")
    if parser.sections != len(titles):
        errors.append(
            f"{HTML}: {parser.sections} <section> elements, but the deck has {len(titles)} frames"
        )
    for i, (want, got) in enumerate(zip(expected, parser.h2), start=1):
        if want != got:
            errors.append(f"slide title {i}: the .tex has {want!r}, the HTML has {got!r}")
    if len(expected) != len(parser.h2):
        errors.append(
            f"{len(expected)} frame titles in {TEX.name}, {len(parser.h2)} <h2> in {HTML.name}"
        )
    if errors:
        print("check-pitch: the HTML deck does not follow the Beamer deck:", file=sys.stderr)
        for e in errors:
            print("  " + e, file=sys.stderr)
        return 1
    print(f"check-pitch: {len(expected)} slide titles agree")
    return 0


if __name__ == "__main__":
    sys.exit(main())
