# Resources of the generated code

The code qed generates must use no more than the model needs: memory, code
size, stack, hardware area. `scripts/measure-resources.sh` measures, for each
embedded model, how close the generated C and SystemVerilog come to the least
the model needs (results: `results/resources.json`; CI puts the table in the
job summary on every push):

- **least bits**: what the state must hold at least: each ranged integer in
  exactly the bits of its range, each enumeration and the current state in
  the bits of their number of values, each list its values and its count;
- **least bytes**: the same with each value in the smallest whole number of
  bytes (what a processor reads without shifting and masking);
- the **C state** on the target, a Cortex-M4 (`arm-none-eabi-gcc -Os`), with
  its padding; the **flip-flops** of the synthesised circuit (yosys);
- the **code size** (`.text`, `-Os`) on the host and on the Cortex-M4, the
  **deepest stack frame** of any function (`-fstack-usage`), the **cells**
  after synthesis.

| Model | Least bits | Least bytes | C state, Cortex-M4 | Flip-flops | `.text` host | `.text` Cortex-M4 | Deepest frame | Cells |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pump | 46 | 9 | 10 | 49 | 1663 | 984 | 48 | 1576 |
| sampler | 110 | 23 | 24 | — | 875 | 668 | 64 | — |
| probe | 98 | 18 | 18 | — | 932 | 726 | 80 | — |

(Bytes; the sampler and the probe hold lists, which the hardware target does
not take yet. gcc 13 on x86-64, arm-none-eabi-gcc 13, yosys 0.33.)

**What this shows.** The C state is the least number of bytes, rounded up to
the alignment of its widest member; the circuit holds three flip-flops more
than the least bits (not yet explained: to look into). Each integer
has the smallest fixed-width type of its range (`uint16_t` for 0 to 5000,
`int8_t` for −40 to 125), and the C members are ordered by alignment, widest
first, so the structure has no padding between them; on the Arm embedded ABI
enumerations take one byte. Ordering the members took the probe from 20 to
18 bytes and the sampler from 26 to 24, and made the code smaller (the
pump: 1767 to 1663 bytes on the host).

## Next

- The no_std Rust state and code size on the same target (rustc already
  orders fields to avoid padding and stores small enumerations in a byte).
- Comparison with C written by hand, and by an LLM, from the same
  requirements (`docs/benchmarks/plan.md`).
- The generated services: binary and image size, memory, latency.
