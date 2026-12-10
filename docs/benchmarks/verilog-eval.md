# VerilogEval: what the hardware language reaches (19d)

qed's role on the hardware benchmarks is the generator. An LLM writes a
small model, the gate checks it, and the Verilog cartridge writes the RTL
(`plan.md`). Before any LLM run, a deterministic question decides what such
a run can show: which problems can a qed model express at all?

`scripts/verilog-eval-census.py` answers it for the 156 spec-to-RTL problems
of VerilogEval v2 (NVlabs/verilog-eval, commit `c498220`, 2025-02-07). Yosys
elaborates each reference solution (`proc; flatten; opt -full; memory
-nomap`). The census then sorts the cells that remain into the constructs a
model would need. Wiring counts as well: a cell input or an output that is
not a whole word (a concatenation, a selected bit, a reordering) is
*bit-level wiring*, even though it makes no cell. No LLM is used, and the
problems' prompts are not read. Results:
`results/verilog-eval-census.json`.

qed's hardware target today has registers holding whole numbers with
ranges, truth values and enumerations. There is one event per clock cycle,
and arithmetic and comparisons. A problem is **in reach** when it needs
nothing else.

| Constructs the reference needs | Problems |
| --- | --- |
| Registers | 71 |
| Outputs computed in the same cycle (combinational) | 83 |
| Bit-level wiring (concatenation, bit selects, reordering) | 74 |
| Bit-level logic on vectors (and, or, xor, not, reductions, shifts) | 35 |
| Comparisons / arithmetic | 43 / 21 |
| Asynchronous reset | 16 |
| Memory / falling-edge clock / latch | 8 / 3 / 2 |
| Not read by Yosys 0.33 (`typedef enum` in a port list) | 2 |

**Reach, as constructs are added to the language** (cumulative):

| qed's hardware language | Problems in reach |
| --- | --- |
| Today | 12 (8%) |
| + combinational outputs | 58 (37%) |
| + bit-level wiring (bit vectors) | 96 (62%) |
| + bit-level logic | 126 (81%) |
| + asynchronous reset | 142 (91%) |
| + memories, falling edges, latches | 154 (99%) |

**Reading.**
- **VerilogEval is mostly about bits, not behaviour.** Half the problems
  are combinational, and most of the rest wire individual bits. qed's
  models are about ranges, states and rules, which is why 12 problems are
  in reach today: flip-flops, small state machines, registered arithmetic.
- **Two constructs carry most of the benchmark.** These are outputs
  computed in the same cycle (a model *query* lowered to combinational
  logic) and bit vectors with their operators. Together they reach 81%.
  Both fit the language's principles. A bit vector is a value with a fixed
  width, and its operators are total and side-effect free, so the gate can
  check them as it checks integers. They are the next language step for
  hardware, ahead of asynchronous resets.
- **In reach is not passing.** VerilogEval's testbenches drive a fixed
  port list, so a qed module needs a wrapper. The wrapper maps the ports to
  events and parameters and reads the registers back. It is mechanical, and
  it is the next deterministic step. Then the reference behaviour can be
  written as models and checked with the testbenches, still without an LLM,
  to measure the generator's own ceiling.
- RTLLM and CVDP follow with the same census, once these constructs exist.
