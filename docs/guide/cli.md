# Command line

| Command | What it does |
| --- | --- |
| `qed parse FILE.tuml` | Print the canonical IR JSON of a model |
| `qed fmt FILE.tuml…` | Rewrite models in canonical form |
| `qed fmt --check FILE…` | Fail if a model is not canonical (use in CI) |
| `qed gen PROFILE [--check]` | Run the profile's cartridges (`profiles/PROFILE.toml`). `--check` fails if the committed output differs. Today: `self` |
| `qed check FILE [--json]` | Run the Lean verification gate on a model (`.tuml` or IR JSON) and print every problem with a fix hint. Exit 1 if there is an error. Finds the gate in `$QED_CHECK`, `lean/.lake/build/bin/qed-check`, or on `PATH` |
| `qed apply MODEL.tuml PATCH.tpatch [--dry-run] [--json] [--review FILE.md]` | Apply a [patch](patches.md), run the gate, and rewrite the model in canonical form only if the gate passes. `--dry-run` prints the result instead; `--review` writes the [review page](review.md) of the change |
| `qed render MODEL` | Print the [documentation page](review.md) of a model: Markdown with a class diagram, state diagrams and every description |
| `qed diff OLD NEW [--json]` | Print the [review page](review.md) of a change: each changed element in the language, and diagrams before and after with changes highlighted. `--json` lists the changes for tools |
| `qed context MODEL.tuml [--detail structure\|summary\|full]` | Print the model as an LLM should see it: `structure` drops descriptions, `summary` keeps the first sentence of each, `full` (the default) keeps them whole. The output is still a valid model |
| `qed grammar model\|patch [--format ebnf\|gbnf\|lark] [--vocabulary MODEL.tuml]` | Print the grammar for grammar-constrained decoding. With a vocabulary, the targets of a patch must be the model's names |
| `qed schema` | Print the JSON Schema of the IR |
| `qed ir fmt FILE` | Rewrite an IR JSON file in canonical form |
| `qed ir check-fmt FILE…` | Fail if an IR JSON file is not canonical |
| `qed ir compact FILE` | Print IR JSON compactly with sorted keys |
| `qed cartridges` | List registered cartridges |
| `qed-check IR.json` | Lean gate: diagnostics as JSON; exit 1 if there is an error |

Exit codes: 0 success, 1 failure, 2 usage error.

Planned: `qed fmt` for patches, `qed explain` (paraphrase a rule
with every group made explicit).
