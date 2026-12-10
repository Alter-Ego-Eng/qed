# Lift code into models, then prove it

The literature supports a reverse path for qed, but only one built as a hybrid with an honest scope. **Deterministic, idiom-based extractors recover most well-written state machines and data models**: 74 of 100 industrial automotive state machines were fully extracted ([Grosche et al. 2020](https://www.scitepress.org/Papers/2020/97698/97698.pdf)), and Yosys recognises RTL state registers by fixed structural rules ([Yosys FSM docs](https://yosyshq.readthedocs.io/projects/yosys/en/0.40/using_yosys/synthesis/fsm.html)). **LLMs add the abstraction step well, choosing domain concepts and naming and proposing rules, but should not be trusted for relationships or final code.** An extracted behavioural specification captured 92.3% of gold rules, yet code regenerated from it by an LLM kept only 23% of the behaviour ([AgentModernize](https://arxiv.org/abs/2605.17535)). **Passing a verifier is necessary but far from sufficient.** Only 42.3% of verifier-accepted LLM specifications survived semantic checks ([VerusEval](https://arxiv.org/abs/2610.26464)), so qed's Lean gate must be paired with a behavioural oracle against the original code. That oracle exists: back-to-back testing, active automata learning with equivalence checking, which has an industrial record at Philips and Océ ([Schuts et al. 2016](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf); [Smeenk et al. 2015](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/)), and bounded model checkers such as Kani and Yosys EQY. Round-trip engineering is the clearest opportunity. Industrial tools lift only structure, never method bodies ([Sparx EA guide](https://sparxsystems.com/enterprise_architect_user_guide/13.5/model_domains/synchronisingcode.html)). No source found lifts *behavioural* code edits into model patches. Bidirectional-transformation theory, though, already gives the laws such a lifter must obey: hippocraticness, PutGet and least surprise ([Foster et al.](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf); [Cheney et al.](https://groups.inf.ed.ac.uk/bx/2016-JOT-LeastChange.pdf)). qed's byte-reproducible generators, patch language and `qed trace` make it unusually well placed to build a lifter that obeys them and to publish it as a contribution.

Sources are taken from four research notes written on 2026-12-08. Each source carries a verification status: **Opened (full text)**, **Opened (abstract or landing page)**, **Search-verified** (bibliographic data and abstract seen in search results; page not read in full), or **Not opened** (known only from citations or background knowledge; verify before quoting). Numbers are as the authors report them. They were not reproduced.

## Design revision, 2026-12-08: deterministic first, precision per concept

After this report was written, the maintainer fixed the direction. The tables below are read
in that light.

- **Reverse engineering is a deterministic procedure.** The same code, the same lifter version
  and the same mapping file always give the same model, byte for byte. An LLM may be asked, as
  an explicit and optional extra, to turn an opaque zone into model content; its proposal goes
  through the patch grammar, the gate and a back-to-back check against the original code. It is
  never on the default path (rows a7 and b4 become optional), because people and LLMs are the
  expensive resources.
- **Non-intrusive and fast.** The day-to-day lift reads declarations only (a syntax parse, no
  semantic analysis), cached by content hash per concept. The model must never become a burden.
- **Precision is a property of each concept, not of the model.** A model is an assembly of
  loosely coupled concepts, as a codebase is of modules, and each concept sits at its own level:

  | Level | What the model holds | Where it comes from | What it enables |
  | --- | --- | --- | --- |
  | Structure | modules, types, dependencies, interfaces | the deterministic lift | a map of the code, impact, localisation |
  | Contract | operations stated by what they take, give and refuse (qed's external operations) | lifted signatures, plus rules or people | checks at the boundary: generated assertions, tests, bounded proofs |
  | Behaviour | state machines, guards, invariants | an idiom catalogue, or written in the model | the Lean gate, review hazards |
  | Executable | the full action language, code-equivalent (as fUML/Alf) | written in the model | code generation |

  Libraries stay at the structure or contract level for good. A large legacy codebase sits
  mostly at the structure level, with a few concepts made precise where they matter; a small
  self-contained component is executable from end to end. A change's impact is local,
  multi-spot or global according to the dependency graph between concepts.
- **A movable boundary, better than the generation gap.** AndroMDA separated generated
  boilerplate from hand-written code that subclassed it. qed keeps the strict separation by
  files (generated directories are never edited, hand-written ones never touched by the
  generator) but replaces inheritance with *ports*: generated code calls hand-written code
  through a declared interface (a Rust trait, a C header of external functions, a WIT
  interface, an SV module), which works on every target at no run-time cost. The contract
  carries the model's ranges, guards and invariants, checked at the port. The boundary moves
  per concept: hand-written code that matches the idiom catalogue is *promoted* into the model
  by a patch; behaviour the model cannot express is *demoted* to an operation with a contract.
- **Concurrent evolution is a three-way merge of patches.** With a persisted correspondence
  between model and code (the base), a code change is lifted into a patch and merged with the
  model's own patch on element identities; conflicts are exact and reported, never guessed. Two
  patches whose footprints (touched elements and their dependents) are disjoint commute, so
  people and agents, or several agents, can work at once and merge freely. This is the
  foundation for collaboration; patch theory (Darcs, Pijul; Mimram and Di Giusto, *A
  Categorical Theory of Patches*, [arXiv:1311.3903](https://arxiv.org/abs/1311.3903)) is the
  reference to follow.
- **Two action languages.** qed understands a *model* action language (guards, effects and
  operations: what the system does, lowered to code) and a *metamodel* action language (the
  patch language: what is done to the model, over the elements `model/self/qed.tuml` defines;
  queries such as impact, context and trace belong to it too). They share one expression
  sublanguage; because qed is self-hosting, the second is the first applied one level up.
- **qed as the medium between an LLM and a codebase.** On a lifted codebase, `qed context`
  gives an agent the concept map at the structure level, the full text of only the concepts a
  task touches, and the impact set with the tests that cover it, instead of whole files. And a
  person can bypass the LLM altogether by writing the change in the action language as a patch.
- **Deterministic help grows over time.** Repairs (`qed fix`, gate hints) extend to rule-based
  fixes for classes of problems that the gate and the lift recognise, as template-based program
  repair does, but stay deterministic.

## Idiom matching recovers three in four embedded state machines

Static model recovery splits into two families with opposite failure modes. **Pattern-based extraction** normalises the code and then matches a "state variable plus switch plus constant assignment" pattern on control-dependence graphs. It is precise, fast (seconds to minutes) and traceable to source lines. On 286 handwritten automotive C files (147,333 LOC), Grosche, Igel and Spinczyk took 100 ground-truth state machines and **extracted 74 completely and 8 partially**. Fourteen were too complex to analyse and 4 too complex to verify. The method supports neither hierarchical states nor machines spread over several files ([Grosche et al. 2020](https://www.scitepress.org/Papers/2020/97698/97698.pdf)). Their ground-truth definition of a state variable is a global or static variable that is compared with a constant and assigned constants under that comparison. It closely matches the structural rules Yosys's `fsm_detect` uses on RTL: a single flip-flop driver, a mux tree whose leaves are constants or the old state, and use only in constant comparisons. `fsm_extract` then builds the transition table and `fsm -export` writes KISS2 ([Yosys FSM docs](https://yosyshq.readthedocs.io/projects/yosys/en/0.40/using_yosys/synthesis/fsm.html)). **Symbolic and concolic extraction** finds implicit machines but explodes. On Bosch engine-control functions it produced raw models of up to **6,144 states and 19,127 transitions**. Keeping only "pure" literals over state variables, plus 2–12 user constraints, brought them down to readable size, and the authors call the guards otherwise "quickly ... unreadable" ([Said, Quante, Koschke 2018](https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf)). Protocol parsers sit in between: StateLifter's controlled loop analysis reports over 90% precision and recall in about 5 minutes per protocol ([arXiv 2305.13483](https://arxiv.org/abs/2305.13483)).

Data models follow the same pattern. Database reverse engineering established decades ago that **DDL alone misses implicit constraints** (undeclared foreign keys, identifiers, value domains). These have to be mined from application code by pattern search, dependency graphs and slicing ([Hainaut, DBRE 2002](https://staff.info.unamur.be/dbm/Documents/Publications-LIBD/Ouvrages-Web/Database-Reverse-Engineering/DBRE-2002.pdf)). Business-rule extraction from COBOL relies on slicing, which drags in technical statements. Its evaluations are small and judged by experts, for example four IBM experts on 14 programs ([Cosentino et al. 2013](https://core.ac.uk/download/53004721.pdf)). For value ranges, Frama-C's Eva gives **sound** interval over-approximations ([Eva](https://frama-c.com/fc-plugins/eva.html)). Daikon gives tighter but **unsound** "likely" invariants that hold only on observed runs ([Ernst et al. 2007](https://homes.cs.washington.edu/~mernst/pubs/daikon-tool-scp2007.pdf)). The architectural frame for all of this is MoDisco's split of model-driven reverse engineering into **model discovery** (deterministic, per language) and **model understanding** (transformations to useful views) ([Brunelière et al., HAL preprint](https://hal.archives-ouvertes.fr/hal-00534417)). It mirrors the OMG/ISO KDM idea of a language-neutral knowledge model ([ISO/IEC 19506](https://www.iso.org/standard/32625.html)). No static method in the sources recovers hierarchical or orthogonal states reliably, and none measures recall on function-pointer-table machines or Rust `match` on enums.

## LLMs extract well, but verifier acceptance overstates fidelity

The best code-to-model results come from **hybrids in which deterministic tools extract structure and the LLM abstracts**. Semref uses an LLM to refine the output of 10 existing architecture-recovery tools, improving MoJoFM by 118.57% relative ([arXiv 2607.23774](https://arxiv.org/abs/2607.23774)). A MODELS 2026 domain-model extractor feeds *ranked subsets* of code elements to small local models and reports "high F1" on 10 projects ([arXiv 2608.12228](https://arxiv.org/abs/2608.12228)). Pure LLM class diagrams have characteristic defects. Detection-guided repair fixes 100% of unused classes and cycles but only **46% of coupling and relationship defects** ([Liang et al.](https://arxiv.org/abs/2608.28800)). That is a clear signal to derive associations deterministically from field types and foreign keys. The pivotal datum comes from COBOL modernisation. An explicit behavioural-specification graph captured **92.3% of gold rules at 90.2% precision**, yet code an LLM regenerated from it preserved **23%** of business behaviour. In the authors' words, "the bottleneck is code generation, not extraction" ([AgentModernize](https://arxiv.org/abs/2605.17535)). The benchmark is synthetic (8 scenarios). Even so, its split favours exactly qed's design: an LLM extracts into an inspectable model, and deterministic generators produce the code.

Specification inference shows why a formal gate is not enough on its own. "LLM proposes, verifier disposes" works. AutoSpec verifies 79% of programs by gating each decomposed increment with Frama-C/WP ([arXiv 2404.00762](https://arxiv.org/abs/2404.00762)). SpecGen produces verifiable JML for 279 of 385 programs by *mutating* near-miss specifications ([arXiv 2401.08807](https://arxiv.org/abs/2401.08807)). Lemur proves that an untrusted LLM oracle cannot break soundness ([arXiv 2310.04870](https://arxiv.org/abs/2310.04870)). But **only 42.3% of 13,716 verifier-accepted Verus artefacts passed all three semantic checks**, and the same audit found 36 candidate defects in 61 *reference* contracts ([VerusEval](https://arxiv.org/abs/2610.26464)). LLM-as-a-judge misses 26% of the failures an executable evaluator catches ([Verus-SpecGym](https://arxiv.org/abs/2605.26457)). LLMs repair wrong invariants only **16%** of the time, against up to 78% for generating them in the first place ([Akhond et al.](https://arxiv.org/abs/2511.06552)). That argues for resampling, mutation or qed's deterministic `qed fix`, rather than LLM repair loops. The validation metrics to borrow are *correctness on the reference* and *discriminative power against mutants*. Postconditions measured this way caught 64 historical Defects4J bugs ([nl2postcond](https://arxiv.org/abs/2310.01831)). Clover adds *three-way consistency* among code, annotations and docstrings, with zero false positives on adversarial cases ([arXiv 2310.17807](https://arxiv.org/abs/2310.17807)).

Behavioural extraction is most mature for protocols, and the validation there is always the implementation. ProtocolGPT reports over 90% precision on state machines inferred from implementation source by retrieval ([arXiv 2405.00393](https://arxiv.org/abs/2405.00393)). AUTOSPEC extracts from RFCs with an LLM *once* and then refines against a real implementation. After that, test generation needs no LLM, which mirrors qed's architecture. It recovers 92.8% of client message types and reaches 81.5% acceptance ([arXiv 2511.17977](https://arxiv.org/abs/2511.17977)). Code-to-prose is the least trustworthy direction. Hallucination detection in code summaries tops out at **73% F1**, using a static entity trace the LLM must justify ([ETF, ACL 2025](https://arxiv.org/abs/2410.14748)). An agentic code-to-requirements study concluded that LLMs could not reliably produce high-quality requirements ([Korn et al. 2026](https://arxiv.org/abs/2606.25550)). The sources contain **no measured precision and recall for LLM state-machine extraction from embedded C**, and no token or dollar cost per KLOC for model extraction.

## Automata learning and equivalence checking close the loop, slowly

Dynamic inference supplies the behavioural oracle the gate lacks. **Active Mealy-machine learning** (L*, TTT, L#) is mature in open tools: LearnLib (Java, Apache-2.0) and AALpy (Python, MIT) ([LearnLib](https://learnlib.de/); [AALpy](https://github.com/DES-Lab/AALpy)). L# has a Rust prototype ([Vaandrager et al., TACAS 2022](https://link.springer.com/chapter/10.1007/978-3-030-99524-9_12)). Its industrial record is directly on qed's ground. At Philips, models learned from a legacy power-control service and its refactoring were compared with mCRL2 equivalence checking. Counterexamples exposed differences until the two were equivalent. The cost is sobering: **8 states and 43 transitions took about 9 hours, single queries about 10 s, and the adapter about 8 hours to write** ([Schuts, Hooman, Vaandrager 2016](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf)). Océ's engine status manager reached **77 inputs and 3,410 states with about 60 million queries**. Existing conformance-testing methods found no counterexamples until the authors added Lee–Yannakakis adaptive distinguishing sequences. They then built a model from the source code and showed it equivalent to the learned one ([Smeenk et al. 2015](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/)). The bottleneck is always the **equivalence oracle and the hand-built input abstraction (the mapper)**, not the learning algorithm. Security work shows that the learned models can be reviewed by humans and that model checking them finds real flaws, in TLS ([de Ruiter & Poll 2015](https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/de-ruiter)) and SSH ([Fiterău-Broştean et al. 2017](https://www.cs.ru.nl/~erikpoll/papers/spin2017.pdf)).

qed's guarded transitions over bounded integers fall in the hard case. Register-automata learners (SL*, SLλ in RALib) document only *equality* theories ([RALib](https://github.com/LearnLib/ralib)), which is too weak for `when level > 80`. Passive EFSM inference does yield threshold guards. MINT infers them with off-the-shelf classifiers ([Walkinshaw et al. 2016](https://eprints.whiterose.ac.uk/92919/)), and GK-tail with Daikon ([Lorenzoli et al. 2008](https://plse.cs.washington.edu/daikon/pubs/LorenzoliMP2008-abstract.html)). But such guards hold only on the observed traces. Log miners (Synoptic, CSight, Texada) produce confidence-scored temporal rules that map onto CNL rules ([Synoptic](https://github.com/ModelInference/synoptic); [Texada](https://plse.cs.washington.edu/daikon/pubs/LemieuxPB2015-abstract.html)). For proof-grade conformance up to bounds, Kani checks Rust harnesses with contracts and assertions ([Kani](https://model-checking.github.io/kani/)). EQY drives Yosys equivalence checking with partitioning ([EQY](https://yosyshq.readthedocs.io/projects/eqy/en/latest/)). The ioco theory covers implementations that may refuse inputs or behave nondeterministically, such as services ([Tretmans 2008](https://link.springer.com/doi/10.1007/978-3-540-78917-8_1)). Gate-level netlist FSM extraction (RELIC, REFSM) cannot identify counters ([arXiv 2311.10273](https://export.arxiv.org/pdf/2311.10273)). That is one more sign that counters belong in qed integer attributes, not in unrolled states.

## Nobody lifts behavioural code edits into model patches yet

Round-trip engineering has been called "a very difficult problem to solve in general", realised "only to a limited degree in tools" ([Sendall & Küster 2004](https://ris.uni-paderborn.de/record/8393)). Generators are partial and non-injective, so lifting has to choose among several model changes ([Hettel et al. 2008](https://eprints.qut.edu.au/15331)). Industrial practice confirms how limited it is. Enterprise Architect synchronises structure but **not method bodies** ([Sparx EA](https://sparxsystems.com/enterprise_architect_user_guide/13.5/model_domains/synchronisingcode.html)). Rhapsody round-trips a changed operation signature as delete plus create, which loses identity ([IBM APAR PM89424](https://www.ibm.com/support/pages/apar/PM89424)). The escape hatches, protected regions and the generation-gap subclass, avoid lifting altogether ([Greifenberg et al. 2015](https://arxiv.org/abs/1509.04498); [Fowler](https://www.martinfowler.com/dslCatalog/generationGap.html)). Generation gap needs inheritance, which C, SystemVerilog and no_std Rust do not offer, and it lets unverified code bypass the gate. Edits to generated code happen in practice. In industrial automation, **merely identifying them required substantial pre-processing** ([Jongeling et al., MODELS 2021](https://www.es.mdu.se/pdf_publications/6253.pdf)). The nearest current work, JDomInO (August 2026), pairs deterministic Java generation from a DDD model with a reverse path that reconstructs the whole model. That path is state-based, and the abstract does not say how it handles edits outside the metamodel ([arXiv 2608.05612](https://arxiv.org/abs/2608.05612)).

Bidirectional-transformation theory supplies the missing correctness criteria. In lens terms, generation is `get` and lifting is `put`. **PutGet** requires that regenerating from the lifted model reproduces the edited code ([Foster et al.](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf)). **Hippocraticness** requires that consistent code yields no patch ([Stevens](https://www.inf.ed.ac.uk/publications/report/1209.html)). **Least change alone cannot determine** the right lift, so ambiguity must be handled by a stated policy ([Cheney et al. 2017](https://groups.inf.ed.ac.uk/bx/2016-JOT-LeastChange.pdf)). Delta and edit lenses operate on *changes* rather than states, which preserves element identity ([Diskin et al. 2010](https://gsd.uwaterloo.ca/sites/default/files/ICMT10_0.pdf); [Edit Lenses](https://dx.doi.org/10.1145/2103656.2103715)). That is exactly the type of a function from `git diff` hunks to qed patches. Triple graph grammars contribute the correspondence model that makes synchronisation incremental ([Giese & Wagner 2009](https://link.springer.com/content/pdf/10.1007%2Fs10270-008-0089-9.pdf)). KBX derives the reverse direction from the forward one and generates a verified synchroniser in K. It reports 82.8% less development effort, but it is an unreviewed preprint ([arXiv 2404.18771](https://arxiv.org/abs/2404.18771)). Benchmarx shows the backward direction is inherently harder because of ambiguity ([Anjorin et al.](https://josh-hs-ko.github.io/manuscripts/SoSyM20.pdf)). For review, the established presentation is the reflexion model, which reports convergences, divergences and absences ([Murphy et al. 1995](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html)). SiLift, held from the earlier differencing research, recognised user-level edit operations at 100% for UML with persistent IDs ([Kehrer et al. 2011](https://www.uni-marburg.de/de/fb12/arbeitsgruppen/swt/publikationen/dateien/2011/kkt11.pdf)). qed's patches are already such operations.

## Implications for qed's design

The three pipelines below share one principle that every opened source supports. **Deterministic tools produce and check, the LLM only proposes patches, and every accepted element carries its evidence.** In the tables, **[S]** marks a step taken from a cited source and **[I]** marks this report's inference: plausible, but not tested anywhere in the literature read. Layer names follow the project's convention.

### (a) Bootstrapping a model from an existing project

| # | Stage | What qed does | Basis |
|---|---|---|---|
| a1 | Discovery (harness loop, new reverse cartridges) | One deterministic *discoverer* per input language emits qed IR fragments with a source span per element, keeping MoDisco's split between discovery and understanding. qed IR plays KDM's role; adopting KDM itself is unnecessary. | [S] [MoDisco](https://hal.archives-ouvertes.fr/hal-00534417), [KDM](https://www.iso.org/standard/32625.html); [I] IR instead of KDM |
| a2 | C/C++ state machines | Normalise, then match a *pattern catalogue*: switch on state, if-chains, state variable assigned constants under a comparison. Report "not matched / too complex" per candidate. Expect roughly 75% full recovery on idiomatic code. Emit flat machines only. | [S] [Grosche 2020](https://www.scitepress.org/Papers/2020/97698/97698.pdf); [I] flat-only, function-pointer tables untested |
| a3 | Rust | The same catalogue on MIR or syntax: `match` on enum, state field assigned enum literals. | [I] no source measures this |
| a4 | SystemVerilog/Verilog | Run Yosys `proc; fsm_detect; fsm_extract`, export KISS2 or JSON, and map `$fsm` cells to `.tuml` machines. Counters become integer attributes. | [S] [Yosys docs](https://yosyshq.readthedocs.io/projects/yosys/en/0.40/using_yosys/synthesis/fsm.html), [REFSM limits](https://export.arxiv.org/pdf/2311.10273); [I] mapping |
| a5 | SQL and services | Parse DDL (types, CHECK, FK), then mine joins and validation code for implicit associations and identifiers. Propose these as patches, not facts. For services, LLM refinement over a deterministic dependency or architecture graph. | [S] [Hainaut](https://staff.info.unamur.be/dbm/Documents/Publications-LIBD/Ouvrages-Web/Database-Reverse-Engineering/DBRE-2002.pdf), [Semref](https://arxiv.org/abs/2607.23774), [ArchAgent](https://arxiv.org/abs/2601.13007); [I] ORM annotation mapping |
| a6 | Ranges and guards | Seed integer `range`s from sound interval analysis (Eva for C). Take guards from path conditions restricted to "pure" literals over state variables. Let the user name state variables and bounds with CLI hints. | [S] [Eva](https://frama-c.com/fc-plugins/eva.html), [Said 2018](https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf); [I] feeding Eva into a textual model |
| a7 | Optional LLM abstraction (textual UML patch), only when asked | Send a deterministic skeleton of one bounded context: types, enums, state variables, transition sites, a call-graph slice, ranked to a token budget. The LLM selects domain concepts, names them in CNL, proposes rules and descriptions, and abstracts guards. It never invents associations: those come from a1–a5. | [S] [ranked subsets](https://arxiv.org/abs/2608.12228), [aider repo map](https://aider.chat/docs/repomap.html), [relationship defects](https://arxiv.org/abs/2608.28800) |
| a8 | Incremental gating (Lean gate) | Apply proposals per class or machine and gate each increment. Fix rejections with `qed fix`, then mutation or resampling. An LLM repair round comes last. Majority vote across samples for transitions. | [S] [AutoSpec](https://arxiv.org/abs/2404.00762), [SpecGen](https://arxiv.org/abs/2401.08807), [16% LLM repair](https://arxiv.org/abs/2511.06552), [SpecGPT](https://arxiv.org/abs/2510.14348) |
| a9 | Entity trace | Every model name must map to a code symbol or carry a written justification, ETF-style. Unmapped names are flagged as possible hallucinations. | [S] [ETF](https://arxiv.org/abs/2410.14748) |
| a10 | Optional dynamic evidence | Daikon over attribute snapshots at operation boundaries, and Synoptic/MINT over logs. Results are tagged "observed, unproven" with their trace counts and must be proved later in (c). | [S] [Daikon](https://plse.cs.washington.edu/daikon/), [MINT](https://eprints.whiterose.ac.uk/92919/) |
| a11 | Output | A partial model plus a reflexion report per code region (convergent, divergent, absent) and per-element provenance in the model's descriptions. The bootstrap is treated as lifting from an empty model. | [S] [Murphy 1995](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html), [FSML RTE](https://gsd.uwaterloo.ca/publications/view/75.html); [I] unify with (b) |

### (b) Detecting and lifting direct edits of generated code

| # | Stage | What qed does | Basis |
|---|---|---|---|
| b1 | Detection (harness) | `qed gen --check` regenerates and byte-compares. Because generation is deterministic and canonical, the step Jongeling et al. found expensive costs nothing here. | [S] [Jongeling 2021](https://www.es.mdu.se/pdf_publications/6253.pdf); qed `gen --check` |
| b2 | Attribution | Map each diff hunk to model elements with `qed trace`, which serves as the correspondence model. Current line coverage (C 81–100%, SystemVerilog 87%, no_std Rust 50–87%, per `CHANGELOG.md`) bounds what is liftable. Rust needs higher coverage first. Consider sync-region markers around each guard and effect. | [S] [TGG correspondences](https://link.springer.com/content/pdf/10.1007%2Fs10270-008-0089-9.pdf), [sync regions](https://eprints.whiterose.ac.uk/211860/1/Towards_round-trip_engineering_of_code_fragments_embedded_in_models.pdf); [I] coverage as a precondition |
| b3 | Deterministic inverse (cartridge/codegen) | For each cartridge, an inverse parser of the printer's own idioms recognises in-idiom edits: a changed constant, guard or effect expression, an added enum literal or transition, a rename. It emits candidate patches, including an explicit rename patch so identity survives. Where possible, derive it from the printer rather than writing it by hand. | [S] [KBX](https://arxiv.org/abs/2404.18771), [FSML reverse mappings](https://gsd.uwaterloo.ca/publications/view/75.html), [Rhapsody rename failure](https://www.ibm.com/support/pages/apar/PM89424); [I] printer inversion for C/SV/Rust |
| b4 | Optional LLM fallback (BNF patch grammar), only when asked | Out-of-idiom edits go to the LLM with the model, the trace-scoped code and a may-impact slice as context. Output is constrained to the patch grammar. | [S] [CodePlan may-impact](https://arxiv.org/abs/2309.12499); [I] |
| b5 | Lens laws (harness) | Every candidate must pass **hippocraticness** (regenerate, lift, expect an empty patch), **PutGet** (regenerating from the patched model reproduces the edited code *byte for byte*, or the edit is refused) and the Lean gate. When several candidates pass, rank them and show them all rather than picking "minimal" silently. | [S] [Foster](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf), [Stevens](https://www.inf.ed.ac.uk/publications/report/1209.html), [Cheney](https://groups.inf.ed.ac.uk/bx/2016-JOT-LeastChange.pdf) |
| b6 | Refusal path | Edits that fail b5 are reported as reflexion "divergences" with element IDs. The developer either writes them as model changes or uses a model-declared, typed extension hook. The generation-gap pattern is never the default. | [S] [Greifenberg 2015](https://arxiv.org/abs/1509.04498), [Murphy](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html); [I] typed hook |
| b7 | Review | Show the code diff, the CNL patch, qed's before/after diagram diff, the gate verdict, and the residual regenerated-code diff, which should be empty. Reject concurrent edits to model and generated code in one change at first. | [S] [SiLift](https://www.uni-marburg.de/de/fb12/arbeitsgruppen/swt/publikationen/dateien/2011/kkt11.pdf), [TTC 2026 concurrent F2P](https://ceur-ws.org/Vol-4338/TTC-paper1.pdf); [I] |
| b8 | Agents | The guard hook already blocks agent writes to `generated/`. It could instead route them through b1–b5, so an agent's code edit becomes a proposed patch. | [I] |

A key inference follows from b5. **When PutGet holds byte for byte, the lifted model generates exactly the edited code, so no behavioural re-validation is needed for that edit.** Behavioural checks (c) are needed only for bootstrapped models and for edits accepted "modulo formatting". No source states this. It rests on qed's determinism.

### (c) Validating a recovered or lifted model against the original code

Run the ladder from cheapest to most expensive and stop at the level the profile demands. Each failure becomes a model-referenced diagnostic shaped like a Lean gate failure. Verdicts must be reported at their real strength, for example "conforms up to k extra states and N tests", never as proof unless the check is a proof ([LearnLib equivalence approximations](https://learnlib.de/)).

| Level | Check | Cost | Basis |
|---|---|---|---|
| c1 | Parse, `qed fmt`, Lean gate (well-formedness, soundness) | ms–s | qed; necessary only: [VerusEval 42.3%](https://arxiv.org/abs/2610.26464) |
| c2 | Entity trace complete (a9) | s | [S] [ETF](https://arxiv.org/abs/2410.14748) |
| c3 | Model-derived tests run on the legacy code: event sequences, range boundaries, rule violations, W/Wp-style state covers | s–min | [S] [nl2postcond](https://arxiv.org/abs/2310.01831), [AUTOSPEC](https://arxiv.org/abs/2511.17977); W/Wp papers not opened |
| c4 | Back-to-back differential testing: `qed gen` output vs the original on the same inputs | min | [S] [Schuts 2016](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf), [round-trip correctness](https://arxiv.org/abs/2402.08699); a deterministic back-translation is stronger than RTC [I] |
| c5 | Mutation discrimination: model rules must reject mutants of the legacy code | min | [S] [nl2postcond](https://arxiv.org/abs/2310.01831), [ClassInvGen](https://arxiv.org/abs/2502.18917) |
| c6 | Active learning of legacy *and* generated code, then Mealy equivalence. The *model* supplies the mapper (its thresholds and ranges partition the integer inputs). qed generates the adapter, which took 8 hours by hand at Philips. Runs on CI or `aec`, budgeting millions of queries. | hours | [S] [Schuts](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf), [Smeenk](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/); [I] model-as-mapper, generated adapter |
| c7 | Bounded proof: Kani step-equivalence harness (generated vs legacy step function on symbolic input) for Rust; CBMC for C; EQY or a SymbiYosys miter with k-induction for RTL. Obligations are emitted with the code, as per-generation translation validation. | min–hours | [S] [Kani](https://model-checking.github.io/kani/), [EQY](https://yosyshq.readthedocs.io/projects/eqy/en/latest/); translation validation not opened; [I] harness generation |

Two cautions apply. First, a model that passes c1–c5 can still be too weak, because mined guards and Daikon invariants overfit to the inputs seen. For safety profiles, c7 should be mandatory before an "observed" element loses that tag ([Daikon](https://homes.cs.washington.edu/~mernst/pubs/daikon-tool-scp2007.pdf); [MINT](https://eprints.whiterose.ac.uk/92919/)). Second, learning is only as complete as its equivalence oracle. The Océ case stalled until adaptive distinguishing sequences were added ([Smeenk](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/)). qed should therefore pick test-suite methods deliberately, using the Broy et al. and Lee–Yannakakis items in the table below.

## Open research gaps

These are possible paper contributions for qed. Each is a gap in the sources read, not a proof that nothing exists.

1. **An edit lens from code diffs to model patches for *behavioural* code** (guards, effects, ranges), with byte-exact PutGet and hippocraticness checked on every lift. The sources found structure-only tools, whole-model reverse paths (JDomInO) and formal lens theory, but no implementation.
2. **A lifter checked by a proof assistant.** A putback whose laws are stated and checked in Lean, against the closest precedents, BiGUL (Agda) and KBX (K).
3. **A lifting benchmark modelled on Benchmarx.** Scripted human and agent edits per cartridge, with expected patches or refusals, scored on hippocraticness, PutGet, least surprise, tokens and wall time. No paper reports tokens or dollars per KLOC for model extraction.
4. **Measured precision and recall of hybrid (pattern plus LLM) state-machine extraction from embedded C and Rust**, compared with Grosche's 74/100 baseline. No LLM study targets embedded or firmware C.
5. **Model-supplied abstractions for automata learning.** Using the recovered model's ranges and thresholds as the mapper, and comparing that with Tomte-style automatic refinement. No source combines LLM- or model-proposed abstractions with active learning.
6. **Sound range analysis feeding a textual model.** No source wires Eva-style intervals into model attributes that a gate then checks.
7. **Static versus dynamic recovery on RTL.** Yosys extraction compared against active learning on Verilator simulations of the same design. The notes flag this as untried.
8. **Why developers and LLM agents edit generated code.** The only empirical item found is a 2015 study design. A field study of agent edits under the qed guard hook would fill it.

## Conclusion

The reverse direction changes what qed's existing pieces mean. `gen --check`, `qed trace` and the patch language were built for forward trust. They turn out to be the drift detector, the correspondence model and the delta language that bidirectional-transformation theory says a lifter needs. Byte-reproducible generation also gives qed a lens law that is checked rather than approximated. That determinism is what separates qed from Rhapsody-style round-tripping and from JDomInO's state-based reverse path. The honest product claim is narrower than "round-trip engineering". qed can lift every edit that some model could have produced and say exactly why it refuses the rest. That claim is testable and publishable.

The evidence also changes where the LLM belongs. In bootstrapping, it should abstract over a deterministic skeleton and never draw relationships. In lifting, it is a fallback, used only after the inverse printer fails. In validation it has no role at all, because LLM judges miss a quarter of failures. The weakest link is not extraction but the behavioural oracle. Budget for generated adapters, model-derived mappers and bounded proofs on CI or `aec`, because the industrial cases show that this is where the hours go.

## Annotated bibliography

Status key: **OF** = opened (full text); **OA-page** = opened (abstract or landing page); **SV** = search-verified; **NO** = not opened. "OA URL" gives an open-access copy where one was found ("none found" otherwise).

### Model-driven reverse-engineering frameworks and standards

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Brunelière, Cabot, Dupé, Madiot, "MoDisco", IST 56(8), 2014 | SV | [HAL preprint](https://hal.archives-ouvertes.fr/hal-00534417) | Discovery/understanding split; discoverers act as reverse cartridges. |
| ISO/IEC 19506:2012 (OMG KDM) | SV | OMG text is free; [ISO page](https://www.iso.org/standard/32625.html) | Language-neutral knowledge model; qed IR can play this role. |

### Static state-machine extraction

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Grosche, Igel, Spinczyk, ICSOFT 2020 | OF | [PDF](https://www.scitepress.org/Papers/2020/97698/97698.pdf) | 74/100 industrial machines fully extracted; pattern catalogue; state-variable definition. |
| Said, Quante, Koschke, MODELSWARD 2018 | OF | [PDF](https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf) | Concolic mining explodes (6,144 states); pure literals and user constraints make it readable. |
| Said, Quante, Koschke, ICPC 2019 / EMSE 2020 | SV | none confirmed | Only controlled experiment on whether extracted machines help developers. |
| Shi, Xu, Zhang, StateLifter, arXiv 2305.13483 | OA-page | [arXiv](https://arxiv.org/abs/2305.13483) | >90% precision/recall on protocol parsers via loop analysis. |
| Somé, Lethbridge, IWPC 2002 | SV | 1999 report [uOttawa](https://www.site.uottawa.ca/~tcl/papers/somestates99/SomeStates99.pdf) (not opened) | Naming-convention state detection. |
| Walkinshaw et al., STVR 18(2), 2008 | SV | none found | User names states; symbolic execution finds transitions. |
| van den Brand et al., Cpp2XMI, BENEVOL 2008 | NO | none found | Early C extraction. |
| Knor et al. 1998; Jiresal et al. 2011; Kung et al. 1994; Sen & Mall 2016; Corbett et al., Bandera, ICSE 2000 | NO | none found | Origins of the pattern and symbolic approaches. |
| DuVarney, Iyer, C Wolf | SV | [Springer PDF](https://rd.springer.com/content/pdf/10.1007/3-540-36135-9_17.pdf) | LTS extraction from C by slicing. |
| Philips BENEVOL 2024 (14 FSMs to Dezyne) | SV | [CEUR](https://ceur-ws.org/Vol-3941/BENEVOL2024_TECH_paper12.pdf) | Legacy C++ machines replaced by models, with equivalence checks. |
| ASML interface-protocol learning, SoSyM 2020 | SV | [SoSyM](https://link.springer.com/article/10.1007/s10270-020-00809-2) (OA status unclear) | 202 components; learned models cannot be guaranteed complete. |
| Hooimeijer et al., Constructive Model Inference, ICSOFT 2022 | SV | [SciTePress](https://www.scitepress.org/PublishedPapers/2022/111457) | Architecture knowledge plus logs at ASML. |

### Data models, constraints and business rules

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Hainaut, *Introduction to DBRE*, 2002; DB-MAIN constraint recovery (DEXA 1998) | SV | [DBRE-2002](https://staff.info.unamur.be/dbm/Documents/Publications-LIBD/Ouvrages-Web/Database-Reverse-Engineering/DBRE-2002.pdf); [core.ac.uk](https://core.ac.uk/download/198246553.pdf) | DDL misses implicit FKs; mine programs. |
| Ernst et al., Daikon, SCP 2007; TSE 2001 | SV | [SCP PDF](https://homes.cs.washington.edu/~mernst/pubs/daikon-tool-scp2007.pdf) | Likely ranges and linear relations; unsound. |
| Sneed & Erdos, IWPC 1996 | SV (secondary) | none found | Seminal slicing-based rule extraction. |
| Cosentino et al., WCRE 2013 | SV | [core.ac.uk](https://core.ac.uk/download/53004721.pdf) | Model-driven COBOL rule extraction; expert-judged. |
| Osaka slicing variant | SV | [PDF](https://sel.ist.osaka-u.ac.jp/lab-db/betuzuri/archive/967/967.pdf) | Exclude technical statements from slices. |

### Hardware and abstraction

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Yosys FSM documentation (v0.40) | OF | [docs](https://yosyshq.readthedocs.io/projects/yosys/en/0.40/using_yosys/synthesis/fsm.html) | Deterministic RTL FSM detection, extraction and KISS2 export. |
| FSMx-Ultra (ePrint 2022/1582); ReIGNN (arXiv 2112.00806); HAL (arXiv 1910.00350); RECUT/REFSM-SAT (arXiv 2311.10273); RELIC-GNN (arXiv 2512.15037) | SV | [ePrint](https://eprint.iacr.org/2022/1582); [arXiv 2311.10273](https://export.arxiv.org/pdf/2311.10273) | Netlist FSM recovery; cannot identify counters. Only needed without source. |
| Frama-C Eva | SV | [plug-in page](https://frama-c.com/fc-plugins/eva.html) | Sound interval ranges for C. |

### LLM code-to-model

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Mancas et al., MODELS 2026, arXiv 2608.12228 | OA-page | [arXiv](https://arxiv.org/abs/2608.12228) | Heuristics plus ranked subsets for small LLMs; template for bootstrap. |
| Liang, Liang, Wang, arXiv 2608.28800 | OA-page | [arXiv](https://arxiv.org/abs/2608.28800) | Relationship defects only 46% repairable. |
| Query2Diagram, arXiv 2604.23816 | OA-page | [arXiv](https://arxiv.org/abs/2604.23816) | Structured JSON output plus a defect checker. |
| Rahmanian, Sami, Yu, review, arXiv 2607.26100 | OA-page | [arXiv](https://arxiv.org/abs/2607.26100) | 64 studies; consistency checking under-studied. |
| Hatahet et al., arXiv 2511.05165 | OA-page | [arXiv](https://arxiv.org/abs/2511.05165) | State machines from C++ by LLM; demonstration only. |
| Semref, ICSE 2026, arXiv 2607.23774 | OA-page | [arXiv](https://arxiv.org/abs/2607.23774) | LLM as refiner of deterministic recovery. |
| ArchAgent, ICASSP 2026, arXiv 2601.13007 | OA-page | [arXiv](https://arxiv.org/abs/2601.13007) | Dependency context improves accuracy. |
| AgentModernize, arXiv 2605.17535 | OA-page | [arXiv](https://arxiv.org/abs/2605.17535) | 92.3% extraction vs 23% LLM regeneration. |
| Agrawal, Das et al., arXiv 2609.22719 | OA-page | [arXiv](https://arxiv.org/abs/2609.22719) | Industrial agentic rule extraction; self-reported. |
| XMainframe (2408.04660); CoSTAR (2609.11332); IBM COBOL-to-Java QA (2507.23356); IBM WCA4Z docs | OA-page | [2609.11332](https://arxiv.org/abs/2609.11332) | Execution-validated training data as a fidelity filter. |
| COBRAIN, ACM 2025; BNP Paribas retro-documentation, ACM; Kalohia, SSRN 2025; Siala & Lano | NO | none found | LLM vs rule-based comparisons. |

### LLM code-to-specification and verifier filtering

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| SpecGen, ICSE 2025 | OA-page | [arXiv 2401.08807](https://arxiv.org/abs/2401.08807) | Mutation repairs near-miss specs without LLM calls. |
| AutoSpec, CAV 2024 | OA-page | [arXiv 2404.00762](https://arxiv.org/abs/2404.00762) | Decompose and gate each increment. |
| nl2postcond, FSE 2024 | OA-page | [arXiv 2310.01831](https://arxiv.org/abs/2310.01831) | Correctness plus mutant discrimination. |
| Lahiri, FMCAD 2024 | OA-page | [arXiv 2406.09757](https://arxiv.org/abs/2406.09757) | Symbolic testing of specifications. |
| Lemur, ICLR 2024 | OA-page | [arXiv 2310.04870](https://arxiv.org/abs/2310.04870) | Soundness with an untrusted oracle. |
| Clover | OA-page | [arXiv 2310.17807](https://arxiv.org/abs/2310.17807) | Three-way consistency, zero false positives. |
| ClassInvGen | OA-page | [arXiv 2502.18917](https://arxiv.org/abs/2502.18917) | Invariants co-generated with tests (C++). |
| Invariant ranking (2310.09342); Kamath et al. (2311.07948); Akhond et al. (2511.06552) | OA-page | [2511.06552](https://arxiv.org/abs/2511.06552) | 78% generation vs 16% LLM repair. |
| AutoVerus, OOPSLA 2025; DafnyBench | OA-page | [2409.13082](https://arxiv.org/abs/2409.13082) | Proofs, not specs; most in ≤3 calls. |
| Verus-SpecGym; VerusEval | OA-page | [2605.26457](https://arxiv.org/abs/2605.26457); [2610.26464](https://arxiv.org/abs/2610.26464) | Acceptance ≠ correctness (42.3%); LLM judges miss 26%. |
| Pei et al., ICML 2023 | NO | PMLR (open) | Early invariant baseline; verify. |

### LLM protocol state machines and code-to-prose fidelity

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| ProtocolGPT | OA-page | [arXiv 2405.00393](https://arxiv.org/abs/2405.00393) | >90% precision from implementation code. |
| ChatAFL, NDSS 2024 | OA-page | [NDSS](https://www.ndss-symposium.org/ndss-paper/large-language-model-guided-protocol-fuzzing/) | Implementation validates the LLM's model. |
| AUTOSPEC (Liu et al.) | OA-page | [arXiv 2511.17977](https://arxiv.org/abs/2511.17977) | LLM once, deterministic tooling after. |
| FlowFSM; SpecGPT; Maklad et al. RAG | OA-page | [2510.14348](https://arxiv.org/abs/2510.14348) | Ensembles reduce hallucinated transitions. |
| ETF, ACL 2025 | OA-page | [arXiv 2410.14748](https://arxiv.org/abs/2410.14748) | Entity tracing; 73% F1. |
| Korn et al., AIRE 2026 | OA-page | [arXiv 2606.25550](https://arxiv.org/abs/2606.25550) | Code-to-requirements not yet viable. |
| SIRNA, FMCAD 2026 | OA-page | [arXiv 2608.00396](https://arxiv.org/abs/2608.00396) | NL rule ↔ implementation rule check via SMT. |
| Liu et al., code hallucination taxonomy, TSE | OA-page | [arXiv 2404.00971](https://arxiv.org/abs/2404.00971) | Taxonomy for diagnostics. |

### Validation by lifting, round trips and context

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| LLMLift (Bhatia et al.) | OA-page | [arXiv 2406.03003](https://arxiv.org/abs/2406.03003) | Lift to a DSL with equivalence proofs. |
| Tenspiler | OA-page | [arXiv 2404.18249](https://arxiv.org/abs/2404.18249) | Small IR makes lifting and proof tractable. |
| Allamanis et al., Round-Trip Correctness, ICML 2024 | OA-page | [arXiv 2402.08699](https://arxiv.org/abs/2402.08699) | PutGet as an automatic oracle for an LLM lifter. |
| SmartC2Rust | OA-page | [arXiv 2409.10506](https://arxiv.org/abs/2409.10506) | Discrepancy feedback loop. |
| Aider repo map; RepoGraph; CodePlan | OF / OA-page | [aider](https://aider.chat/docs/repomap.html); [CodePlan](https://arxiv.org/abs/2309.12499) | Token-budgeted skeletons; may-impact scoping. |

### Active automata learning, tools and industrial cases

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Angluin, Inf. & Comp. 1987 | NO | none found | L* foundation. |
| Isberner, Howar, Steffen, TTT, RV 2014 | SV | none found | Long counterexamples. |
| Vaandrager et al., L#, TACAS 2022 | SV | [arXiv 2107.05419](https://arxiv.org/abs/2107.05419) | State of the art; Rust prototype. |
| LearnLib; AALpy | OF | [LearnLib](https://learnlib.de/); [AALpy](https://github.com/DES-Lab/AALpy) | Learners and equivalence oracles, permissive licences. |
| Vaandrager, "Model Learning", CACM 2017 | NO (403) | CACM site (free to read, expected) | Canonical survey. |
| Smeenk et al., ICFEM 2015 | OA-page | [project page](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/) | 3,410 states, 60M queries, ADS oracle. |
| Schuts, Hooman, Vaandrager, iFM 2016 | OF | [PDF](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf) | Legacy vs refactored equivalence; cost figures. |
| de Ruiter & Poll, USENIX Sec 2015 | OA-page | [USENIX](https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/de-ruiter) | Learned models reviewable; flaws found. |
| Fiterău-Broştean et al., SPIN 2017; CAV 2016 | SV | [SPIN PDF](https://www.cs.ru.nl/~erikpoll/papers/spin2017.pdf); [FJV16](https://sws.cs.ru.nl/publications/papers/fvaan/FJV16/) | Learning plus model checking; TCP mapper. |
| Aarts, de Ruiter, Poll, SECTEST 2013 | SV | [PDF](https://www.cs.ru.nl/~erikpoll/papers/emvlearning_sectest13.pdf) | Small reactive components learn cheaply. |
| Ali, Sun, Zhao, survey, arXiv 1901.01910 | OA-page | [arXiv](https://arxiv.org/abs/1901.01910) | Survey. |
| Radboud Automata Wiki | SV | [site](https://automata.cs.ru.nl/) | Benchmarks for a learned `.dot` → `.tuml` importer. |

### Data-guarded learning and passive mining

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Cassel, Howar, Jonsson, Steffen, FAoC 2016; SEFM 2014 | SV / NO | none found | Register automata: closest formal class to qed machines. |
| Dierl et al., SLλ, TACAS 2024; RALib | NO / OF | [RALib](https://github.com/LearnLib/ralib) | Equality theories only, per README. |
| Aarts et al., Tomte (FMSD 2015; ICTAC 2015) | NO | none found | Abstraction refinement for data thresholds. |
| Walkinshaw, Taylor, Derrick, MINT, EMSE 2016 | SV | [White Rose](https://eprints.whiterose.ac.uk/92919/) | Classifier-inferred threshold guards. |
| Lorenzoli, Mariani, Pezzè, GK-tail, ICSE 2008 | SV | [abstract](https://plse.cs.washington.edu/daikon/pubs/LorenzoliMP2008-abstract.html) | k-tails plus Daikon guards. |
| Biermann & Feldman 1972; Ammons et al. POPL 2002; Perracotta ICSE 2006; Synoptic FSE 2011 | NO | [Synoptic repo](https://github.com/ModelInference/synoptic) (OF) | Passive FSM and temporal-rule mining. |
| Lemieux et al., Texada, ASE 2015 | SV | [abstract](https://plse.cs.washington.edu/daikon/pubs/LemieuxPB2015-abstract.html) | Confidence-scored LTL rules. |

### Conformance and equivalence

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Tretmans, ioco tutorial, LNCS 4949, 2008 | SV | none found | Conformance for nondeterministic services. |
| Chow 1978; Fujiwara 1991; Lee & Yannakakis 1994; Peled, Vardi, Yannakakis 1999 | NO | none found | Complete test suites, ADS, black-box checking. |
| Kani | OF | [site](https://model-checking.github.io/kani/) | Rust bounded proofs; step-equivalence harnesses. |
| EQY | OF | [docs](https://yosyshq.readthedocs.io/projects/eqy/en/latest/) | RTL equivalence with partitioning. |
| Clarke, Kroening, Lerda, CBMC 2004; Pnueli et al. 1998; Necula 2000 | NO | none found | C bounded checking; translation validation. |

### Round-trip engineering, bidirectional transformations and co-evolution

| Source | Status | OA URL | Relevance to qed |
|---|---|---|---|
| Sendall & Küster 2004 | SV | [record](https://ris.uni-paderborn.de/record/8393) | Scope RTE to a declared fragment. |
| Hettel, Lawley, Raymond, ICMT 2008 | SV | [QUT ePrints](https://eprints.qut.edu.au/15331) | RTE for partial, non-injective transformations. |
| Antkiewicz & Czarnecki, MoDELS 2006 | SV | [PDF](https://gsd.uwaterloo.ca/sites/default/files/models06.pdf) | Per-feature reverse mappings; iterative RTE. |
| Greifenberg et al., MODELSWARD 2015 | OA-page | [arXiv 1509.04498](https://arxiv.org/abs/1509.04498) | Catalogue of handwritten/generated integration. |
| RTE of code fragments embedded in models, MODELS-C 2022 | SV | [White Rose](https://eprints.whiterose.ac.uk/211860/1/Towards_round-trip_engineering_of_code_fragments_embedded_in_models.pdf) | Sync regions for guard and effect code. |
| Umple (Badreddin et al. 2014; Lethbridge et al. 2016) | SV | [preprint](https://www.site.uottawa.ca/~tcl/papers/Preprint-Isola2016-Lethbridge-MergingModelingAndProgrammingUsingUmple.pdf) | Avoid lifting by giving code a model slot. |
| IBM Rhapsody APARs; Sparx EA guide; Cameo docs | SV | [APAR](https://www.ibm.com/support/pages/apar/PM89424); [EA](https://sparxsystems.com/enterprise_architect_user_guide/13.5/model_domains/synchronisingcode.html) | Tools lift structure only; rename breaks identity. |
| Vlissides, *Pattern Hatching*, 1998 | SV (secondary) | none | Generation gap. |
| Foster et al., lenses, POPL 2005 / TOPLAS 2007 | SV | [TOPLAS PDF](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf) | GetPut/PutGet laws. |
| Hofmann, Pierce, Wagner, Edit Lenses, POPL 2012 | SV | none found | Lenses over changes: diff → patch. |
| Diskin, Xiong, Czarnecki, delta lenses, ICMT 2010 / JOT 2011 | SV | [PDF](https://gsd.uwaterloo.ca/sites/default/files/ICMT10_0.pdf) | Identity-preserving delta lifting. |
| Ko, Zan, Hu, BiGUL, PEPM 2016; Ko & Hu, POPL 2018 | SV | [BX school notes](https://zhenjiang888.github.io/pub/bxschool16.pdf) | Putback-first, verified. |
| Schürr, TGG, WG'94; Giese & Wagner, SoSyM 2009 | SV | none found | Correspondence models; incremental sync. |
| Stevens, QVT semantic issues, SoSyM | SV | [Edinburgh report](https://www.inf.ed.ac.uk/publications/report/1209.html) | Hippocraticness. |
| Cheney, Gibbons, McKinna, Stevens, JOT 2017 | SV | [PDF](https://groups.inf.ed.ac.uk/bx/2016-JOT-LeastChange.pdf) | Least change insufficient; least surprise. |
| Anjorin et al., Benchmarx, SoSyM 2020; TTC 2026 | SV | [manuscript](https://josh-hs-ko.github.io/manuscripts/SoSyM20.pdf); [TTC 2026](https://ceur-ws.org/Vol-4338/TTC-paper1.pdf) | Benchmark template; concurrent sync. |
| Zhao et al., KBX, arXiv 2404.18771 | OA-page | [arXiv](https://arxiv.org/abs/2404.18771) | Derive reverse from forward; verified synchroniser. |
| Xiong et al., ASE 2007 | NO | none found | Synchronisers derived from ATL transformations. |
| Kehrer, Kelter, Taentzer, SiLift, ASE 2011 | OF (earlier research) | [PDF](https://www.uni-marburg.de/de/fb12/arbeitsgruppen/swt/publikationen/dateien/2011/kkt11.pdf) | Already held; patches are edit operations. |
| Murphy, Notkin, Sullivan, reflexion models, FSE 1995 / TSE 2001 | SV | [FSE 95](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html) | Convergence/divergence/absence report. |
| Jongeling et al., MODELS 2021 | SV | [PDF](https://www.es.mdu.se/pdf_publications/6253.pdf) | Manual edits to generated code are real and hard to identify. |
| Zhang et al., JDomInO, arXiv 2608.05612 | OA-page | [arXiv](https://arxiv.org/abs/2608.05612) | Closest current comparison point. |
| MODELS 2015 empirical study design | SV (snippet) | [ResearchGate](https://www.researchgate.net/publication/282348653_How_Do_Developers_Solve_Software-engineering_Tasks_on_Model-based_Code_Generators_An_Empirical_Study_Design) | Developers edit generated code ad hoc. |

## Sources to obtain (paywalled)

**Update, 2026-12-10:** a further delivery brought Tretmans, Lee and Yannakakis (1994), Black Box Checking, GK-tail, the Tomte FMSD paper, Howar and Steffen (the LNCS 11026 volume), and the free author copies listed below. A second delivery the same day brought Walkinshaw et al. (STVR 2008) and the Tomte ICTAC 2015 paper. Still missing from this table: Somé and Lethbridge (IWPC 2002; their 1999 report is held) and the low-priority items. [`notes/wanted.md`](notes/wanted.md) is the current list.

**Update, 2026-12-08:** most items below are now held locally. Still missing: the Tomte papers, Walkinshaw et al. (STVR 2008), Howar and Steffen (2018), Lee and Yannakakis, Black Box Checking (only its first page), Tretmans, GK-tail, Somé and Lethbridge, and among the low-priority items Schürr, the TSE reflexion paper, Sneed and Erdos, CBMC (TACAS 2004; the 2006 user manual is held), *Pattern Hatching*, ISO/IEC 19506 and the historical extraction papers other than Bandera. The current list of what is missing is [`notes/wanted.md`](notes/wanted.md); what is held is in [`library.md`](library.md).

Checked against `docs/research/library.md` and `docs/research/notes/wanted.md`. None of the items below is already held. SiLift (ASE 2011) was read in full in the earlier research and is excluded. Items with an author copy already found are not listed: MoDisco (HAL), Hettel et al. (QUT), Smeenk et al. and Schuts et al. (Radboud), MINT (White Rose), Cosentino et al. and Hainaut (core.ac.uk/Namur), the lens, delta-lens, least-change and Benchmarx papers, and the 2022 sync-regions paper. Fetch those for free first. Keep everything in the git-ignored `downloads/` folder.

| Source | Type | Why it matters for qed | Priority |
|---|---|---|---|
| M. Broy, B. Jonsson, J.-P. Katoen, M. Leucker, A. Pretschner (eds.), *Model-Based Testing of Reactive Systems*, LNCS 3472, Springer, 2005 | book | Standard reference for W/Wp/UIO/ADS conformance suites, ioco and automata learning; underpins levels c3 and c6 | high |
| B. Steffen, F. Howar, M. Merten, "Introduction to Active Automata Learning from a Practical Perspective", SFM 2011, LNCS 6659 | book chapter | Mappers, oracles, LearnLib practice; needed to design the generated adapter and model-as-mapper | high |
| M. Hofmann, B. C. Pierce, D. Wagner, "Edit Lenses", POPL 2012, ACM | paper | Formal target for the diff-to-patch lifter (b3–b5) | high |
| H. Giese, R. Wagner, "From Model Transformation to Incremental Bidirectional Model Synchronization", SoSyM 8(1), 2009 | paper | Correspondence-model design for `qed trace` as a lifting map | high |
| Y. Xiong et al., "Towards Automatic Model Synchronization from Model Transformations", ASE 2007 | paper | Deriving the lifter from the forward generator (b3) | high |
| S. Cassel, F. Howar, B. Jonsson, B. Steffen, "Active learning for extended finite state machines", FAoC 28(2), 2016 (and SEFM 2014) | paper | Register automata, the closest formal class to qed's guarded machines; check which data theories are supported | high |
| F. Aarts et al., Tomte papers: FMSD 46(1), 2015; ICTAC 2015 | paper | Automatic abstraction refinement for integer thresholds; baseline for gap 5 | high |
| Said, Quante, Koschke, *Empirical Software Engineering* 2020 (DOI 10.1007/s10664-020-09865-0) and ICPC 2019 | paper | Only controlled experiment on whether extracted state machines help developers; may be OA | high |
| "LLM Vs Rule-Based: The COBRAIN Tool...", ACM 2025 (DOI 10.1145/3756681.3756982) | paper | Only head-to-head LLM vs rule-based extraction found; baseline design for bootstrap | high |
| A. Pnueli, M. Siegel, E. Singerman, "Translation Validation", TACAS 1998 | paper | Per-generation proof obligations (c7) instead of verifying the generators | high |
| N. Walkinshaw, K. Bogdanov, S. Ali, M. Holcombe, STVR 18(2), 2008 | paper | "User names states, tool finds transitions" mode for a6 | medium |
| C. de la Higuera, *Grammatical Inference*, Cambridge UP, 2010 | book | Passive learning (RPNI, EDSM, k-tails) to justify mining choices in a10 | medium |
| F. Howar, B. Steffen, "Active Automata Learning in Practice", LNCS 11026, 2018 | book chapter | Updated industrial lessons for c6 | medium |
| D. Lee, M. Yannakakis, "Testing finite-state machines: state identification and verification", IEEE TC 43(3), 1994 | paper | ADS: the oracle that unblocked the Océ case | medium |
| D. Peled, M. Vardi, M. Yannakakis, "Black Box Checking", FORTE 1999 / JALC 2002 | paper | Learning interleaved with checking of model-derived properties (Lean rules) | medium |
| J. Tretmans, "Model Based Testing with Labelled Transition Systems", LNCS 4949, 2008 | paper | ioco for service and nondeterministic targets | medium |
| D. Lorenzoli, L. Mariani, M. Pezzè, GK-tail, ICSE 2008, ACM | paper | EFSM inference with Daikon guards | medium |
| P. Stevens, "Bidirectional model transformations in QVT", SoSyM 9, 2010 | paper | Hippocraticness and correctness postulates (Edinburgh report may suffice) | medium |
| H.-S. Ko, T. Zan, Z. Hu, BiGUL, PEPM 2016, ACM | paper | Verified putback; template for a Lean-checked lifter (gap 2) | medium |
| J.-J. Somé, T. Lethbridge, IWPC 2002, IEEE | paper | Naming-convention state detection for C/C++ | medium |
| G. Necula, "Translation validation for an optimizing compiler", PLDI 2000 | paper | Practical translation validation | medium |
| BNP Paribas, "LLM-Assisted Retro-Documentation for Legacy COBOL Applications in Banking", ACM (DOI 10.1145/3786170.3788390) | paper | Industrial single vs multi-LLM fidelity; missed implicit rules | medium |
| Siala & Lano, LLM plus abstraction rules for UML from code (venue unknown) | paper | LLM vs rule-based class extraction | medium |
| D. Angluin, "Learning regular sets from queries and counterexamples", Inf. & Comp. 75(2), 1987 | paper | L* foundation, for the paper's background | low |
| M. Isberner, F. Howar, B. Steffen, TTT, RV 2014 | paper | Learner choice for long counterexamples | low |
| T. S. Chow 1978 (W-method); S. Fujiwara et al. 1991 (Wp) | paper | Covered by Broy et al.; originals for citation | low |
| G. Ammons, R. Bodík, J. Larus, "Mining specifications", POPL 2002; Yang et al., Perracotta, ICSE 2006 | paper | Seminal specification mining | low |
| A. Schürr, Triple Graph Grammars, WG '94, LNCS 903 | paper | Original TGG definition | low |
| G. Murphy, D. Notkin, K. Sullivan, IEEE TSE 27(4), 2001 | paper | Journal version of reflexion models (FSE 95 is OA) | low |
| H. Sneed, K. Erdos, IWPC 1996 | paper | Seminal slicing-based rule extraction | low |
| E. Clarke, D. Kroening, F. Lerda, CBMC, TACAS 2004 | paper | C bounded model checking (tool docs may suffice) | low |
| J. Vlissides, *Pattern Hatching*, Addison-Wesley, 1998 | book | Primary source of generation gap | low |
| ISO/IEC 19506:2012 (KDM) | standard | Only if ISO wording is needed; the OMG KDM text is free | low |
| Corbett et al., Bandera, ICSE 2000; Kung et al. 1994; Sen & Mall 2016; Knor et al. 1998; Jiresal et al. 2011; van den Brand et al., BENEVOL 2008 | paper | Historical static extraction; cite only if the paper needs them | low |
