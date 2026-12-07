# Engineering domains and profiles (planned)

qed is meant for any engineering domain. A domain is added as a **domain pack**:

1. **A UML profile.** Stereotypes and tagged values on the shared metamodel,
   written in the same language. Following MARTE, the domain metamodel is defined
   first and then mapped onto the profile.
2. **Lean rules** for the profile, such as clock-domain crossings in hardware,
   deadlines in real-time systems, or span and load limits in civil engineering.
   They report diagnostics in the shared format.
3. **Cartridges** that lower the model to the domain's artifacts.

| Domain | Example artifacts |
| --- | --- |
| Software | Rust, Python, TypeScript, Java services; SQL; Docker Compose; Kubernetes |
| Digital hardware | Verilog, VHDL; SystemVerilog assertions |
| Systems and real time | SysML v2 textual models; timing models |
| Electronics | Netlists for KiCad or SKiDL |
| Civil engineering | IFC (BIM) |

The research supports this design: in several domains a compact semantic model
plus a deterministic tool beats asking an LLM for the raw artifact. See
[Research and references](../research/README.md).
