# Benchmarks (plan)

Goal: measure how efficiently an LLM produces correct artifacts with qed,
compared with other ways of working, using published metrics where possible.

## Approaches compared

1. **Direct generation.** The LLM writes the final code from the same requirements.
2. **Agentic coding.** An LLM agent edits a code repository, with tests and
   compiler feedback.
3. **Spec-driven workflows.** Prose specifications followed by agent implementation.
4. **Other model-driven tools with an LLM.** A comparable DSL or model plus generator.
5. **qed**, in several variants:
   - with and without grammar-constrained decoding
   - with and without vocabulary-aware grammars
   - all diagnostics at once versus first error only

## Tasks

A versioned suite of requirement sets, each with hidden acceptance tests on the
generated artifact:
- software: shop, booking, inventory
- later, per domain pack: a Verilog counter or FIFO with formal properties, a
  SysML v2 subsystem, a PCB netlist

Change tasks (add a state, a rule, an entity) measure maintenance, not only first
generation.

## Metrics

| Metric | Why |
| --- | --- |
| Functional correctness (pass@1, pass@k on hidden tests) | Does it work |
| Syntax-error rate before checking | Value of the grammar |
| Round trips until accepted | Value of complete diagnostics |
| Input and output tokens, and cost | Efficiency; model tokens versus generated-code tokens |
| Wall-clock time | Practicality |
| Run-to-run determinism of artifacts | Trust |
| Size of the diff per change request | Reviewability |

## Protocol

- Fixed model versions and fixed prompts, kept in the repository.
- Repeated runs with confidence intervals.
- Raw results published.
- Runs on GitHub Actions or the shared VM (`aec`), never on a laptop.

The harness will live in `crates/bench` and results in `docs/benchmarks/results/`.

For qed, one run is one `qed change` session: its transcript
(`--transcript`) already records rounds, outcomes, the rules broken and the
tokens of each round (including cache reads), so the per-run metrics come from
transcripts without timing noise. Other LLM providers join through
`--command`.
