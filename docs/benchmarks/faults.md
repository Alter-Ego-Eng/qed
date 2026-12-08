# Fault injection: one pass and deterministic fixes

`qed-bench faults` measures, without any LLM, how well qed's reports and fixes
serve whoever repairs a model. It injects known faults into the example models
(`model/domain/*.tuml`) and checks what qed reports and repairs. It is
deterministic (a seeded generator); CI checks that the committed results
(`results/faults.json`) are reproduced exactly.

```sh
cargo build -p qed-bench
target/debug/qed-bench faults --per 40 --out docs/benchmarks/results/faults.json
```

## Faults

Each fault is on its own line, at a place where a name is *used* (never
declared):

| Kind | Fault |
| --- | --- |
| state, attribute, value, type, operation | the name misspelled: a letter dropped, doubled, swapped with the next, or replaced |
| keyword | `becomes`, `then`, `initially` or `for` dropped |

A sample with a fault that, alone, still gives a valid model (a misspelling
that hits another name) is discarded. Each model gets 40 samples of 1, 2, 3
and 5 faults: 160 samples per fault count.

## Measures

- **Shown in the first report**: the share of the faults that the first report
  points at (by line).
- **Noise**: problems in the first report on no faulty line.
- **`qed fix` restores**: `qed fix` alone gives back the original model (the
  same IR). **Wrong**: it gives a valid model that differs from the original.
- **Rounds**: the rounds a perfect repairer needs. The repairer is an oracle
  that repairs exactly the faulty lines a report points at, so the rounds
  measure the reports, not a model's skill. *First only* shows it the first
  problem of each report, as a reader that stops at the first error.

## Results (seed 1, 640 samples)

| Faults | Shown in first report | Noise | `qed fix` restores | Faults `qed fix` repairs | Wrong fixes | Rounds, first only | Rounds, all at once | Rounds after `qed fix` |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 100% | 0 | 88% | 88% | 0% | 1.00 | 1.00 | 0.13 |
| 2 | 92% | 0 | 63% | 73% | 0% | 2.00 | 1.16 | 0.54 |
| 3 | 91% | 0 | 57% | 74% | 0% | 3.00 | 1.21 | 0.63 |
| 5 | 85% | 0 | 38% | 68% | 0% | 5.00 | 1.44 | 1.02 |

By kind, for single faults, `qed fix` restores misspelled states (98%),
attributes (100%), enumeration values (100%), types (91%) and operations
(100%), and dropped keywords in 53% of cases. A dropped keyword is repaired
only when exactly one single-token repair makes the declaration parse
(Burke and Fisher, TOPLAS 1987). It never restored a model to a different
valid one.

**Reading.** With five faults, a repairer that sees only the first problem
needs five rounds. With every problem at once it needs 1.44, and after
`qed fix` 1.02, about a fifth. Two changes made the difference:

- **Per-item recovery:** the parser recovers per transition and per
  attribute, not only per declaration.
- **Names despite syntax errors:** names are resolved even where another
  declaration has a syntax error. A name written in the lines a syntax error
  skipped is not reported, since that error is the root cause.

Before these two changes, the first report showed 38% of five faults.

## How the fixes stay safe

- A misspelled name is replaced only when one name of the right kind is
  nearest, within two edits.
- It is not replaced when the misspelling is written more often than the name
  it would become. In that case the declaration is the likely typo: an
  earlier version "corrected" correct uses to match a misspelled event
  parameter in 1% of samples, and this rule removed those cases.
- A syntax repair is kept only when it removes the error and leaves none on
  its line, and applied only when it is the only such repair.

## Limits and next steps

These faults are reading faults. Faults the Lean gate finds (overflows, a
missing `otherwise`, unreachable states) and their fix templates are the next
increment. So is the same measurement on patches written by LLMs, which needs
a budget. The oracle repairer is an upper bound on what a good repairer
gains, not a prediction of an LLM's rounds.
