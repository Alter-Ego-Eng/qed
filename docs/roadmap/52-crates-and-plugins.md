# Crates, plugins and serde (step 52)

Asked by the maintainer on 2026-12-19. The questions were:
- should qed be one crate or several?
- should it have one crate for the controlled language, one for UML and
  others for the generators?
- how can each part be extended with something like plugins?
- should qed extend serde?
- should qed provide crates that parse existing languages?

## Where qed is

The workspace has 23 crates, none published:
- the harness (`qedra`, 7k lines);
- `qed-model` (21k lines), which holds four things:
  - the generated IR and canonical JSON;
  - the controlled language: lexer, parser, resolver, printer, patches,
    grammar and hints;
  - model operations: inheritance, derived values, units, decimals and
    workspaces;
  - the word table (step 37);
- one crate per cartridge behind `qed-cartridge-api`;
- `qed-mda`, `qed-transform`, `qed-ocl`, `qed-sim`, `qed-review`,
  `qed-lift` and `qed-roundtrip`;
- `qed-translate` (C and Python into models).

On crates.io, the name `qed` is taken. `qed-model`, `qed-ir`, `qed-cnl`
and `serde-tuml` were free on 2026-12-19.

## Decision, 2026-12-19: independent names for what is useful outside

Asked by the maintainer: crates useful outside Qedra get names of their
own, and must work on their own. Three families:

- **`tuml-*`: the language and what reads any `.tuml` model.** No Lean,
  no generators; a tool that only reads, writes or draws models depends on
  these alone.
- **Own names: what is useful beyond models.** `serde-tuml` (Rust values
  as instances), `mealy-learn` (active automata learning behind a
  `Teacher` trait, today `qed_sim::learn`), `verb-lexicon` (verb classes
  and irregular participles, today in `tuml`).
- **`qedra-*`: the toolchain.** The gate, the lowering, the simulator,
  the generators and their API, translation, the `qedra` binary.

| Crate | Today | Status |
| --- | --- | --- |
| `tuml` | the language: parser, canonical printer, patches, IR, canonical JSON (was `qedra-model`); the language's functions at its root (`tuml::parse`, `tuml::print`, `tuml::apply`) | renamed, packaged alone (2026-12-19) |
| `tuml-ocl` | OCL export and import of rules and queries (was `qedra-ocl`) | renamed |
| `tuml-review` | Mermaid diagrams, documentation and review pages (was `qedra-review`) | renamed |
| `serde-tuml`, `tuml-derive` | Rust values as instances; `#[derive(QedClass)]` as `#[derive(Tuml)]` | planned (below) |
| `mealy-learn` | L* with batched, cached queries, independent of qed's simulator | planned: split out of `qedra-sim` |
| `verb-lexicon` | the lexicon of step 37 | planned: split out of `tuml` |
| `qedra-*` | the rest | as today |

All the names above were free on crates.io on 2026-12-19. The split of
the next section keeps these names: `qed-ir` becomes `tuml-ir`, `qed-cnl`
stays `tuml`, `qed-lexicon` becomes `verb-lexicon`, `qed-uml` becomes
`tuml-uml`, `qed-gate` becomes `qedra-gate`. In code, the workspace keeps
its dependency keys (`qed-model = { package = "tuml", … }`), so Qedra's
own imports (`qed_model::…`) do not change with a name.

Publishing (`docs/packaging.md`): `scripts/vendor-crates.py` copies the
files a crate includes from elsewhere in the repository (models, the
generated IR) into it right before packaging; the `crates` workflow
packages every crate and builds each from its tarball on every push, and
publishes on a `v*` tag.

## Decision: several crates, few published, one way in

One crate with features would be simpler to depend on. It would also:
- build everything that changes;
- mix the stable parts (the IR, the cartridge API) with fast-moving ones
  (hints, lexicon);
- blur the boundaries that already keep cartridges independent.

So qed stays a workspace of crates, but splits `qed-model` along the
lines users depend on. Only crates with a stable API are published, under
semver; the others stay internal (`publish = false`).

| Crate | Holds | Depends on | Published |
| --- | --- | --- | --- |
| `qed-ir` | generated IR types (all packages), canonical JSON, JSON Schemas | serde | yes, first |
| `qed-cnl` | the controlled language: lexer, parser (never backtracking), resolver, printer, patches, grammar, completion, hints | `qed-ir`; `qed-lexicon` as a feature | yes |
| `qed-lexicon` | word table and verb lexicon (37f-i): reading, kinship, frame fitting | none | yes |
| `qed-uml` | semantics independent of the text: inheritance, derived values, expression evaluation, units and decimals, workspace composition; later XMI import and export (42) | `qed-ir` | yes |
| `qed-gate` | running `qed-check` (Lean), diagnostics, the rule catalogue | `qed-ir` | yes |
| `qed-cartridge-api` | `Cartridge`, `Emitter`, bounded view, target models | `qed-ir`, `qed-uml` | yes (step 50) |
| `qed-cartridge-*` | one generator each | API | when asked |
| `qed-frontend-api` and `qed-frontend-*` | parsers of existing languages into models (below) | `qed-ir`, `qed-uml` | API yes |
| `qedra` | the `qed` binary, LSP, MCP | everything | binary only (`cargo install qedra`) |

The "pseudo natural language processing" is `qed-cnl` plus
`qed-lexicon`. It stays deterministic and grammar-first: the lexicon adds
hints, never a second parser (step 37).

Packaging must keep these properties:
- **The fixed point survives the split.** The IR is included from
  `generated/self/` by path today. A published `qed-ir` copies it in at
  packaging time, and `cargo package` is checked by CI with
  `qed gen --profile self --check` before publishing.
- **One version for the published crates.** They are released together, so a model, the gate
  and a cartridge of one release always agree. The IR version
  (`IR_VERSION`) stays the compatibility line for JSON.

## Plugins

Rust has no stable ABI, so loading Rust libraries at run time (dylibs,
`abi_stable`) is fragile and is not offered. Extensions come in three
forms, chosen by what they extend:

1. **Data, not code, wherever possible.** These are models qed reads and
   the gate checks, extended by patches like any model:
   - the language's words: synonyms (37a) and verb classes (37i);
   - units (`model/units/`);
   - target conventions (`model/targets/`);
   - profiles;
   - transformations in the controlled language (`qed-transform`).

   The grammar itself is never extended by code. A plugin that changed
   how text parses would break "one canonical spelling" and the
   determinism of every tool. New constructs come through the metamodel
   and the grammar, reviewed in qed.
2. **Compiled in.** A Rust program that embeds qed registers its own
   cartridges, frontends and hint providers in a `Registry` passed to the
   harness (step 50.6), selected by Cargo features. This gives one binary
   and no sandbox, for teams that build qed themselves.
3. **Sandboxed WebAssembly components** (WIT interfaces), the general
   plugin form. Each kind of plugin gets one WIT world:
   - `qed:cartridge` (view in, files out);
   - `qed:frontend` (source files in, model patch and binding out);
   - `qed:hints` (refused text and model in, hints out).

   A component:
   - runs under wasmtime with no file system or network beyond what the
     world grants;
   - is deterministic, with no clocks or randomness;
   - is pinned by hash in the profile;
   - is portable to every platform qed runs on.

   qed already generates and tests WebAssembly components
   (`wasm-component`, `scripts/check-wasm.sh`), so the toolchain is
   known. Command cartridges (JSON over a process, step 50) stay for
   programs in any language that do not target WebAssembly.

Whatever the form, a plugin's output passes the same gates as qed's own:
- patches go through the Lean gate;
- generated files go through the determinism check;
- a cartridge is checked against the constructs it declares.

Trust does not depend on where a plugin comes from.

## Serde

- **`qed-ir`'s canonical JSON as a serde format.** Today it serializes
  through `serde_json::Value` to sort keys. Instead:
  - a serializer that writes canonical JSON directly: sorted keys, `null`
    for absent, external tags, the bytes Lean produces;
  - faster, and usable by any Rust program that exchanges data with
    Lean or needs byte-stable JSON (hashing, signing, golden files).

  It could be published on its own if it proves general.
- **`serde-tuml`: Rust values as instances in the controlled language.**
  Serialize a struct as an instance of its class (step 38a), and
  deserialize an instance into a struct:

  ```
  A Room named Kitchen has:
    - area: 12 square metres
  ```

  - The struct maps to a class with a derive. Units come from field
    attributes (`#[tuml(unit = "square metres")]`).
  - The text is checked against the model the struct comes from.
  - A program such as ink then reads and writes data people can review,
    with the gate as its validator.
- **`#[derive(QedClass)]`**: a model written from Rust types. It produces
  the class declarations of a `.tuml` model, ranges from attribute
  bounds, and descriptions from doc comments. It is the cheapest form of
  reverse engineering for Rust code, and
  the inverse of the `rust-axum` and `rust-no-std` cartridges. A
  round-trip test keeps the two directions in step.
- `schemars` stays for JSON Schemas.

## Parsers of existing languages

Yes, but as frontends behind one interface, not one crate per parser
written by hand:
- **`qed-frontend-api`.** A frontend:
  - reads source files and writes a model patch plus a binding (what
    `qed translate` writes for C and Python today, `binding.tuml`);
  - reports what it skipped, with source positions;
  - is checked by regenerating from the model and comparing behaviour
    (`qed conform`).
- **Frontends.**
  - `qed-frontend-c` and `qed-frontend-python` are split out of
    `qed-translate`.
  - Next: Rust (with `syn`, for code qed did not generate) and SQL DDL
    (schemas into classes, keys and associations).
  - Then: TypeScript, Java and SystemVerilog, through tree-sitter
    grammars pinned by version. tree-sitter reads every language with one
    runtime, and its grammars are separate crates.
  - Each frontend reads into the subset the model can express, and
    refuses the rest with a reason (as `qed lift` does).
- Frontends can also be WebAssembly components (`qed:frontend`), so a
  team can add a language without changing qed.

## Order of work

1. Split `qed-model` into `qed-ir`, `qed-cnl`, `qed-lexicon` and
   `qed-uml`, behind the same API (re-exports from `qed-model` while
   callers move); the fixed point and all checks unchanged.
2. Move gate invocation from the harness to `qed-gate`.
3. A canonical JSON serializer in `qed-ir`, byte-identical to today's
   output on every fixture.
4. `qed-frontend-api`; C and Python moved behind it.
5. The `Registry` for compiled-in extensions (with step 50.6).
6. WIT worlds for cartridges, frontends and hints; a component runner in
   the harness; conformance tests per world.
7. `serde-tuml` and `#[derive(QedClass)]`, tried on ink's data (step 49).
8. Publishing:
   - crate names reserved;
   - CI `cargo package` and `cargo publish --dry-run` for the published
     set;
   - a release publishes them together, after the maintainer's approval
     (as every release).

## Not planned

- A single crate with everything behind features.
- Run-time loading of Rust libraries.
- Plugins that change the grammar.
- Plugins that bypass the gate.
