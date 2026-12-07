# CLAUDE.md

## Project Overview

This repository uses **qed** (*Quod Erat Demonstrandum*)—a **trust-by-design, model-based development framework** designed as an alternative to prose-driven agentic specification workflows.

In **qed**, trust is earned through validated models and deterministic transformations rather than hoping natural-language specs or ad-hoc code edits stayed aligned.

Core architectural principles:
1. **Model-only LLM mutations:** The LLM never edits generated application code, infrastructure definitions, or deployment outputs directly. It only proposes **atomic model patches** against a **human-readable textual UML model** (HUTN / txtUML-inspired).
2. **Grammar-constrained patch syntax:** LLM patch outputs must conform to a strict **BNF grammar** so malformed syntax is prevented or rejected immediately.
3. **Formal verification gate:** A **Lean** checker validates structural well-formedness, state-machine soundness, and domain invariants before a patch is accepted (`qed` only once the gate passes).
4. **Textual + visual human review:** Textual UML serves as the canonical source in Git (clean diffs, LLM-friendly), paired with deterministic graphic diagram projections and before/after visual diffs for human review.
5. **Deterministic MDA lowering:** A **Rust** engine applies verified patches, runs **Model-Driven Architecture (MDA)** transformations from a **Platform-Independent Model (PIM)** to **Platform-Specific Models (PSM)** and deployment targets (**cloud** or **on-premises**), and bakes in **security by design**, **monitoring/observability**, and **scalability** deterministically.

---

## Repository Layout (Target Structure)

- `model/domain/` — Canonical domain PIMs (`.tuml`). `model/self/qed.tuml` — qed's own metamodel (source of the generated IR); `psm.tuml`, `target.tuml`, `bounded.tuml` (the bounded view of fixed-size cartridges; `qed view`) likewise.
- `model/targets/` — Target models (`Target C, version 1.`): storage types, reserved words, statuses and refused constructs per target language (C, Rust, SystemVerilog, WIT, Lean), checked by `lean/Qed/TargetGate.lean` and read by cartridges via `cartridge-api/src/targets.rs`. Never hard-code such tables in a cartridge.
- `model/grammar/`, `model/patches/`, `model/fixtures/` (canonical IR JSON shared by Rust and Lean tests), `model/review/` (Mermaid diagrams and visual diffs).
- `lean/` — Lake project: `Qed/Spec` (Props), `Qed/Check` (decidable checkers), `Qed/Sound` (soundness proofs), `Main.lean` (`qed-check`). No Mathlib; `sorry` fails the build.
- `crates/` — Rust workspace:
  - `model/` — Shared IR (includes `generated/self/rust/ir.rs`), canonical JSON, `.tuml` parser/printer, patch parser and apply.
  - `harness/` — `qed` CLI: loop orchestration, Lean invocation, diagram/diff export.
  - `mda/` — PIM-to-PSM lowering and cross-cutting passes (security, observability, scaling).
  - `codegen/` — Explicit cartridge registry and artifact writer.
  - `cartridge-api/` — `Cartridge` trait and deterministic in-memory `Emitter`.
  - `cartridges/<lang>-<stack>/` — One crate per generator (`self`, `sql-postgres`, `rust-axum`, `deploy-compose`, `deploy-k8s`, `c-embedded`, `verilog`, `rust-no-std`, `wasm-component`; later: `python-fastapi`, `typescript-fastify`, `java-spring`). Fixed-size targets share `cartridge-api/src/bounded.rs`. Shared Rust generation: `cartridge-api/src/rust.rs`.
  - `adapters/` — `PatchSource` trait: recorded patches, commands (JSON on stdin), the Claude Messages API (feature `claude`).
- `profiles/` — `local.toml`, `cloud.toml`, `embedded.toml`, `hardware.toml`, `wasm.toml` (no platform model), `self.toml`.
- `generated/self/` — qed's own IR (Rust, Lean, JSON Schema), committed; `generated/<profile>/<service>/<cartridge>/` — domain outputs (`qed gen local|cloud --model FILE`). Never hand-edit.
- `docs/` — Markdown documentation for people and LLM agents.

---

## Core Invariants & Rules for Claude Code

- **Never hand-edit `generated/`:** Fix behavior, structure, state transitions, or invariants in the textual UML model (via valid BNF patches), Lean rules, MDA transformations, or Rust codegen—never in generated outputs.
- **Keep PIM separate from PSM/infrastructure:** Domain entities, associations, state machines, and typed model actions live in the PIM. Cloud vs. on-prem topology, security/auth boundaries, metrics/tracing/logging, and scaling/queuing belong in target profiles and MDA transformation passes.
- **Models are written in controlled natural language:** `.tuml` is an NRL-inspired business-rule language a non-developer can read (`model/grammar/tuml.ebnf`). Every construct has one canonical spelling (`qed fmt`); `and`/`or` are never mixed without parentheses; the parser (`crates/model/src/tuml`) is hand-written, deterministic and never backtracks. Its semantics are meant to stay a subset of OMG fUML/Alf.
- **Keep the UML action language bounded:** Executable UML behavior (guards, effects/actions, queries) must remain within the typed, side-effect-controlled model expression subset rather than becoming arbitrary unverified code.
- **Preserve determinism:** Given the same textual model, Lean check result, target profile, and Rust generator version, model lowering and artifact generation must be deterministic.
- **Self-hosting:** qed's IR types are generated from `model/self/qed.tuml` by the `self` cartridge. Change the metamodel, then regenerate; `qed gen --profile self` must reproduce `generated/self/` byte for byte (fixed point). Generated Rust must already be rustfmt-clean.
- **Rust and Lean must agree on the IR:** canonical IR JSON (sorted keys, `null` for absent, externally tagged unions, qualified-name IDs) decodes and re-encodes to identical bytes on both sides.
- **Translate Lean failures cleanly:** When Lean rejects a patch, return structured, model-referenced diagnostics (element ID, rule violated, reason) to drive fast repair rather than dumping raw proof noise.

---

## Common Workflows & Commands

Heavy runs go to GitHub Actions (`.github/workflows/ci.yml`) or `aec`; run locally with `nice`.

- **Rust:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- **Lean gate (specs, checkers, proofs):** `cd lean && lake build`; run `lean/.lake/build/bin/qed-check IR.json`.
- **Rust/Lean IR agreement:** `cargo build -p qed-harness && scripts/check-ir-agreement.sh`.
- **Models:** `target/debug/qed parse FILE.tuml` (IR JSON), `target/debug/qed fmt [--check] FILE.tuml...`.
- **Canonical IR:** `target/debug/qed ir fmt FILE`, `target/debug/qed ir check-fmt FILES...`.
- **Cartridges:** `target/debug/qed cartridges`; `target/debug/qed gen local --model model/domain/shop.tuml [--check]`.
- **Embedded C:** `target/debug/qed gen embedded --model model/domain/pump.tuml [--check]`; `scripts/check-embedded.sh` (gcc strict warnings, C behaviour test, cppcheck MISRA; no_std Rust tests, clippy pedantic, Cortex-M build).
- **Hardware:** `target/debug/qed gen hardware --model model/domain/pump.tuml [--check]`; `scripts/check-hardware.sh` (Verilator lint and simulation, Yosys synthesis); `scripts/check-formal.sh` (proofs: Yosys, yosys-smtbmc, z3; base case, k-induction, covers, a mutation self-test).
- **WebAssembly:** `target/debug/qed gen wasm --model model/domain/pump.tuml [--check]`; `scripts/check-wasm.sh` (heavy: wasmtime host; CI or `aec`).
- **Change loop:** `target/debug/qed change MODEL.tuml --request TEXT (--patches FILE... | --command CMD | --claude)`; `scripts/check-sessions.sh` replays `model/sessions/` (`QED_BLESS=1` records). Never call the Claude API in tests or CI.
- **Generated services (heavy, CI or `aec`):** `scripts/check-generated-services.sh` (compile + clippy), `scripts/e2e-local.sh` (Docker Compose end to end).

---

## Documentation, Research and Community

- Every feature ships with tests and documentation: update the user guide (`docs/guide/`), the reference and the tutorial where relevant, and add a ```` ```tuml ```` example (checked by `crates/model/tests/docs.rs`).
- Research: own notes and references go in `docs/research/`, with links to open-access sources. **Never commit downloaded papers or third-party documents** (`downloads/` and `*.pdf` are git-ignored).
- Paper: record design decisions, with date and reason, and experiment ideas in `docs/paper/notes.md`.
- Benchmarks compare qed with other approaches (`docs/benchmarks/plan.md`); run them on GitHub Actions or `aec`, never locally at full size.
- Keep `CHANGELOG.md` updated under `[Unreleased]`.

---

## Working Style Expectations

- Name the exact **qed** layer touched by a change: **BNF patch grammar**, **textual UML model/patch**, **Lean verification gate**, **MDA transformation**, **cartridge/codegen**, **self-hosting metamodel**, or **harness loop**.
- Build in small, verifiable increments and keep textual UML syntax, BNF grammar, Lean AST/importer, visual diagram exporter, and Rust model types aligned.