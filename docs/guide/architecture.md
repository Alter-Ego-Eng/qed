# Architecture

```mermaid
flowchart LR
  A[Person or LLM] -->|.tuml model or patch| P[Rust parser]
  P -->|IR JSON| L[Lean gate]
  L -->|all diagnostics| A
  L -->|qed| R[Review: diagrams and diff]
  R --> M[MDA: PIM to PSM, profile]
  M --> C[Cartridges]
  C --> G[generated/]
```

| Layer | Where | Role |
| --- | --- | --- |
| Model language | `model/grammar/tuml.ebnf`, `crates/model/src/tuml` | Deterministic parser and canonical printer |
| IR | `model/self/qed.tuml`, `generated/self/` | The one data structure every tool shares |
| Verification gate | `lean/` | Specifications, decidable checks, soundness proofs |
| Harness | `crates/harness` | The `qed` command and the change loop |
| MDA | `crates/mda`, `profiles/` | Platform-independent to platform-specific model; security, observability and scaling |
| Cartridges | `crates/cartridge-api`, `crates/cartridges/*` | Deterministic generators, one per language, stack or domain |
| Adapters | `crates/adapters` | Where patches come from: files, stdin, LLM providers |

**Determinism.** Given the same model, profile and generator version, every step
produces the same bytes. Ordered maps, canonical JSON, no clocks and no
randomness make this hold.
