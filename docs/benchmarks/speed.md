# Speed

qed must be quicker than the alternatives at every step a person or an LLM
waits for: reading a model, checking it, generating from it. `qed-bench
speed` measures the median wall-clock time of each step of the `qed` command,
per model (7 runs after a warm-up; `--runs N`):

```sh
cargo build --release -p qed-cli -p qed-bench
target/release/qed-bench speed --markdown
```

CI runs it on every push (debug build) and puts the table in the job
summary. Times depend on the machine, so compare runs on one machine; they
are not diffed.

## The gate starts in milliseconds

The Lean gate used to decode and print JSON with `Lean.Data.Json`. That
module imports a large part of the Lean library: a program using it is about
120 MB and spends about 70 ms starting, before it reads anything (a Lean
program with only the core library: 5 MB, 6 ms). Every `qed check`, every
round of the change loop, every MCP `check` and every save in the editor paid
it.

The gate now has its own JSON module (`lean/QedJson.lean`, core library only),
and the `self` cartridge generates explicit encoders and decoders for qed's
IR instead of deriving Lean's. The canonical JSON is unchanged: Rust and Lean
still decode and re-encode every fixture to identical bytes
(`scripts/check-ir-agreement.sh`).

Release build, on the development machine (a shared, slow laptop), median
milliseconds:

| Step | Before | After | Faster |
| --- | ---: | ---: | ---: |
| `qed check` pump | 206 | 19.5 | 10.6× |
| `qed check` shop | 92 | 13.7 | 6.7× |
| `qed check` qed's metamodel | 103 | 37.4 | 2.8× |
| `qed gen embedded` pump | 80 | 24.0 | 3.3× |
| `qed gen hardware` pump | 72 | 29.3 | 2.5× |
| `qed gen wasm` pump | 64 | 22.2 | 2.9× |
| `qed gen local` shop | 139 | 35.4 | 3.9× |
| `qed gen cloud` shop | 185 | 30.8 | 6.0× |

The gate binary went from 124 MB to 6 MB. ("Before" is the mean of five runs
measured by hand, "after" the median from `qed-bench speed`.) Parsing and
formatting a model take 2 to 6 ms.

## Next

- Compare with the alternatives: the same change made by an LLM rewriting
  the generated code, and by template generators.
- The resources of the generated code: time, CPU, memory, binary and image
  size (`docs/benchmarks/plan.md`).
