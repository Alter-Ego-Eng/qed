# Engineering domains and profiles

qed is meant for any engineering domain, and first for those where safety
comes first: embedded and real-time systems, hardware, systems engineering.
Two such targets are ready, from the same models: the `embedded` profile
generates MISRA-oriented C11 ([Embedded targets](embedded.md)) and the
`hardware` profile synthesisable SystemVerilog ([Hardware targets](hardware.md)).
Both rely on integer ranges that the gate proves hold.

A domain is added as a **domain pack**:

1. **A UML profile.** Stereotypes and tagged values on the shared metamodel,
   written in the same language. Following MARTE, the domain metamodel is defined
   first and then mapped onto the profile.
2. **Lean rules** for the profile, such as clock-domain crossings in hardware,
   deadlines in real-time systems, or span and load limits in civil engineering.
   They report diagnostics in the shared format.
3. **Cartridges** that lower the model to the domain's artifacts.

| Domain | Example artifacts | Status |
| --- | --- | --- |
| Embedded firmware | C11 (MISRA C:2012 oriented) and `no_std` Rust, fixed-width types from ranges | `embedded` profile, `c-embedded` and `rust-no-std` cartridges |
| Software | Rust services, SQL, Docker Compose, Kubernetes; WebAssembly components; Python, TypeScript, Java | Rust (axum), PostgreSQL, Compose, Kubernetes; `wasm` profile (`wasm-component`) |
| Digital hardware | SystemVerilog with assertions; VHDL | `hardware` profile, `verilog` cartridge (registers as wide as the ranges, rules as assertions) |
| Systems and real time | SysML v2 textual models; timing models | planned |
| Electronics | Netlists for KiCad or SKiDL | planned |
| Building design | the program and topology of a building (rooms, uses, areas, openings, orientations) as a model; drawings and design knowledge in programs built on qed (roadmap step 49) | `model/domain/house.tuml`, checked by the gate and generated as services |
| Civil engineering | IFC (BIM) | planned |

The research supports this design: in several domains a compact semantic model
plus a deterministic tool beats asking an LLM for the raw artifact. See
[Research and references](../research/README.md).
