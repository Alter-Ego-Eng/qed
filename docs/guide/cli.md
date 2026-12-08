# Command line

| Command | What it does |
| --- | --- |
| `qed parse FILE.tuml` | Print the canonical IR JSON of a model |
| `qed fmt FILE.tuml…` | Rewrite models in canonical form |
| `qed fmt --check FILE…` | Fail if a model is not canonical (use in CI) |
| `qed gen PROFILE [--model MODEL] [--out DIR] [--check]` | Run the profile's cartridges (`profiles/PROFILE.toml`). `self` regenerates qed's own types. `local` and `cloud` lower `MODEL` (both gates included) and write a [service and its deployment](services.md) to `generated/PROFILE/<service>/<cartridge>/`, or to `DIR/<cartridge>/`. A target model (`model/targets/*.tuml`) is recognised by its first word: `qed fmt`, `qed parse` and `qed check` (the target gate) work on it too, `qed grammar target` exports its grammar and `qed schema --target` its JSON Schema. `qed view MODEL --target c|rust|systemverilog|wit` prints the [bounded view](targets.md#the-bounded-view) a fixed-size cartridge generates from (`qed schema --view`), or the target's refusal. `embedded` checks `MODEL` and writes [C for a microcontroller](embedded.md) to `generated/embedded/<model>/c-embedded/`; `hardware` writes [SystemVerilog](hardware.md) to `generated/hardware/<model>/verilog/`; `wasm` writes a [WebAssembly component](wasm.md) and its `no_std` core to `generated/wasm/<model>/`. `--check` fails if the committed output differs |
| `qed check FILE [--format text\|json\|markdown]` | Run the Lean verification gate on a model (`.tuml` or IR JSON) and print every problem with a fix hint and, for `.tuml`, its `file:line:column` ([formats](../reference/diagnostics.md#locations-and-formats); `--json` = `--format json`). Exit 1 if there is an error. Problems reading the model come first, all of them: every syntax error (the parser resumes at the next declaration, a line starting at column 1), or else every name that does not resolve, each with its [fixes](../reference/diagnostics.md#fixes). `--profile P` (repeatable) adds [what P's generators refuse](../reference/diagnostics.md#generators-in-the-same-report) to the same report. Finds the gate in `$QED_CHECK`, `lean/.lake/build/bin/qed-check`, or on `PATH` |
| `qed change MODEL.tuml (--request TEXT \| --request-file FILE) (--patches FILE... \| --command CMD \| --claude [--llm-model ID] [--effort E]) [--rounds N] [--transcript FILE.json] [--review FILE.md] [--dry-run]` | [The change loop](change-loop.md): a source proposes a patch, the grammar and the gate check it, every problem goes back to the source, up to N rounds (3). The model is rewritten only by a patch that passes; exit status 1 if none did |
| `qed language [--format json\|textmate\|editor] [--check]` | The words of the language and their roles, computed from the grammar (`model/self/language.tuml`); the TextMate grammar or editor settings generated from them; `--check` runs the Lean language gate |
| `qed lsp` | The [language server](editors.md) for `.tuml` and `.tpatch` files, over standard input and output: diagnostics (parser as you type, gate on save), completion, hover, definition, outline |
| `qed mcp` | The [MCP server](agents.md) for coding agents: `context`, `grammar`, `check`, `apply`, `review`, `render`, `generate`, `complete` |
| `qed guard` | A hook for agents' file edits: refuses edits of generated files and existing models (exit 2); `QED_GUARD_EXEMPT` allows some |
| `qed agent-files [--check]` | Render `integrations/instructions.md` as the Claude Code skill, `AGENTS.md` and `GEMINI.md` |
| `qed fix MODEL.tuml [--patch PATCH.tpatch] [--dry-run]` | Apply the [fixes](../reference/diagnostics.md#fixes) that are the only plausible ones (a misspelled name with one nearest name of the right kind) to the model, or to the patch; then list the problems left, with suggested fixes. `--dry-run` prints the fixed text instead of writing it |
| `qed apply MODEL.tuml PATCH.tpatch [--fix] [--dry-run] [--format F] [--review FILE.md]` | Apply a [patch](patches.md), run the gate, and rewrite the model in canonical form only if the gate passes. Every problem of the patch is reported at once. `--fix` first corrects what has one plausible correction, and says so. Problems point into the patch for the elements it wrote. `--dry-run` prints the result instead; `--review` writes the [review page](review.md) of the change |
| `qed lower MODEL --profile NAME [--format json\|markdown]` | [Lower](lowering.md) a model for `profiles/NAME.toml`. The model gate runs first and the platform gate runs on the result; the platform-specific model is printed only if both pass |
| `qed render MODEL` | Print the [documentation page](review.md) of a model: Markdown with a class diagram, state diagrams and every description |
| `qed diff OLD (NEW \| --patch PATCH) [--format markdown\|term\|json] [--color auto\|always\|never] [--impact] [--profile P]... [--because TEXT]` | Print the [review](review.md) of a change: a badge, the [hazards](review.md#hazards), one sentence per change (renames and moves found), then the merged diagram (`markdown`), coloured boxes (`term`) or one JSON object (`json`, also `--json`); `--impact` / `--profile P`: the [generated files changed](review.md#impact-on-generated-code); `--because TEXT`: the requester's rationale |
| `qed context MODEL.tuml [--detail structure\|summary\|full]` | Print the model as an LLM should see it: `structure` drops descriptions, `summary` keeps the first sentence of each, `full` (the default) keeps them whole. Below `full`, library operations show only their contracts, not their bodies. The output is still a valid model |
| `qed grammar model\|patch [--format ebnf\|gbnf\|lark] [--vocabulary MODEL.tuml]` | Print the grammar for grammar-constrained decoding. With a vocabulary, the targets of a patch must be the model's names |
| `qed schema [--platform]` | Print the JSON Schema of the IR, or of the platform-specific model |
| `qed ir fmt FILE` | Rewrite an IR JSON file in canonical form |
| `qed ir check-fmt FILE…` | Fail if an IR JSON file is not canonical |
| `qed ir compact FILE` | Print IR JSON compactly with sorted keys |
| `qed cartridges` | List registered cartridges |
| `qed-check IR.json` | Lean gate: diagnostics as JSON; exit 1 if there is an error |

Exit codes: 0 success, 1 failure, 2 usage error.

Planned: `qed fmt` for patches, `qed explain` (paraphrase a rule
with every group made explicit).
