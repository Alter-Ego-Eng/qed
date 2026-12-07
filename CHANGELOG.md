# Changelog

All notable changes to qed. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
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
- Gate rule `S.Identifier`: every name in the IR is an identifier (16 rules).
- Reference library notes (`docs/research/library.md`,
  `docs/research/notes/executable_uml_and_standards.md`).
- Metamodel: diagnostics carry an optional `hint` (changed in
  `model/self/qed.tuml` and regenerated by qed itself).
- Paper draft (`docs/paper/qed.tex`, pdflatex) with a bibliography taken from
  the research notes.
- Documentation: user guide, tutorial, reference, research bibliography, paper notes.
