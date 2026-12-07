# Paper notes

The paper draft is [`qed.tex`](qed.tex), with bibliography
[`references.bib`](references.bib). Build it with `make` in `docs/paper`
(pdflatex + bibtex through latexmk). The PDF is not committed. It goes to arXiv
once qed has good scores on known benchmarks.

Working notes for the paper on qed. Add to them as the work goes on; record
decisions with their date and reason.

## Working title

qed: verified models as the interface between LLMs and engineering artifacts.

## Claims to support (each needs evidence)

1. LLMs produce correct artifacts more reliably and more cheaply by editing a
   compact, grammar-constrained, verified model than by writing the artifacts
   directly. Benchmarks: correctness, tokens, round trips.
2. Returning all verifier diagnostics at once, structured with fix hints,
   reduces round trips. No published ablation exists, so this is a contribution.
3. A controlled natural language keeps models readable by non-developers without
   losing determinism. A user study is needed.
4. Deterministic generation plus self-hosting yields reproducible artifacts and a
   trustworthy toolchain. Fixed-point evidence.
5. One mechanism (profile + Lean rules + cartridge) carries over to other
   engineering domains. Case studies.

## Related work

See [the bibliography](../research/llm-model-driven-generation.md). Gaps it found
that qed can fill:
- proof-assistant gating of LLM-edited engineering models
- an all-errors versus first-error ablation
- the token ratio of a model to its generated code
- patching versus regenerating a model
- an LLM-era comprehension study of a controlled natural language

## Decision log

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-07 | Rust parses `.tuml`; Lean receives IR JSON | One grammar; Lean focuses on semantics |
| 2026-12-07 | Proofs from day one; no Mathlib | Trust; build time |
| 2026-12-07 | Self-hosting from day one (seed, then fixed point) | Trust in the toolchain; dogfooding |
| 2026-12-07 | Controlled natural language for models, NRL-inspired, one canonical spelling | Readability for non-developers; determinism |
| 2026-12-07 | No mixing of `and`/`or` without parentheses | Unambiguous for humans |
| 2026-12-07 | Externally tagged unions in the IR JSON | Matches Lean's derived instances; no custom code |
| 2026-12-07 | Cartridges as Rust crates in an explicit registry | Determinism; auditability |
| 2026-12-07 | Any engineering domain through profile packs | Product scope |
| 2026-12-07 | S1 fixed point reached: the generated IR regenerates itself byte for byte | Self-hosting evidence |
| 2026-12-07 | Name: `qed` is taken on crates.io (compile-time assertions); proposed package `qed-cli`, binary `qed`, libraries `qed-*` | Availability |

## Experiments to run

- token counts: the `.tuml` model versus the generated code, per cartridge
- syntax errors with and without constrained decoding (open-weights and hosted)
- round trips: all diagnostics versus first only; with and without hints
- patch versus full regeneration on change tasks
- non-developer reading study: answer questions from the `.tuml` model and diagrams
