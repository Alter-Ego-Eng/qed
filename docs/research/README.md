# Research and references

Our own notes and the bibliography behind qed's design. **No downloaded papers
are committed** (copyright and repository size): keep local copies under any
`downloads/` folder, which git ignores, and link to open-access versions instead.

- [LLMs, grammars and model-driven generation](llm-model-driven-generation.md):
  annotated bibliography (about 80 open-access papers, 2020–2026) and design
  implications for qed.
- Topic notes:
  - [grammar-constrained decoding](notes/grammar_constrained_decoding.md)
  - [LLMs in model-driven engineering and controlled natural languages](notes/llm_mde_and_cnl.md)
  - [verifier feedback loops](notes/verifier_feedback_loops.md)
  - [model plus generator versus direct code](notes/model_plus_generator_vs_direct.md)
  - [other engineering domains](notes/multi_domain_engineering.md)

## Standards and languages

| Name | Use in qed |
| --- | --- |
| [NRL, Natural Rule Language](https://nrl.sourceforge.net/) | Vocabulary of the rule language |
| [OMG Alf 1.1](https://www.omg.org/spec/ALF/1.1/) and fUML | Semantic reference for the action language; planned export |
| OMG UML 2.5, MARTE | Profiles as the extension mechanism for domains |
| [Lean 4](https://lean-lang.org/) | Verification gate and proofs |
| [JSON Schema 2020-12](https://json-schema.org/) | Published IR schema |
