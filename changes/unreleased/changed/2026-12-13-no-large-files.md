Step 32e: no source file above 1000 lines. The parser, resolver, printer,
the C, `no_std` Rust and SystemVerilog cartridges, the self cartridge, the
harness commands, translation, lifting, the simulator, OCL import and the
Lean range gate are split by concern into modules; nothing else changed
(generated artifacts are identical byte for byte). CI keeps the limit
(`scripts/check-file-sizes.py`, exceptions with a ceiling in
`scripts/file-sizes.allow`).
