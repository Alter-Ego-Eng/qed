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

## Harness

`qed-bench` (`crates/bench`) runs a suite of change tasks
([`bench/suite.toml`](../../bench/suite.toml)) through `qed change`:

```sh
cargo build -p qed-cli -p qed-bench
target/debug/qed-bench run bench/suite.toml --source replay --out results.json
target/debug/qed-bench run bench/suite.toml --source "command:my-llm-client" --runs 10 --out results.json
target/debug/qed-bench report results.json
```

Each task has hidden acceptance checks on the resulting model: the elements
and events it must have, the profiles it must generate (twice, to identical
files), or that the gate must refuse it. Per run, the harness records the
rounds, invalid rounds (grammar), gate rejections, rules broken, tokens, the
size of the accepted patch and of the model diff, the checks and
determinism; the report gives the pass rate with its 95% Wilson interval.

The `replay` source replays the recorded patches of `model/sessions/`: it
measures the harness and the gate, not a model, costs nothing, and its
results ([`results/replay.json`](results/replay.json)) are reproduced
byte for byte in CI. LLM runs use a `command:` source on the `bench`
workflow (run by hand: it spends API credit) or on `aec`.

| Suite | Source | Runs | Passed (95% CI) | Accepted | Mean rounds (accepted) | Invalid rounds | Gate rejections | Tokens in / out | Mean diff lines | Deterministic |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| changes-v1 | replay | 3 | 3/3 (44–100%) | 2/3 | 2.50 | 29% | 43% | 0 / 0 | 5.0 | 3/3 |

Still to do: the other approaches (direct generation, agentic coding,
spec-driven) need their own runners and LLM runs, so they wait for a
maintainer's budget; more tasks per domain.

For qed, one run is one `qed change` session: its transcript
(`--transcript`) already records rounds, outcomes, the rules broken and the
tokens of each round (including cache reads), so the per-run metrics come from
transcripts without timing noise. Other LLM providers join through
`--command`.
