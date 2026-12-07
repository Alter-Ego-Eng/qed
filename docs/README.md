# Introduction

qed turns readable, verified models into engineering artifacts.

1. **Write or change a model.** A person or an LLM writes a model in `.tuml`, a
   controlled natural language (plain sentences with exactly one meaning each).
2. **Verify.** A Lean 4 gate checks the model and reports every problem at once,
   each with the element, the rule broken and a fix hint.
3. **Review.** Diagrams and a before/after diff show what changed.
4. **Generate.** Deterministic Rust generators (cartridges) produce the artifacts
   for a target profile such as `local` or `cloud`.

The LLM never edits generated output; it only proposes model changes.

Pages marked **(planned)** describe parts that are designed but not built yet.
Each page states which commands work today.

## Where things live

| You want to change | Edit | Never edit |
| --- | --- | --- |
| A domain model | `model/domain/*.tuml` (by patch, or by hand followed by `qed fmt`) | `generated/<profile>/` |
| qed's own IR | `model/self/qed.tuml` | `generated/self/` |
| A verification rule | `lean/Qed/{Spec,Check,Sound}/` | |
| A target stack | `crates/cartridges/<lang>-<stack>/` | |
| Non-functional policy | `profiles/*.toml`, `crates/mda` | |
