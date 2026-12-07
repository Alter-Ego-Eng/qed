# Roadmap

Milestone 0, an end-to-end vertical slice. Plan document:
<https://claude.ai/artifact/TrzN6AcPVjmUCmUP5TMiYp>

| Step | Content | Status |
| --- | --- | --- |
| 1 | Scaffolding, CI, IR seed, Rust/Lean IR agreement | done |
| 2 | `.tuml` language: parser, canonical printer, errors | done (error recovery planned) |
| 3 | Lean gate: specifications, checks, soundness proofs | done (22 rules with the range rules; more per domain pack) |
| 4 | `self` cartridge; fixed point against the seed | done |
| 5 | Patches in the same language; grammar export | done (patch `fmt` and JSON-Schema form planned) |
| 5b | Descriptions on every element; `qed context` detail levels | done (parameters with operations) |
| 6 | Mermaid diagrams (descriptions as tooltips), review diffs, documentation pages | done |
| 7 | MDA lowering for `local` and `cloud`; platform gate | done (PSM metamodel self-hosted; 8 platform rules proved sound) |
| 8 | Cartridges: Rust, Python, TypeScript, Java; Docker Compose; Kubernetes | Rust (axum), PostgreSQL, Docker Compose and Kubernetes done, tested end to end; Python, TypeScript, Java later (safety-critical targets first) |
| 8b | Safety first: integer ranges and initial values; Lean range and overflow proofs; embedded C (MISRA C:2012 oriented); infusion pump example | done (6 range rules proved sound) |
| 8c | Hardware: SystemVerilog with registers from ranges, rules as assertions; Verilator lint and simulation, Yosys synthesis | done (VHDL and formal proofs with SymbiYosys later) |
| 8d | Rust for mission-critical targets: WebAssembly components (WIT from the model), `no_std` embedded Rust | next |
| 9 | `qed apply` end to end; adapters; golden tests | |
| 10 | Packaging, documentation site, benchmarks | ongoing |

## The model is the whole context

The model, together with the other MDA documents (requirements, platform
settings, descriptions), must hold everything an LLM knows about a project.
`qed context` is the single entry point that builds that context, at three
levels of detail. Planned additions:
- requirements as model elements, traced to the elements that satisfy them;
- the profile and platform settings of the target;
- slices: only the elements a change touches, plus their neighbours.
