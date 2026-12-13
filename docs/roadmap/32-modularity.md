# Modularity (step 32)

Asked by the maintainer on 2026-12-13: qed must scale with complexity and
let several teams and agents work at once, with no large file that takes it
all. Audit of 2026-12-13:

Already modular: one crate per cartridge behind the `Cartridge` trait and an
explicit registry; the self metamodel in ten models (`qed.tuml`,
`psm.tuml`, `diagnostics.tuml`, …), each generating its own Rust module and
Lean file; the Lean gate in one file per pass (`Qed/Gate/*.lean`); the
harness in one module per command family; domain models one per file.

Monoliths and hot spots:

- `model/self/qed.tuml` (570 lines) holds the whole IR: structure,
  expressions, state machines, operations, queries, requirements. Its
  generated `ir.rs`, `IR.lean` and the published `ir.v1.schema.json` (1758
  lines) are single files too.
- `uses` between models is recorded but imports nothing: a model cannot
  use the classes of another, so large domains end in one file.
- An expression kind is spread over about twenty files (parser, resolver,
  printer, grammar export, EBNF, OCL, simulator, procedures, every Lean
  pass): step 31a's `Distinct` touched 25. Every feature touches the same
  match statements, so parallel work conflicts.
- Large Rust files: `tuml/syntax.rs` and `tuml/resolve.rs` (about 2500 lines
  each), `translate/src/lib.rs`, `translate/src/python.rs`, the
  `c-embedded` and `rust-no-std` cartridges (about 2000 each), `grammar.rs`,
  `harness/src/main.rs`; in Lean, `Gate/Ranges.lean` (1300).
- Shared documents every change edits: `CHANGELOG.md` and
  `docs/roadmap.md`.
- Housekeeping: a misplaced copy of `swe-ceiling-r1.json` under
  `docs/benchmarks/results/docs/` (removed).

Plan, each part with the same fixed point and byte-for-byte checks:

- 32a. Models that import models: `uses Catalog` brings the classes and
  enumerations of `Catalog` into scope, by qualified name when two models
  name a type alike; the gate checks the import graph is acyclic and every
  used model passes on its own. A project file lists the models.
  Done (2026-12-13), with two changes: a name declared by two models is an
  error rather than qualified, and cycles are allowed (read together, the
  assembly gate warns) because packages of one metamodel refer back by
  reference; generated code imports only what is held by value. The
  maintainer prefers no cycles (2026-12-13): a model names a class of
  another by a forward declaration (`An Attribute is defined in Qed.`),
  only by reference, so the metamodel's packages form no cycle. Left: a
  patch operation that moves declarations between models.
- 32b. (Started 2026-12-13: `expressions.tuml` holds the 30 declarations
  of expressions, with forward declarations of `Attribute`, `Derived` and
  `EnumLiteral`; `ir.rs` and `IR.lean` re-export it, so no code changed.
  Then `types.tuml` and `machines.tuml`, moved by `Move … to M.` patches,
  the operation that moves declarations between models.)
  The metamodel in packages: `qed.tuml` split into `structure`,
  `expressions`, `machines`, `operations`, `queries` and `requirements`
  (references between them are identifiers, so the imports form a DAG, as
  Lean needs); the self cartridge writes one Rust module and one Lean file
  per package, with `use`/`import` from `uses`.
- 32c. Schemas in modules: one JSON Schema per package
  (`docs/reference/ir/expressions.v1.schema.json`, …) joined by `$ref`
  across files, and a root `ir.v1.schema.json` of a few lines; same for the
  platform model.
  Done (2026-12-13): `qed schema --dir docs/reference [--check]`; each
  file defines what its package declares (`DECLARED`, generated), with ids
  that mirror the paths. The platform model, target models and bounded
  views are one package each, so one file each until they are split.
- 32d. Expression kinds as plug-ins: each kind declared once (syntax,
  typing, printing, lowering) in its own module, with the shared match
  statements generated from the metamodel or turned into traits, so a new
  kind adds files instead of editing twenty; Lean passes get a default
  case for kinds they do not read.
- 32e. Split the large Rust and Lean files by concern (parser by
  declaration kind, resolver by expression family, cartridges by artifact,
  `Ranges.lean` by proof), with no file above about 1000 lines kept by a CI
  check.
  Done (2026-12-13): 22 files split by concern into child modules (the
  parser into declarations, classes, machines, expressions and the syntax
  tree; the resolver into document, machines, requirements, queries and
  expressions; the C, `no_std` Rust and SystemVerilog cartridges into
  header, events, library calls, expressions and modules; the harness
  commands; translation, lifting, the simulator, OCL import, the printer;
  `Ranges.lean` into intervals and evaluation, bounds and facts, rules).
  Moves only, no behaviour changed: every generated artifact is unchanged
  byte for byte. `scripts/check-file-sizes.py` keeps every source file
  within 1000 lines in CI; exceptions need a ceiling in
  `scripts/file-sizes.allow` (none today).
- 32f. Changelog fragments (`changes/unreleased/*.md`, joined at release)
  and roadmap steps in their own files, so parallel branches do not
  conflict.
  Done (2026-12-13): fragments in `changes/unreleased/<section>/DATE-slug.md`,
  checked in CI and joined at release by `scripts/changelog.py`; the
  entries written before stay in `CHANGELOG.md` and are released with
  them. Steps 28 to 33 have their own pages in `docs/roadmap/`; the table
  in `docs/roadmap.md` keeps one line per step.
