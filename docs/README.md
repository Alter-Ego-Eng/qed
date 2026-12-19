# Introduction

Qedra, qed for short and the name of its command, turns readable, verified models into engineering artifacts, and reads
existing code back into models.

1. **Write or change a model.** A person or an LLM writes a model in `.tuml`, a
   controlled natural language (plain sentences with exactly one meaning each).
   Changes are patches in the same language.
2. **Verify.** A Lean 4 gate checks the model and reports every problem at once,
   each with the element, the rule broken and a fix hint.
3. **Review.** Sentences and before/after diagrams show what changed, and
   which generated files it affects.
4. **Transform and generate.** Transformations lower the model to a
   platform model for a profile (`local`, `cloud`, `embedded`, `hardware`,
   `wasm`), and deterministic Rust generators (cartridges) produce the
   artifacts.
5. **Check the code.** Tests derived from the model run on the generated or
   hand-written code (`qed conform`).
6. **Read code back.** Edits of generated code are lifted into patches; a
   hand-written state machine in C or Python is translated into a model
   (`qed translate`); a whole project is mapped for agents (`qed lift`).

The LLM never edits generated output; it only proposes model changes. qed
works the same without an LLM: every step is a command. See [How qed
works](overview.md) for the loops and diagrams, and the [benchmarks at a
glance](benchmarks/summary.md) for measured results.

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
