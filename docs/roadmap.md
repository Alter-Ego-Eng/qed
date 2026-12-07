# Roadmap

Milestone 0, an end-to-end vertical slice. Plan document:
<https://claude.ai/artifact/TrzN6AcPVjmUCmUP5TMiYp>

| Step | Content | Status |
| --- | --- | --- |
| 1 | Scaffolding, CI, IR seed, Rust/Lean IR agreement | done |
| 2 | `.tuml` language: parser, canonical printer, errors | done (error recovery planned) |
| 3 | Lean gate: specifications, checks, soundness proofs | done (16 rules; more per domain pack) |
| 4 | `self` cartridge; fixed point against the seed | done |
| 5 | Patches in the same language; grammar export | done (patch `fmt` and JSON-Schema form planned) |
| 6 | Mermaid diagrams, IR diff, Markdown diagnostics | |
| 7 | MDA lowering for `local` and `cloud` | |
| 8 | Cartridges: Rust, Python, TypeScript, Java; Docker Compose; Kubernetes | |
| 9 | `qed apply` end to end; adapters; golden tests | |
| 10 | Packaging, documentation site, benchmarks | ongoing |
