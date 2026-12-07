# Testing

Run everything with `cargo test --workspace && (cd lean && lake build) && scripts/check-ir-agreement.sh`.

| Kind | Where | What it guarantees |
| --- | --- | --- |
| Unit tests | `crates/*/src` | Names, articles, the emitter |
| Language tests | `crates/model/tests/tuml.rs` | Parse, canonical printing, round trip, error messages and positions |
| Fixtures | `model/fixtures/*.ir.json`, `crates/model/tests/fixtures.rs` | IR decodes and is canonical; `shop.tuml` parses to its fixture |
| Documentation tests | `crates/model/tests/docs.rs` | Every ```` ```tuml ```` example in the docs and README parses and is canonical |
| Cross-language | `scripts/check-ir-agreement.sh` | Rust and Lean encode the IR identically |
| Proofs | `lean/`, `lake build` | Checks match their specifications; `sorry` fails the build |
| CI | `.github/workflows/ci.yml` | All of the above, plus format, clippy and schema drift |

Planned:
- property-based round-trip tests (random IR, then print, then parse)
- grammar conformance (random sentences from the EBNF)
- fuzzing the parser
- golden tests for every cartridge
- the self-hosting fixed point
