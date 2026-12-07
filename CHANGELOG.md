# Changelog

All notable changes to qed. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Roadmap: the action-language evolutions (steps 11 to 11c), each construct
  with its Lean semantics and gate rules: bounded collections and text
  (`for each item of`, `the sum of`, `the number of`, `there is … such
  that`, `the length of`, `contains`; stated maximum sizes, proved like
  ranges); bridges (external operations with typed contracts, bound per
  target to libraries such as serde, checked at every call); library models
  (operations written in the action language, proved against their
  contracts; readers see only the contracts).
- Parser error recovery and expected sets: syntax errors carry what the
  grammar allows at their position (recorded from the parser's own probes at
  the furthest token, so they are exact); the parser resumes at the next
  declaration and `qed check` reports every syntax error at once;
  `tuml::problems` and `tuml::expected_at` (completion at a cursor) for
  editors.
- `model review` workflow: on a pull request that changes a model, one
  comment (updated on each push, also in the job summary) with the review of
  each changed model, sentences and Mermaid diagrams before and after
  (`scripts/review-changes.sh BASE [HEAD]`).
- Formal proofs of the generated SystemVerilog (`scripts/check-formal.sh`,
  in CI): a `` `ifdef FORMAL `` section states, from reset, that ranges, rules
  and enumerated encodings hold, that every narrowing cast is lossless, and
  covers every transition; Yosys and yosys-smtbmc (z3) prove the base case and
  k-induction and reach the covers; a weakened condition must make the proof
  fail (self-test).
- The change loop, `qed change`: a source proposes a patch, the grammar and
  the Lean gate check it, every problem goes back (Markdown report), up to N
  rounds; the model is written only by a patch that passes. Sources: recorded
  patches, any command (JSON on stdin), the Claude Messages API (cached
  prompt, append-only rounds, adaptive thinking, server-side fallback; feature
  `claude`). Transcripts record each round and its tokens; recorded sessions in
  `model/sessions/` replay byte for byte in CI (`scripts/check-sessions.sh`).
- Workspace scaffolding: `qed` command, cartridge API, Lean project, CI.
- Self-hosting seed: IR generated from `model/self/qed.tuml` (Rust, Lean).
- Canonical IR JSON, identical in Rust and Lean; JSON Schema (`qed schema`).
- `.tuml` controlled natural language: deterministic parser, canonical printer,
  error messages with positions (`qed parse`, `qed fmt`).
- `self` cartridge and `qed gen PROFILE [--check]`: qed regenerates its own IR
  (Rust and Lean) from `model/self/qed.tuml`, and CI checks the fixed point.
- Lean verification gate: 15 rules (structure, state machines, expression
  typing), each with a specification, a checker reporting every violation with
  a fix hint, and a soundness proof; `Qed.gate_sound` ties them together.
  `qed check FILE [--json]` runs it. Golden diagnostics in `model/fixtures/gate/`.
- Patches (`.tpatch`) in the model language: `Add:` (merging into existing
  elements), `Replace:`, `Remove`; errors point into the patch and list the
  existing targets. `qed apply MODEL PATCH [--dry-run] [--json]` writes the
  model only if the patch applies and the Lean gate passes.
- `qed grammar model|patch --format ebnf|gbnf|lark [--vocabulary MODEL]`:
  grammars for constrained decoding from one definition; with a vocabulary,
  patch targets are restricted to the model's elements. CI checks the Lark
  export against every model, patch and documentation example.
- Markdown presentation in models and patches is layout for the lexer:
  heading markers, `*` bullets, emphasis and code markers around words.
  Markers inside a word, unbalanced or stray markers are errors with exact
  positions; `qed fmt` removes the decoration.
- Descriptions: free Markdown text on every element (`>` lines), kept
  verbatim and ignored by the gate. `qed fmt` prints them canonically, using
  one-item-per-line states and values when needed. Patches add or replace
  them. The grammar exports describe them, and the `self` cartridge turns
  them into Rust and Lean doc comments, through shared escaping helpers
  (`qed_cartridge_api::doc`).
- `qed context MODEL --detail structure|summary|full`: the model as an LLM
  should see it, with no descriptions, their first sentence, or all of them.
- Cartridges for deployment profiles (`qed gen local|cloud --model MODEL
  [--out DIR]`, gates included): `sql-postgres` (schema with comments from
  descriptions), `rust-axum` (a complete service: domain types, rules and
  life cycles as pure Rust; CRUD and event routes; static-token or OIDC
  authentication; JSON logs; OTLP traces and metrics; schema creation),
  `deploy-compose` (Compose, collector, generated secrets) and `deploy-k8s`
  (Deployment, Service, autoscaler, disruption budget, network policy, TLS
  Ingress). Generated Rust is rustfmt- and clippy-clean; CI builds every
  model's service and runs the shop end to end with Docker Compose.
- `qed_cartridge_api::rust`: Rust names and expression translation shared by
  the `self` and `rust-axum` cartridges (toward qed generating its own crates).
- Platform model: reserved CPU and memory per service replica (profile keys
  `cpu_millicores`, `memory_mebibytes`); OTLP goes over HTTP (port 4318).
- MDA lowering (`qed-mda`, `qed lower MODEL --profile local|cloud`): a domain
  model becomes a platform-specific model (PSM) with tables, columns, keys
  and comments, an API (CRUD plus one operation per state-machine event),
  security, observability, scaling and deployment components. Typed profiles
  reject unknown keys.
- PSM metamodel `model/self/psm.tuml`, generated into Rust and Lean by the
  `self` cartridge, which now generates every model a profile lists. Rust and
  Lean agree on PSM JSON. `qed schema --platform` prints its JSON Schema.
- Lean platform gate: 8 rules (`P.Auth`, `P.SecretValue`, `P.SecretRef`,
  `P.Tls`, `P.Route`, `P.PrimaryKey`, `P.ForeignKey`, `P.Replicas`) with
  `platform_gate_sound`. `qed lower` runs it on every result, and
  `qed check FILE.psm.json` runs it on any PSM. Review page of a PSM
  (`--format markdown`) with an entity-relationship diagram.
- Gate diagnostics carry source locations: `file:line:column` of the element
  in the model, or in the patch that wrote it (`tuml::parse_located`,
  `tuml::apply_located`). `qed check` and `qed apply` take
  `--format text|json|markdown`; the Markdown report quotes the offending
  line (a rule with its condition).
- Review projections (`qed-review` crate), as Markdown pages with Mermaid diagrams:
  - `qed render MODEL`: a documentation page with a class diagram,
    description tooltips, state diagrams and every description;
  - `qed diff OLD NEW [--json]`: a review page listing each changed element
    in the language, with class and state diagrams before and after and the
    changes highlighted;
  - `qed apply --review FILE`: writes the review page of a patch.

  Model text is escaped for Mermaid and Markdown. Committed example pages
  live in `model/review/`, and CI renders every diagram with mermaid-cli.
- Integer ranges and initial values in the language:
  `- rate: integer from 0 to 1200, initially 0`, and ranges on event
  parameters (`with dose (integer from 1 to 100)`). New metamodel element
  `Range`; `Attribute` gains `range` and `initial`, `Parameter` gains `range`
  (IR JSON: new fields, `null` when absent). Grammar exports updated.
- Lean range rules with soundness proofs (`Qed.Gate.Ranges`): `R.RangeType`,
  `R.RangeEmpty`, `R.InitialType`, `R.InitialRange`, `R.EffectRange` (every
  effect keeps a ranged attribute within its range, using the ranges of what
  it reads and the comparisons of the transition's condition) and
  `R.Overflow` (no intermediate result leaves 32-bit integers). They are
  stated over an evaluator of expressions; interval arithmetic, including
  signed multiplication, is proved correct. The gate now has 22 rules.
- `embedded` profile and `c-embedded` cartridge: C11 for microcontrollers,
  written with MISRA C:2012 in mind: fixed-width types chosen from the ranges,
  no heap, status codes, transactional events, traceability comments with
  model ids. Unsafe models (integers without ranges, values without initial
  values, decimals, text, references) are refused with the element at fault.
  Profiles without a `[deployment]` section generate from the checked model
  alone (`generated/<profile>/<model>/<cartridge>/`).
- Example model `model/domain/pump.tuml`: an infusion pump controller, with
  its generated C committed and a hand-written C behaviour test. CI compiles
  it with strict warnings, runs the test and the cppcheck MISRA checker
  (`scripts/check-embedded.sh`).
- The `rust-axum` cartridge honours ranges and initial values: out-of-range
  values break a rule (`422`), out-of-range parameters refuse the event, and
  absent fields of a new object take their initial values.

- `hardware` profile and `verilog` cartridge: synthesisable SystemVerilog
  (a package of enumerations, one module per class) with registers exactly
  as wide as the ranges, one event per clock cycle with range-checked
  parameters, transactional updates with a status output, and ranges and
  rules as SystemVerilog assertions. The pump's RTL is committed; CI lints it
  with Verilator `-Wall`, simulates a hand-written testbench and synthesises
  it with Yosys (`scripts/check-hardware.sh`).
- The bounded view of fixed-size cartridges is generated from
  `model/self/bounded.tuml` (AndroMDA-style metafacade shape, hand-written
  logic); `qed view MODEL --target NAME` prints it (`qed schema --view`), and
  Rust and Lean agree on its JSON. What a target cannot store is stated in its
  target model (`Refused:`), and refusals use that text; the target gate
  requires fixed-width targets to refuse unranged integers and wide ranges
  (`T.Refuses`). Unbounded storage and prefix-and-suffix escapes for the new
  Lean target model, which the `self` cartridge now uses to escape Lean
  keywords (`«class»`): a latent bug the bounded metamodel revealed.
- `wasm-tools` checks of the component: valid, imports nothing, exports
  exactly the generated interface.
- Target models (`model/targets/{c,rust,systemverilog,wit}.tuml`): the
  conventions of each target language in controlled natural language (the
  first type that holds a range, reserved words and their escape, statuses by
  meaning), instances of the new metamodel `model/self/target.tuml`. `qed
  fmt`, `parse`, `check`, `grammar target` and `schema --target` support
  them. The Lean target gate (`T.TypeRange`, `T.Covers`, `T.Exact`,
  `T.Unique`, `T.Escape`, `T.Outcomes`) checks them, with `choose_sound` and
  `choose_total`; every cartridge now reads its tables from them, with
  byte-identical output.
- `rust-no-std` cartridge (in the `embedded` and `wasm` profiles): a
  `#![no_std]`, `#![forbid(unsafe_code)]` crate with private fields of the
  smallest type for each range, `Result<(), Refusal>` events that change
  nothing when refused, `i32` calculations and `TryFrom` conversions that the
  gate proves safe. rustfmt- and `clippy::pedantic`-clean; a hand-written test
  with a 100,000-event random walk; builds for `thumbv7em-none-eabihf`.
- `wasm` profile and `wasm-component` cartridge: a WIT interface generated
  from the model (enums, one resource per class, events returning
  `result<_, refusal>`, model descriptions as documentation) and a `no_std`
  wrapper around the same core. The pump component is about 16 KB and imports
  nothing; CI runs it in a wasmtime host with an empty linker
  (`scripts/check-wasm.sh`).
- `qed_cartridge_api::bounded`: the bounded view of a model shared by the C
  and SystemVerilog cartridges, with the same refusals for both.

### Changed
- Rule names in generated messages are written in the model's words
  (`rule "non negative total"`).
- Gate rule `S.Identifier`: every name in the IR is an identifier (16 rules).
- Reference library notes (`docs/research/library.md`,
  `docs/research/notes/executable_uml_and_standards.md`).
- Metamodel: diagnostics carry an optional `hint` (changed in
  `model/self/qed.tuml` and regenerated by qed itself).
- Paper draft (`docs/paper/qed.tex`, pdflatex) with a bibliography taken from
  the research notes.
- Documentation: user guide, tutorial, reference, research bibliography, paper notes.
