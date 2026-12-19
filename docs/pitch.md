# qed in slides

A presentation of qed for a technical audience: what it is, its
architecture, measured figures, the main commands, one change followed
through every level (the sentences, a patch, the diagram, a Lean rule, the
generated code), and a comparison with agentic workflows.

**[Open the slides](pitch/index.html)**, readable on a phone (a column of
cards) and on a wide screen (one slide at a time: arrow keys, space or a
swipe), or **[as a PDF](pitch/qed-pitch.pdf)**.

The HTML deck (`docs/pitch/index.html`, one file without external
resources) and the PDF, built from
[`docs/pitch/qed-pitch.tex`](https://github.com/Alter-Ego-Eng/qedra/blob/main/docs/pitch/qed-pitch.tex)
(LaTeX Beamer) on every push to `main`, are published with this site.
`scripts/check-pitch.py` checks in CI that both have the same slides, in
the same order. To build the PDF yourself:

```sh
lualatex -output-directory=/tmp/pitch docs/pitch/qed-pitch.tex   # twice, for the page numbers
```

It needs TeX Live with LuaLaTeX and the Metropolis theme
(`texlive-luatex texlive-latex-extra texlive-pictures`) and the Noto Sans and
DejaVu Sans Mono fonts.
