# qed in slides

A presentation of qed for a technical audience: what it is, its
architecture, measured figures, the main commands, one change followed
through every level (the sentences, a patch, the diagram, a Lean rule, the
generated code), and a comparison with agentic workflows.

**[Open the slides (PDF)](pitch/qed-pitch.pdf)**

The deck is built from [`docs/pitch/qed-pitch.tex`](https://github.com/Alter-Ego-Eng/qed/blob/main/docs/pitch/qed-pitch.tex)
(LaTeX Beamer) on every push to `main` and published with this site, so it is
always the current version. To build it yourself:

```sh
lualatex -output-directory=/tmp/pitch docs/pitch/qed-pitch.tex   # twice, for the page numbers
```

It needs TeX Live with LuaLaTeX and the Metropolis theme
(`texlive-luatex texlive-latex-extra texlive-pictures`) and the Noto Sans and
DejaVu Sans Mono fonts.
