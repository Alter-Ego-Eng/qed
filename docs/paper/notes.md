# Paper notes

The paper draft is [`qed.tex`](qed.tex), with bibliography
[`references.bib`](references.bib). Build it with `make` in `docs/paper`
(pdflatex + bibtex through latexmk). The PDF is not committed. It goes to arXiv
once qed has good scores on known benchmarks.

Working notes for the paper on qed. Add to them as the work goes on; record
decisions with their date and reason.

## Working title

qed: verified models as the interface between LLMs and engineering artifacts.

## Claims to support (each needs evidence)

1. LLMs produce correct artifacts more reliably and more cheaply by editing a
   compact, grammar-constrained, verified model than by writing the artifacts
   directly. Benchmarks: correctness, tokens, round trips.
2. Returning all verifier diagnostics at once, structured with fix hints,
   reduces round trips. No published ablation exists, so this is a contribution.
3. A controlled natural language keeps models readable by non-developers without
   losing determinism. A user study is needed: protocol and materials in
   `docs/study/protocol.md` (2026-12-08), not yet run.
4. Deterministic generation plus self-hosting yields reproducible artifacts and a
   trustworthy toolchain. Fixed-point evidence.
5. One mechanism (profile + Lean rules + cartridge) carries over to other
   engineering domains. Case studies.
6. Reviews are visual and synthetic: people judge a change faster and more
   accurately from sentences and one merged coloured diagram than from a text
   diff. A review study is needed (time, defects found).
7. qed is faster than the alternatives during build: parse, gate and generate
   in less time than an LLM rewriting the code, or than template frameworks.
   Wall-clock benchmarks per step.
8. The generated code uses resources well: time, CPU, RAM, disk and bandwidth
   (binary size, allocations, latency, image size), compared with code an LLM
   writes directly and with other generators.
9. QA gives stronger safety guarantees by design: what the gate proves
   (ranges, overflow, reachability, contracts) holds for every generated
   target, which tests alone do not show. Mutation and fault-seeding evidence.
10. qed lifts every edit of generated code that some model could have
    produced, checked by the lens laws (no patch for consistent code;
    regenerating gives the edited code byte for byte), and says why it
    refuses the rest. No source found lifts *behavioural* code edits (guards,
    effects, ranges) into model patches (`docs/research/reverse-engineering.md`).
    Evidence: a lifting benchmark, scripted edits per cartridge.

The user's criterion over all of these (2026-12-08): qed must be a better
engineering experience than the state of the art.

## Related work

See [the bibliography](../research/llm-model-driven-generation.md). Gaps it found
that qed can fill:
- proof-assistant gating of LLM-edited engineering models
- an all-errors versus first-error ablation
- the token ratio of a model to its generated code
- patching versus regenerating a model
- an LLM-era comprehension study of a controlled natural language

## Decision log

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-07 | Rust parses `.tuml`; Lean receives IR JSON | One grammar; Lean focuses on semantics |
| 2026-12-07 | Proofs from day one; no Mathlib | Trust; build time |
| 2026-12-07 | Self-hosting from day one (seed, then fixed point) | Trust in the toolchain; dogfooding |
| 2026-12-07 | Controlled natural language for models, NRL-inspired, one canonical spelling | Readability for non-developers; determinism |
| 2026-12-07 | No mixing of `and`/`or` without parentheses | Unambiguous for humans |
| 2026-12-07 | Externally tagged unions in the IR JSON | Matches Lean's derived instances; no custom code |
| 2026-12-07 | Cartridges as Rust crates in an explicit registry | Determinism; auditability |
| 2026-12-07 | Any engineering domain through profile packs | Product scope |
| 2026-12-07 | S1 fixed point reached: the generated IR regenerates itself byte for byte | Self-hosting evidence |
| 2026-12-07 | Name: `qed` is taken on crates.io (compile-time assertions); proposed package `qed-cli`, binary `qed`, libraries `qed-*` | Availability |
| 2026-12-07 | Gate = spec (`Prop`) + checker reporting every violation + soundness theorem, per rule family, through one `report` combinator | One lemma reduces each proof to a per-element lemma; all problems in one pass |
| 2026-12-07 | Typing as an inductive relation `HasType`; `infer` proved sound against it | The spec says what typing means instead of repeating the checker |
| 2026-12-07 | Suppress the reachability cascade while `SM.Initial` fails; soundness still proved | Root causes first (AutoVerus, FeedbackEval); fewer tokens for the LLM |
| 2026-12-07 | Messages quote the model's own sentences and words, not IR names | Same text works for non-developers and for LLM repair |
| 2026-12-07 | First self-hosted metamodel change: `Diagnostic.hint` added in `qed.tuml`, regenerated by `qed gen self` | Dogfooding evidence |
| 2026-12-07 | Patches reuse the model's declarations; `Add` merges into existing elements; `Replace` in place; `Remove` with items written as in the model | No second language to learn (LLM or person); smallest grammar |
| 2026-12-07 | Apply on the syntax tree, then resolve the whole model and run the gate; write only on success | A patch can never leave a dangling reference or a rejected model on disk |
| 2026-12-07 | Not-found errors list the existing targets | One repair round instead of a guess-and-check loop |
| 2026-12-07 | One grammar definition in Rust, exported as EBNF/GBNF/Lark; vocabulary mode restricts removal and replacement targets | Research: identifiers in scope matter more than the CFG alone (Wang et al.; Agrawal et al.) |
| 2026-12-07 | Markdown presentation is layout in the lexer (not a text pre-pass, not the generators); strict errors for markers inside words or unbalanced; free heading titles rejected | LLMs write Markdown naturally; positions stay exact; nothing can leak into names; `qed fmt` must never drop content a person wrote |
| 2026-12-07 | Gate rule `S.Identifier` | Defence in depth: IR from other tools cannot carry markup into generated names |
| 2026-12-07 | Descriptions on every element as `>` lines, verbatim Markdown, a black box for the gate and generators (comments, SQL `COMMENT`, tooltips) through escaping helpers | UML comments; being readable by people is a goal; free text must never inject code into targets |
| 2026-12-07 | `qed context --detail structure\|summary\|full` | The model (plus requirements and platform settings later) is the whole LLM context; fewer tokens when descriptions are not needed |
| 2026-12-07 | Review diffs are element by element (keyed by IR identifier), shown in the language itself, with Mermaid class/state diagrams before and after; projections are read-only and deterministic; model text is escaped for Mermaid and Markdown | People review models, not generated code; a diff in the reader's own words; a diagram must never be broken or injectable |
| 2026-12-07 | Diagnostics keep model-level element IDs from Lean; the harness adds source locations from a source map computed on the syntax tree (into the patch for patched elements), with text/JSON/Markdown formats | Lean stays independent of concrete syntax; repair needs the exact place; the Markdown form quotes the offending sentence |
| 2026-12-07 | Generated domain logic is a pure module (`model.rs`: types, rules, one method per event), separate from storage and HTTP | Reviewers read it next to the model; it is unit-testable; the same translation serves qed's own crates (self-hosting) |
| 2026-12-07 | Cartridges emit rustfmt-clean code by reproducing rustfmt's layout rules, instead of running rustfmt | Output must not depend on the installed rustfmt version (determinism); a test checks it against rustfmt |
| 2026-12-07 | Rules are checked after effects, inside the transaction that stores the change; refusals name the model element (rule id, transition id) | Diagnostics at run time point to the model, as the gate's do at design time |
| 2026-12-07 | The PSM is a self-hosted metamodel (`psm.tuml`); lowering is Rust, but its result is checked by a Lean platform gate (auth, secrets, TLS, keys, routes, replicas) | Security by design must be verified on the output, not trusted from the transformation; a profile cannot weaken it silently |
| 2026-12-07 | Objects with a state machine get event operations and no delete | A life cycle ends in a final state; deleting would bypass it |
| 2026-12-07 | qed is stricter than UML on conflicting transitions (UML 2.5.1 §14.2.3.9.3 leaves the choice open) | Generated code must not depend on an arbitrary choice |
| 2026-12-07 | Priority on safety-critical engineering (embedded, hardware, systems) over more web stacks | qed's audience; the value of a proved gate is highest where failures are dangerous |
| 2026-12-07 | Integer ranges in the language (`from 0 to 1200`, `initially 0`), proved by the gate: effects stay in range under the condition's facts; no 32-bit overflow | Fixed-width types and MISRA need bounds; proving them on the model removes a class of run-time faults before code exists |
| 2026-12-07 | Range analysis is intervals plus facts from `and`-joined comparisons with numbers; rules (relational) are not used | Simple, decidable and proved sound without Mathlib; a refusal asks the modeller to state the needed condition, which reviewers then see |
| 2026-12-07 | Embedded C: every calculation in `int32_t`, named before the cast back (MISRA 10.8), single exit, final `else`, transactional copy, ids in comments | Regular code that a MISRA checker accepts with one documented advisory deviation; traceability from requirement to code |
| 2026-12-07 | One model, two safety-critical targets: C firmware and SystemVerilog RTL from the same proved model; registers sized from ranges; rules become SVA assertions; package names qualified (Yosys lacks imports) | Shows the profile/cartridge split on very different targets; the gate's proofs justify truncation in both; assertions carry the model's properties into simulation and formal tools |
| 2026-12-07 | After hardware, favour Rust targets (WebAssembly components, `no_std`) over Python/TypeScript/Java; keep axum for microservices | The user's focus: mission-critical, resource-friendly, fast Rust; axum's tower ecosystem suits microservices |
| 2026-12-07 | Agent integration as MCP server + one instructions source (skill, AGENTS.md, GEMINI.md) + a guard hook, no RAG; qed's own repository uses it, pinned | Agents differ in plugins but share MCP and instruction files: one server and one text keep their behaviour identical. The guard turns "never edit generated code / models as text" from advice into a refused action with the right tool named. Deterministic context (`qed context`, vocabulary grammars) replaces retrieval. Dogfooding finds rough edges first; a pinned copy keeps the agent's tools working while qed itself is mid-change |
| 2026-12-07 | Editor support generated from a language metamodel (`model/self/language.tuml`): the words and their roles are computed from the grammar, checked by a Lean language gate (canonical spelling, openers capitalised, type words = IR built-in types), and printed as TextMate grammar and editor settings | Syntax colouring and editor settings cannot drift from the parser; the gate ties the surface language to the IR, so a new built-in type without a word (or a word without a type) fails CI. Quick fixes come from the parser's expected sets and the model's names, so an editor proposes only valid text and new terms |
| 2026-12-07 | Action-language evolutions: (1) bounded collections and text with stated maximum sizes, folds in Lean, proved like ranges; (2) bridges: external operations with typed contracts, bound per target to libraries (serde), every call checked against the contract; (3) library models: action-language operations proved against their contracts, read through their contracts only | Extends what models can say (iteration, aggregation, text, I/O, formats) without turning the action language into general code: every construct stays one readable sentence, bounded, with a Lean semantics and gate rules; external code enters only through contracts the gate checks at each call, and proved library code is read as contracts, keeping the context small |
| 2026-12-07 | Step 11.1 choices: `contains` only for texts (no list membership); quantifiers name their element (`there is a reading of the readings such that …`), read like a parameter, never shadowing an attribute or parameter; list effects read the state from before the event, like `set`; adding is proved never to overflow the maximum from the transition's condition (`R.ListFull`) rather than checked at run time; the new rules live in their own gate module (`Lists`), sum bounds are count × element bounds | Membership on lists made verb agreement and ambiguity awkward in the CNL; naming the element keeps every quantifier one readable sentence and reuses the parameter machinery for typing and bounds; proving room for `add` keeps fixed-size targets free of run-time overflow handling, the same discipline as ranges |
| 2026-12-08 | Step 11.2 choices: lists are stored without a heap on fixed-size targets (C: array + count, helpers as static functions, one bounded loop each, deduplicated by text; no_std: a generated `List<T, N>` with only the operations used, equality on the live values); services store them as SQL arrays with `cardinality` checks and validate sizes, element ranges and text lengths with the rules; `R.ListFull` counts every `add` of one transition; a list without a maximum is a separate target construct, so a target can accept bounded lists and still refuse unbounded ones | Keeps the step-11.1 proof meaningful on every target: the gate proves room, the C code still checks it once (defence in depth, MISRA-friendly); generating only used operations keeps the generated crates clippy-pedantic clean without `allow`s; a construct per kind of list keeps target models declarative instead of hard-coding the rule in cartridges |
| 2026-12-08 | Step 11b choices: an operation is declared with its contract only (`Operation median with values (list of at most 5 integer from 0 to 4095) gives integer from 0 to 4095 or refuses.`); parameter ranges are preconditions, the result range the postcondition; calls are effects (`set the X to the result of NAME with (...) [or refuse]`), never values, so the expression language and its proofs are unchanged; values cross the boundary as 32-bit integers; C binds by the linker (one declared function per operation), no_std Rust by a `Library` trait passed to the event; generated code checks each result against the contract and turns a refusal into the event's refusal; targets that cannot bind yet (SystemVerilog, WIT, services) refuse the model with a reason | The gate proves the model's side (`B.Pre`, `B.Post` for every implementation meeting the contract, proved in Lean), and the run-time check covers the unproved library, so a faulty library cannot break a proved invariant: it is reported as a broken rule and the object is unchanged; keeping calls out of expressions avoids effects inside conditions, which fUML/Alf also keep apart |
| 2026-12-08 | Step 11c choices: a library operation's body is a list of guarded cases (`- VALUE if CONDITION`, `- VALUE otherwise`), a decision table rather than statements; `L.Meets` proves each case's value within the contract by interval bounds narrowed by its own condition and by the negation of the earlier ones (new `refineFalse`, proved sound); `body_meets` is partial correctness (whenever the body decides, it meets the contract), with coverage (`L.Cover`, last case `otherwise`) checked syntactically; bodies see only single-value parameters; generated code calls library operations without run-time checks; LLM context shows only contracts below the full level | Cases keep bodies readable to non-developers and give the prover the path condition of each value for free; negated guards were needed for the most natural tables (clamps, limits), which plain guard narrowing cannot prove; proving totality of evaluation for well-typed expressions is left for later and recorded as such rather than claimed; reading contracts only keeps the context small, which is the point of a library |
| 2026-12-07 | Completion sets from the parser's own probes at the furthest token (as parser combinators report "expected"), not from a separate grammar walk; recovery at column-1 declaration starts | Exact by construction for a non-backtracking parser, one source of truth; the same sets can enrich LLM repair feedback |
| 2026-12-07 | Tools for agents: MCP server + one instructions source (skill, AGENTS.md, GEMINI.md) + plugin/extension packaging with hooks; no RAG | MCP is the interface all agents share; hooks make the patch-only rule enforceable; retrieval would make the context nondeterministic, while models are small and can be sliced deterministically |
| 2026-12-07 | Formal proofs of the generated RTL: invariants (ranges, rules, encodings) by k-induction, lossless casts asserted where each value is computed, covers per transition; yosys-smtbmc directly rather than SymbiYosys, plus a mutation self-test | The gate's proofs about the model are re-proved on the design; the cast checks catch wraps that the transactional rollback would hide from register invariants; no extra tool beyond Yosys and a solver; the mutation guards against vacuous proofs |
| 2026-12-07 | The pump's invariants are 1-inductive | The design keeps them by construction (transactional update), so induction needs no strengthening; a benchmark idea: proof time and inductiveness across models |
| 2026-12-07 | Step 9, the change loop: every round re-applies a whole patch to the unchanged model (not cumulative edits); feedback is the gate's Markdown report with all errors; transcripts without times; recorded sessions replayed through two sources | A source cannot drift the model through partial edits; one round per repair; sessions are golden tests and benchmark inputs |
| 2026-12-07 | Claude source: system prompt = instructions + vocabulary grammar (cached), first user turn = model + change, later turns append the reply unchanged and the feedback | Append-only history keeps the prompt cache and the thinking blocks valid; the repair cost is mostly cache reads, which the benchmark can measure per round |
| 2026-12-07 | The pump bolus session needs 4 rounds; round 3 is refused because the range analysis does not use relational guards | A realistic cost of keeping the gate simple and sound; benchmark: how often LLMs hit it, and whether a hint naming constant bounds removes the round |
| 2026-12-07 | 8e, second increment: the bounded view as a generated metamodel (data) with hand-written logic, as AndroMDA split metafacades; refusals stated in target models; `T.Refuses` makes `choose_total` cover every stored integer. Generating the new metamodel revealed a latent bug in the `self` cartridge (Lean keywords `class`, `attribute` unescaped), fixed with a Lean target model whose reserved words were found by compiling each candidate | Self-hosting finds its own bugs; target models now cover qed's own generator |
| 2026-12-07 | 8e, first increment: target conventions as CNL target models checked by a Lean gate; type choice proved sound and total for 32-bit ranges; cartridges read them, outputs byte-identical. The gate caught a design error at once (WIT type names are also keywords: uniqueness had to be per namespace) | Mapping data proved once for all models instead of trusted per cartridge; regression test is output identity |
| 2026-12-07 | Next (8e): scaffold cartridges from metamodels, as AndroMDA did: metafacades become the bounded view modelled in `.tuml`; namespace properties and mapping files become CNL target models; templates are not adopted (printing stays in Rust) | Proofs of mapping rules once for all models (type holds range, names injective), readable target conventions for safety reviewers, new targets (Ada/SPARK, VHDL) mostly as data; template languages drift into unverified code |
| 2026-12-07 | One `no_std` Rust core for microcontrollers and WebAssembly; the component wrapper is `no_std` too, so it imports nothing (`std` pulled in WASI CLI, I/O and clock imports) | Capability safety by construction: a host grants nothing; one proved core, several deployments; 16 KB instead of 56 KB |
| 2026-12-07 | Cartridges refuse what they cannot generate safely (unranged integers, missing initial values, decimals on embedded) with the element at fault | Better a diagnostic at generation than undefined behaviour on the target |
| 2026-12-08 | Order after step 11: one-pass report and deterministic fixes (13) before visual review (12), then impact and risk (14), interactive views (15), measured comparison (16); release after 12 and 13 | 13 yields the first measured result without an LLM budget (fault injection); the user wants releases with many features |
| 2026-12-08 | Review shows the patch's own operations as prose first, then one merged coloured diagram (three colours); risk as named hazards with counts, never a coloured risk matrix or single score; impact by typed rules, not graph distance | Störrle 2013 (prose beats diff trees), Ohst 2003 (merged diagram), Cox 2008 and Stamatis (matrices and RPNs mislead), Lehnert 2013 (typed rules: precision and recall above 80%; distance: under 20%) |
| 2026-12-08 | Fixes carry rustc-style applicability; only the single plausible fix is applied without asking, and the source is told what was corrected | Unknown names are 43–51% of build errors, about three quarters of them typos (Seo 2014, DeepDelta); applying only unambiguous fixes keeps the change deterministic and reviewable |
| 2026-12-08 | Concrete hints for range rules computed in Rust from the model, after the Lean verdict; not applied automatically | The exact condition saves a repair round; a guard changes behaviour, so a person or the LLM decides |
| 2026-12-08 | Renames and moves found from the change set (same line but for the name, or same line in another owner), followers folded | Patches only add, replace and remove; reviewers read one rename, not a removal, an addition and N edits |
| 2026-12-08 | Step 18, from code to model, before proving the generated code and the LLM benchmark: models recovered from existing projects, edits of generated code lifted into patches. Deterministic tools discover and check; the LLM only proposes patches (abstraction, names) and is a fallback in lifting; a lift is accepted only under the lens laws and the gate; recovered elements carry their evidence and are checked against the code on a ladder | Adoption needs a way in from existing code, and agents and developers edit code anyway. Literature: LLM extraction good but verifier acceptance overstates fidelity (42.3%, VerusEval); LLM regeneration kept 23% of behaviour (AgentModernize); round-trip tools never lift method bodies |
| 2026-12-08 | The gate uses its own JSON module (core library only), with codecs generated by the `self` cartridge | `Lean.Data.Json` imports much of the Lean library: 124 MB, ~70 ms start per call; now 6 MB, `qed check` 3–10× faster |
| 2026-12-08 | Reverse engineering is deterministic: no LLM on the default path, an LLM only as an optional, explicit extra for opaque zones | People and LLMs are the expensive resources; a deterministic lift is reproducible, fast and checkable by lens laws |
| 2026-12-08 | Precision per concept (structure, contract, behaviour, executable); libraries stay abstract; a model is an assembly of loosely coupled concepts | A large codebase and a small self-contained component need different depths; the model must never become a burden |
| 2026-12-08 | Ports instead of the generation gap: separation by files, composition through typed interfaces checked against the model's contracts, a boundary that moves per concept | AndroMDA's subclassing is coherent but needs inheritance (absent in C, Rust, SV), checks signatures only and never moves |
| 2026-12-08 | Concurrent model and code evolution as a three-way merge of patches on element identities; disjoint footprints commute | The foundation for people and agents, or several agents, working at once (patch theory: Darcs, Pijul, Mimram and Di Giusto) |
| 2026-12-08 | Two action languages: the model action language (what the system does) and the metamodel action language (patches and queries over the model), sharing one expression sublanguage | Self-hosting makes the second the first applied one level up |
| 2026-12-08 | Public benchmarks in qed's honest role (agent medium on SWE-bench, generator on VerilogEval), after measuring the deterministic ceiling offline with a frozen protocol | Self-built benchmarks risk overfitting; LLM runs cost money; the deterministic share is worth reporting on its own |
| 2026-12-09 | A module is a model file: `Model Orders, version 1, uses Catalog and the library Stripe.`; elements known only in code are `A Basket is defined in code.` and `Operation place order is defined in code.`; a patch adding a class or operation of the same id makes them precise | The user chose it ("option 1"); an assembly of loosely coupled models mirrors the code's modules, keeps each model small enough to read, and lets precision grow element by element without renaming what refers to it |
| 2026-12-09 | Ports are bridges: an operation defined in code is made a port by a patch giving it a contract; no subclassing of generated code | The contract mechanism (step 11b) already separates generated from hand-written code by files and checks results at run time; AndroMDA's generation gap needed inheritance, a port needs only the interface |
| 2026-12-09 | Rust and C lifted by token scans, not compilers: Cargo targets from `Cargo.toml`; C names resolved in one global namespace, a `.c` definition before a header declaration; tests of a crate without a library, or using `cargo_bin`, depend on the binary's `main`; `Type::f` also depends on `Type` | Fast and dependency-free like the Python scan; the binary rule is the only sound static answer when tests run a process; rules chosen from what Rust and Cargo mean, then checked on the development fifth |
| 2026-12-09 | C++ lifted by the same token scan; a header declaration and its definition joined by qualified name; unbalanced `#if` branches read as alternatives (the last); tests named by a program run (scripts, test executables) counted apart, reached when the change reaches a `main`, reported per depth | Keeps the lift compiler-free and fast; joining by qualified name is what the linker does; reporting program tests apart keeps a coarse rule from inflating the test-level recall |
| 2026-12-09 | Coherence warnings are findings, not doubts: each (`R.Never`, `SM.Never`, `SM.Stuck`, `SM.Progress`) has a theorem that what it reports is true; only `R.InitialRule` refuses (a new object breaking a rule is never meant) | The user asked to invest in model-level validation without noise; a warning a person learns to ignore is worse than none, and the converse of `SM.Exclusive` (sound when silent) is sound when it speaks. Experiment: seed such defects in models and count how many reach generated code or tests otherwise |

## Experiments to run

- token counts: the `.tuml` model versus the generated code, per cartridge
- syntax errors with and without constrained decoding (open-weights and hosted)
- round trips: all diagnostics versus first only; with and without hints; with and without cascade suppression; JSON versus Markdown with quoted source lines
- plain versus Markdown-decorated output from unconstrained LLMs: syntax errors, repair rounds, tokens
- vocabulary-aware patch grammar versus free grammar: rate of out-of-vocabulary removal/replacement targets
- gate latency per round (`qed check` wall time) versus model size
- completeness of the gate: prove or test that each checker reports whenever its specification fails (property tests on random IR)
- patch versus full regeneration on change tasks
- end to end: from the model alone, count the lines of the model vs the generated service and deployment, and the behaviours checked by the end-to-end test that the model implies
- platform gate: seed security defects into PSMs written by an LLM directly (no lowering) and count what the gate catches
- context detail levels: success rate and tokens with `structure`, `summary` and `full` contexts on the same tasks
- non-developer reading study: answer questions from the `.tuml` model and diagrams
- range proofs: on embedded models written by an LLM, how often the gate's `R.EffectRange`/`R.Overflow` catch real overflow defects, and how many repair rounds the hint needs
- WebAssembly: component size and call latency versus a hand-written component; capability surface (imports) of LLM-written components versus qed's
- hardware: area (cells, flip-flops) of qed's RTL versus RTL written directly by an LLM from the same requirements; assertion violations found by simulation in LLM-written RTL that the gate rules out by construction
- embedded: MISRA findings and compiler warnings in qed's C versus C written directly by an LLM from the same requirements
- fault injection (step 13, first results 2026-12-08, `docs/benchmarks/faults.md`): with five reading faults, an oracle repairer needs 5.0 rounds with the first problem only, 1.44 with all at once, 1.02 after `qed fix`; `qed fix` restores 88% of single-fault models, no wrong fix (a declaration-typo guard removed 1%); per-item recovery and names-despite-syntax raised first-report coverage from 38% to 85%. To do: gate faults; mutation operators over the example models (misspelled names, missing cases, overflowing effects, unreachable states, swapped bounds); share repaired by `qed fix` alone; rounds a perfect repairer needs with every problem at once versus the first only; tokens of the feedback
- review study: time and accuracy to spot a seeded defect in a qed review page versus a code diff of the generated artifacts
- concrete gate hints (2026-12-08): in the recorded session `pump-bolus`, round 3 failed because the proposer guarded `the remaining is greater than the amount`, a relation the interval analysis does not use; the generic hint ("add a condition such as …") allowed it. The concrete hint now computed from the model ("if the remaining is at least 50") would have made round 3 pass. Measured (`qed-bench gate`, 34 sites): a literal repairer fixes 33 in one round with concrete hints, 2 with generic hints; the miss was a sum of two attributes. 2026-12-08: the stricter count (no warning left) showed that every guard repair, though accepted by the gate, left two transitions that could both fire: `SM.Deterministic` only refused an unguarded transition with an unguarded rival. The gate now warns (`SM.Exclusive`, sound, outside the spec so that it never refuses a correct model it cannot analyse) and hints the opposite of a part of the rival's condition; all 34 repaired in one round without warnings. A metric that only asks "does the verifier accept it?" overstates repair quality: measure the repaired model against the original. Also: 2026-12-08: the gate now narrows a calculation bounded by a condition as a whole (sound, `known` in `Ranges.lean`), and the hint proposes that condition: 34 of 34
- deterministic ceiling on SWE-bench Verified (step 19; first results 2026-12-08 in `docs/benchmarks/swe-ceiling.md`: top-5 file 71%, FAIL_TO_PASS reached 77% with 6.8% of tests selected, outline a seventh of the gold files' tokens, held-out split, untuned): localisation top-k from the concept graph, impact-set recall of FAIL_TO_PASS and PASS_TO_PASS tests and its size, context tokens against files touched; development split for tuning, held-out split reported once
- agent ablation on SWE-bench: the same agent and LLM with and without qed's tools (resolve rate, tokens); VerilogEval through qed against direct RTL (needs an LLM budget)
- lens law in CI: `lift(gen(M)) = M` for every model in the repository, per cartridge
