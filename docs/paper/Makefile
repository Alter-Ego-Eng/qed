# Build the qed paper with pdflatex + bibtex (via latexmk). Output is not committed.
qed.pdf: qed.tex references.bib
	latexmk -pdf -interaction=nonstopmode -halt-on-error qed.tex

clean:
	latexmk -C

.PHONY: clean
