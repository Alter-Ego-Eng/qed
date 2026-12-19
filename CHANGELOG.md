# Changelog

All notable changes to qed. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

New entries are fragments, one file each in `changes/unreleased/<section>/`
(`scripts/changelog.py --print` shows this section with them; they are
joined here at release).

## [0.1.0] - 2026-12-19

### Added

- Step 29a: `qed apply` and `qed change` keep what was written. Declarations
  a patch does not change keep their text; added and replaced declarations
  keep the patch's text; the result is read back and must mean the patched
  model (otherwise the canonical print is written).
- Step 29e (first part): compact comparisons `is between A and B`, `is one
  of A, B`, and their negations, read as the comparisons they stand for and
  kept as written; `qed fmt` keeps a declaration written with them,
  normalising its spacing. Exported grammars and the EBNF have them.
- Step 32a: models that use models. `uses Catalog` brings the types of the
  model `Catalog` (found by name in the same directory) and of what it uses
  into scope, for `qed parse`, `fmt --canonical`, `check` (the gate reads the
  model composed with them) and `gen`. Models in a cycle of uses are read
  together, in passes. Rules of a used class stay in its model. The self
  cartridge imports, re-exports (Rust) and exports (Lean) the packages a
  metamodel holds by value. Roadmap: step 32, modularity.
- Tools never rely on the canonical wording or order of a model: `qed
  apply`, `qed change`, moves, review pages (reworded declarations) and
  `qed fmt` cut a model text at the lines its declarations were parsed on
  and pair them by what they declare. A patch no longer reorders a model
  whose declarations are not in canonical order, nor changes its blank
  lines; a move pastes declarations as written.
- `Move A, B and C to M.` patches (step 32b): classes, enumerations and
  associations move to another model of the directory, created when new;
  the model then uses it, what stays is named by forward declaration, and
  `qed apply` writes both models only if they declare the same elements as
  before and pass the gate. The metamodel was split with it into
  `types.tuml` (types, ranges, parameters) and `machines.tuml` (state
  machines), generated as `types.rs`/`Types.lean` and
  `machines.rs`/`Machines.lean`; `qed.tuml` goes from 409 to 254 lines.
  Generated Lean modules export the rules of the packages they import.
- Step 32b, first package: the expressions of the IR move from
  `model/self/qed.tuml` to `model/self/expressions.tuml` (generated
  `expressions.rs` and `Expressions.lean`, re-exported by `ir.rs` and
  `IR.lean`; review page `model/review/expressions.md`). The move was made
  as text, checked to give the same IR: patches change one model at a time.
  `qed apply`, `qed change`, `qed diff` and `qed fmt` read a model with the
  models it uses, and the gate checks it composed with them.
- Forward declarations: `An Attribute is defined in Qed.` names a type of
  another model, by reference only, so two models need not use each other
  in a cycle (`CodeElement.model` in the IR; the gate accepts references to
  such types; the loader checks the type exists when both are read).
- Step 31a: `no two LIST [such that …] have the same KEY [and the same …]`
  (a new IR kind, `Distinct`, typed by the Lean gate, rendered as
  `List.Pairwise` in generated Lean and `isUnique`-style `forAll` in OCL).
  `SM.Deterministic` is now generated from the rule "transitions are
  deterministic" of `model/self/qed.tuml`, with the same diagnostics. `have`
  is reserved. Roadmap: step 31 (more natural language under one reading,
  with lists and ranges of values, 31c, and the proposals of a survey of
  ACE, Inform 7, PENG, Gherkin and AppleScript, 31d,
  `docs/research/controlled-languages.md`).
- Step 29e (third part): `is positive`, `is empty` (a list without
  elements, a text without characters) and their negations.
- Step 29e (second part): quantifiers may leave out their list (`for each
  place, …`, `there is a road such that …`: the one list of the element's
  class, otherwise an error listing them), `there is no … such that …`, and
  `its NAME` (the element of the innermost quantifier, else the object).
  `its` is no longer rewritten by fixes. Fixed: `the length of the road`
  read as a number of characters when the road has an attribute `length`,
  so its canonical print did not read back.
- Step 29d: canonical form as an option. `qed fmt` keeps accepted phrases
  and normalises the layout; `qed fmt --canonical` writes canonical
  phrases, and `qed fmt --check --canonical` (used by qed's own CI) requires
  them.
- Step 29c: accepted phrases. Twenty phrases of the tolerated table (`is
  greater than or equal to`, `does not exceed`, `is different from`,
  `equals`, …) read as their canonical phrase wherever they stand and are
  kept as written (`Tolerance.accepted` in the language model; `equals` and
  `exceeds` are reserved). `qed check` and the language server give a hint,
  with a quick fix, where the canonical phrase is shorter. The language gate
  checks that an accepted phrase reaches the language in one step
  (`L.Accepted`). Fixes now stop once a line reads.
- Step 29b: meaning-based reviews. `qed diff`, `qed apply --review` and
  `qed change --review` list declarations worded differently but meaning the
  same as **Meaning unchanged**; `--json` has them as `reworded`.
- Text tests: `the code starts with a capital letter`, `… starts with a
  lowercase letter`, `… has only letters and digits` (IR `TextTest`;
  `starts` and `has` are now reserved words): ASCII letters and digits,
  defined once in `QedRules` and evaluated by the gate. Fixed-size targets
  refuse them (`Construct::Text`); services and OCL do not have them yet.
  `S.Identifier` comes from eleven rules of `qed.tuml`, one per kind of
  named element: fourteen gate checks from rules.
- Reachability: `the id of the state is reachable from the initial through
  the transitions from the source to the target` (IR `Reachable`; `through`
  is now a reserved word). The Lean library `QedRules` (hand-written, core
  only) defines `Reaches` and decides it by a search proved sound and
  complete. `SM.Reachable` comes from the rule "every state is reachable" of
  `qed.tuml`, and the gate's hand-written closure is replaced by that search
  (also for `SM.Stuck` and `SM.Progress`): thirteen gate checks from rules.
  OCL export and the generators refuse reachability with the reason.
- Quantifiers over a list of another object: `for each end of the ends of
  the association, …`, `there is a state of the states of the machine such
  that …` (IR `ElementsOf`; OCL `a.ends->forAll(e | …)`). Typed by the Lean
  gate, unknown to its evaluation; services refuse them for now. The self
  cartridge makes a rule's leading quantifiers arguments of its proposition,
  so `S.AssociationEnd` (the rule "association ends name classes", on the
  model's root) still reports each end: twelve gate checks from rules.
- Optional values in conditions: `the nickname is absent`, `the age is
  present`; a comparison that reads an optional value holds only when it is
  present (IR `Presence`; OCL `->isEmpty()` / `->notEmpty()`). The gate
  evaluates them (a new object's optional value without an initial value is
  absent). With them, `S.Multiplicity`, `S.Superclass` and `P.Column` come
  from rules of qed's metamodels: eleven checks in all.
- More gate checks come from rules of qed's metamodels (28c): `SM.Initial`
  and `S.AssociationEnds` (`qed.tuml`), `P.Auth`, `P.Tls`, `P.PrimaryKey`
  and `P.Replicas` (`psm.tuml`, the platform gate); eight in all. Generated
  propositions read enumeration values. `R.InitialRule` leaves a list
  declared `one or more` undecided instead of empty in a new object (a
  `there is` rule over it no longer fails); qed's metamodels declare
  `states`, `ends` and `columns` so.
- Rules of qed's metamodel generate the gate's propositions (28b): the self
  cartridge turns each rule of `model/self/*.tuml` into a decidable Lean
  proposition over the generated structures (per element for `for each`
  rules). `SM.Endpoints` and `SM.FinalNoExit` now check the rules "transition
  ends are states" and "no exit from a final state" of `qed.tuml`; the gate
  fixtures and the gate benchmark give identical results. A reference
  (`reference to State`) reads as the identifier of the object it names, and
  is not followed.
- Navigation down through containment (28a): `the source of the transition`,
  `the milliseconds of the delay of the transition`, on elements named in
  quantifiers over lists of objects and on attributes of a class type
  (`Member` in the IR). Typed by the Lean gate (the attribute of the object's
  class or a superclass); its value is unknown to the range analysis. OCL
  writes and reads it as `t.source`. Services refuse it until step 28d. The
  roadmap gains step 28 (navigation, moved ahead by the maintainer's
  decision): rules of qed's own metamodels generating the gate's structural
  checks.

- `the largest of the readings`, `the smallest of the readings` (27e) on lists
  of integers with a range; an empty list has the lowest (highest) value of the
  range, stored in the IR (`Extreme.empty`) so that every semantics agrees.
  Proved by the Lean gate's range analysis (`extremeVals_bounds`) and kept by
  the procedure refinement (`Pick`); embedded C as a loop with ACSL contracts,
  no_std Rust as list methods, SystemVerilog as a tournament of comparisons
  (n², not 2ⁿ), services with `iter().max()`; OCL `->max()`/`->min()`. The
  sampler gains a `peak`, the largest reading of the window last checked.

- Time in state machines (27c): `- after 30 seconds, Raised becomes Quiet if …`.
  Durations in milliseconds, seconds, minutes or hours (at most 100 hours),
  printed in the largest exact unit; the transition keeps its identifier
  (`Alarm.Lifecycle[Raised->Quiet after 30 seconds]`). Lowered before the gate
  and the generators (`qed_model::time`, `qed_model::lowering`) into a
  `time in state` counter and a `time passes with elapsed` event, the shortest
  applicable delay first; embedded C, no_std Rust, SystemVerilog and
  WebAssembly get it as one more event, services refuse it. The Lean gate
  refuses an unlowered timed transition (`SM.Timed`) and proves a new
  exclusivity pattern, `… and not (A or B)` against a condition containing
  `A`'s parts (the first applicable transition), so the lowered rivals need no
  warning. Generated Rust writes literals of six digits or more grouped
  (`240_000`), as clippy asks.

- Tolerant reading (roadmap 27d): common phrasings of the language's own
  (`equals`, `is greater than or equal to`, `must be`, `does not exceed`,
  `its level`, a missing `is` before a comparison) are rewritten to the
  canonical sentence by automatic fixes (`qed fix`, `qed apply --fix`, the
  MCP `apply` tool, `qed change`), each rewrite reported. The grammar stays
  strict: a rewrite is kept only when the line then reads and its names
  resolve; text in quotes is never rewritten. The table is part of the
  language model (`Language.tolerances`), checked by two new rules of the
  Lean language gate (`L.Tolerated`, `L.Canonical`), and listed in the guide.
- Fixed: a syntax repair could be applied automatically while giving the
  line another meaning (`the level at most 90` became `the level at most
  contains 90`, `level at most` naming nothing). A single repair is now
  automatic only when the names on its line also resolve.
- Derived values (roadmap 27b): `The room of a Tank is the capacity minus the
  level.`, read like an attribute (`the room`) and never set. The IR keeps
  each use (`DerivedRef`), so models print back as written; the gate, the
  generators, the interpreter and the MDA lowering read the expanded model
  (`qed_model::derived::expand`, mirrored in Lean by `Qed.Derived.expand`), so
  every gate rule and proof applies through the uses. New gate rules
  `E.DerivedOrder` (a derived value uses only the ones written before it) and
  `E.DerivedType`. Patches add, replace and remove them (`- the room`); OCL
  export and import use `derive:`. Errors name the cause: a value used before
  it is written, or an attempt to set one.
- Fixed: generated no_std Rust of a model with a state of a few bytes failed
  `clippy::pedantic` (`trivially_copy_pass_by_ref` on `commit`).
- Conditional values: `(5 if the amount is less than 5, 2 if the amount is
  less than 15, otherwise 0)`, written in parentheses, the first case whose
  condition holds giving the value. The gate types them and narrows each
  case by its condition, so a saturating effect (`(the level minus the amount
  if the level is at least 20, otherwise 0)`) is shown to stay in range
  (proved with the rest of the gate). Generated as `?:` in C and
  SystemVerilog, `core::hint::select_unpredictable` in Rust (new idiom
  `choices as selections` of the Rust target model; generated Rust then needs
  Rust 1.88), `CASE WHEN` in SQL; OCL `if … then …
  else … endif` is exported and imported as one. Roadmap step 27.
- Self-hosting: the catalogue of rules, `model/self/diagnostics.tuml` (91
  rules, one enumeration per gate). The Lean gates name rules through it, so
  a misspelled rule no longer compiles; `qed rules` prints it and rewrites the
  tables of `docs/reference/diagnostics.md` (`--docs FILE [--check]`, in CI);
  Rust code matches catalogue values (`ModelRule::from_code`). The `self`
  cartridge generates, for every enumeration, its values, names and
  descriptions in Rust and Lean. The requirement rules are now `RQ.Name`,
  `RQ.Unique`, `RQ.Element`, `RQ.Order` and `RQ.Unmet` (the target gate
  already had `T.Unique`).
- Requirements as model elements (roadmap step 26, [Requirements and
  traceability](docs/guide/requirements.md)): `Requirement "SRS-1 …" for a
  Pump, refining "SYS-1 …":` with its words as description and the elements
  that meet it; patches add, replace (`Replace:`) and remove (`Remove
  requirement "…".`) them, and a patch that removes an element a requirement
  names is refused. Lean gate rules `RQ.Element`, `RQ.Order`, `RQ.Unique`,
  `RQ.Name` (proved sound) and the warning `RQ.Unmet`. The documentation page
  has a section per requirement and a traceability table; the review page
  lists the requirements to check again; `qed trace` names the requirements
  a line of generated code meets; `qed conform` reports, per requirement,
  the transitions its tests fired. The infusion pump gains two system and
  four software requirements (IEC 62304 style); generated code is unchanged.
- Fixed: transitions imported from OCL had identifiers built from full state
  identifiers.
- `qed fix` corrects a misspelled event parameter where it is declared when
  the other spelling is the one used; requirement items recover one by one
  and get spelling corrections. Fault benchmark re-recorded on the pump with
  requirements: `qed fix` restores 100% at every number of faults.
- The gate checks calls of library operations in values before expanding them itself: `L.Call` (an earlier operation with a body that never refuses, one value per parameter, only where the gate follows calls) and `L.CallPre` (every argument within its parameter's range and length, conditions of conditional values counted; `Qed.Calls.pre_sound`). `qed ir expand` and `qed-check --expand` print both sides' expansions, compared by the IR agreement script.
- Values call library operations: `the result of OPERATION with (…)` in a rule, a guard, a derived value or another operation's body, for an operation written before that never refuses; the model lowering expands each call into the operation's cases, so the gate proves the caller's ranges on them (step 35d). The Lean IR keeps decidable equality on expressions through a mutual list (`ExprList`) emitted by the self cartridge.
- Steps 34e and 34g: the lowering to a platform is written in qed
  (`model/transformations/lowering.tuml`) and agrees with the Rust lowering on
  every model of the repository and both service profiles, refusals included,
  and on seeded faults. Transformations refuse inputs (`Refuse a CLASS [of M]
  [at ELEMENT] if CONDITION: REASON.`, checked on the inputs and on the
  output, every refusal reported), and gain `the last of`, `the number of`,
  `for each X of L, VALUE`, `X is a CLASS`, the inputs named by their class
  everywhere, and numbers written as texts where texts are stored.
- Operations of a class, `Operation spare for a Pool gives …:`, whose bodies read the attributes of the class's objects; only that class's rules, transitions, derived values and operations call them (checked by the parser and by the gate, `L.Call`), and every target that takes library calls takes them.
- Patches create models: a patch for a model file that does not exist starts
  from the empty model its header names (the file must be named after the
  model), and `>` lines after a patch's header set or replace the model's
  description. The patch grammar and EBNF have the description.
- Step 34a: target profiles as a model. `model/self/profile.tuml` (created by
  a patch) generates `qed_model::profile` and the Lean `QedSelf.Profile`;
  `qed profile NAME` prints `profiles/NAME.toml` as canonical JSON with its
  defaults filled in, the second input the lowering transformation will
  read; its schema is published (`docs/reference/profile.v1.schema.json`).
  CI now builds every generated Lean module, imported or not.
- Operations that call themselves (`Operation remainder with n (…) gives …, decreasing the n:`, step 35b): the gate proves that the named parameter decreases at every self-call (`L.Measure`, by linear arithmetic, `measure_sound`), types every argument (`L.CallType`), and proves the contract by induction (calls known by their contract: `Env.call`, `Fits.result`). Such operations are not expanded: services generate a Rust function for each, the simulator runs them, and fixed-size targets refuse them (`Refused: a recursive operation`, required by the target gate). In a transition, a call as the whole new value is written in parentheses, `set the X to (the result of …)`. A false `is equal to` now narrows an interval at its ends (`the n is equal to 0` false leaves 1 to 100).
- Roadmap steps 36 (use cases, actors as roles with inherited rights,
  authorization per operation checked by the platform gate) and 37 (declared
  synonyms, and natural-language hints that propose rewrites in the language,
  never a second parser).
- Roadmap step 38: instances of a model in JSON, YAML, XML, CSV and TOML, schemas generated from classes, serialisation stereotypes, and DevOps descriptors (pipelines, Helm, Terraform, `pyproject.toml`, `pom.xml`) as qed metamodels.
- Embedded C and no_std Rust compute values computed in rounds: C with a static function holding one bounded loop, its ACSL contract requiring the start's interval and its loop invariant the interval the variable stays in (`qed_cartridge_api::intervals`, the gate's round-by-round run on the printer's facts); no_std Rust with a function of its own, rustfmt- and clippy-pedantic-clean. The embedded checks and Frama-C run on `model/fixtures/rounds.tuml`, with behaviour tests.
- Step 32c: the IR's JSON Schema in one file per package of the metamodel
  (`docs/reference/ir/{qed,expressions,types,machines}.v1.schema.json`),
  joined by `$ref` across files under a root `ir.v1.schema.json` of seven
  lines; `qed schema --dir DIR [--check]` writes or checks every published
  schema. The self cartridge lists the types each package declares
  (`DECLARED`). `qed schema` still prints the IR in one file. The platform
  model, target models and bounded views are one package each.
- Sums over a list, `(the sum, for each item of the items, of VALUE)`, in rules, guards and effects: the gate bounds them by the number of elements times the value's interval (proved sound in Lean), and services, embedded C (contract proved by Frama-C WP) and no_std Rust generate them.
- Step 34f: transformations sort (`each … of … sorted by …`), choose among
  mappings of one class by label (`Make a Secret, the token, from a
  Settings:`, `a Secret, the token, from the settings`), name sources of one
  class (`a Kind (the child) and a Kind (the parent)`), group values in
  parentheses, read the fields of objects already made, and pass every input
  to an entry mapping that has a source for each.
- Steps 34b to 34d: the transformation language joins texts and lists
  (`"/api/" followed by …`), applies the platform's naming conventions
  (`the snake case of`, `the kebab case of`, `the plural of`, shared with the
  Rust lowering in `qed_model::naming`), chooses values by conditions
  (`(A if C, otherwise B)`), and lets derived attributes use themselves (the
  chain of a class's ancestors), stopping a cycle after 64 levels. The
  transformation metamodel, the exported grammars and the EBNF have them.
- Values computed in rounds (step 35c): `(starting at the n, the x becomes the x minus 7 until the x is less than 7, at most 150 times)`. The gate follows the rounds interval by interval (`roundsBound`, proved sound), so it proves the result's range and that the stated rounds suffice; the step and the condition are overflow sites. Services compute it with a bounded loop; fixed-size targets refuse it (`Refused: a value computed in rounds`). `becomes` and `until` are now reserved words.
- `the first of the readings` and `the last of the readings`: the ends of a list of values. The gate accepts them only where a condition shows the list is not empty (new rule R.ListEnd, proved sound) and reports any it does not follow. Services, embedded C (proved by Frama-C) and `no_std` Rust generate them, without a read outside the list; the simulator and OCL (`->first()`, `->last()`) read them. The temperature probe records its drift across a window with them.
- Queries of qed's own models are generated: a Rust method of the class and a Lean function with a theorem saying which elements it gives (proved by `simp`). The first, `list attributes` of `qed.tuml`, names the lists of a class for the resolver; a Lean theorem proves it gives the attributes the gate takes for lists, and a test compares it with the gate on every model and fixture.
- Operations of a class may call themselves with a decreasing measure (`Operation weeks for a Calendar with n (…) gives …, decreasing the n:`), proved by the gate as library operations are; services generate them as methods of the class (`self.weeks(n - 1)`), fixed-size targets refuse them like other recursion.
- Operations may decrease an object: a case tests its kind (`if the n is a Leaf`) and reads that kind's attributes, `the parts of the n` are the objects it holds, and the gate checks that every call is on a part. qed's own walk `uses` is now written this way in the metamodel and generated as Rust and as structurally recursive Lean.
- `ordered by the total, highest first` after a query: its answers in the order of an integer, decimal or text attribute (a list's elements by themselves), equal keys in the order the query has without it, texts by their bytes on every target. The gate checks the key (new rule Q.Order, proved sound). Services order in SQL (`ORDER BY "total" DESC, "id"`, texts `COLLATE "C"`) and sort the elements of a list; OCL exports `sortedBy`. Fixed-size targets refuse it, with the reason.
- qed's processes as state machines: the change loop is the state machine `Progress` of a `Change` in `model/self/process.tuml`, generated into Rust and Lean, and `qed change` fires its events, so the round limit is the model's condition (`--rounds` is now from 1 to 20). Lean theorems proved from the generated functions: a proposal counts one round and never passes the limit, and an accepted or abandoned run moves no more. The self cartridge generates state machines of self models: the states as an enumeration, the current one as an attribute, and a method or function per event.
- qed's own requirements: three system requirements and five software requirements in its self models (`QED-SYS-1 a change ends`, `QED-SYS-2 well-formed models`, `QED-SYS-3 sound state machines`), each naming the rules, operations, queries, states and transitions that meet it. The Lean theorems and Rust tests that back them cite them by label, and a test checks that every software requirement is cited and every citation is written.
- Queries that follow an association of a class with itself again and again, `Query parts below for a Part: each Part reachable through the components.`: every object reached in one or more steps, each once, so links that go round in a circle end. The gate checks the association (`Q.Through`); services answer with a recursive SQL query (`GET /api/parts/{id}/queries/parts-below`), checked end to end against PostgreSQL by `scripts/e2e-queries.sh`; the OCL export writes `closure`; fixed-size targets refuse them.
- Roadmap step 41: concurrency safety stated in the model (immutables, idempotence, locks, semaphores, split and join, atomic groups) through UML profiles, which also organise the stereotypes of steps 38 and 39.
- Roadmap step 43: engineering concepts (caching, contracts, resilience, asynchrony, sanitisation, memory, data structures, security, privacy and more) as profiles in the controlled language, with safe defaults and global or local configuration.
- Roadmap step 40: refactorings at model level that keep behaviour, an anti-patch for every patch, and an anti-migration for every migration of stored state.
- Roadmap step 39: services exposed by stereotypes on classes, operations, events and queries (REST, web sockets, MCP, gRPC, GraphQL, messages), each protocol a cartridge, and authentication required in the model (second factor, hardware key, service credentials), mapped by the profile.
- Roadmap step 42: the UML and OMG standards qed still lacks (full state machines, user interfaces as state charts with IFML, SysML v2, XMI and ReqIF, activities with BPMN and DMN, interactions, RAAML and SACM, SBVR, KDM, MARTE), in order of value.
- The self cartridge generates the rules of qed's metamodels as Rust checks as well as Lean propositions (`StateMachine::every_state_is_reachable`, …); a test runs both on every IR fixture and they agree.
- Texts made from texts: `A followed by B`, `the character I of X`, `the characters I to J of X`, `the lowercase of X`, `starts with a digit`, and `(the concatenation, for each character c at position i of X, of VALUE)`. The gate types them and proves their length bounds; the self cartridge generates them in Rust and Lean; services, fixed-size targets and OCL refuse them for now.
- `… are distinct`: no value occurs twice across lists collected through objects and joined by `followed by` (`the ids of the enums followed by the ids of the literals of the enums are distinct`); the gate checks S.UniqueId, T.Unique (statuses and reserved words) and T.Spelling through rules written this way (step 28c).
- Roadmap steps 44 (complex queries and a default natural order), 45 (natural keys, constraints and indexes, with proposed improvements) and 46 (fixes for reported vulnerabilities).
- Roadmap 29g: names written between backticks may contain the language's reserved words, quoted only when needed in the canonical form, so a new reserved word becomes a rewrite by `qed fmt` instead of a parse error; multi-line texts in fences of three backticks; descriptions keep `>` lines of Markdown, rendered on review pages, with names in backticks checked against the model.
- The self cartridge generates queries with parameters (a value outside the range gives no answer) and orderings (a stable sort, with a Lean proof that the answers are in order for an integer key), and events with parameters. A list of objects can be ordered by an attribute of its elements. New self queries `attributes named`, `secrets by name`, `settings by name` and `replicated components` replace hand-written lookups and sorts.
- The slides as one HTML page (`docs/pitch/index.html`), readable on a phone and navigable on a wide screen, published at <https://alter-ego-eng.github.io/qedra/pitch/>; `scripts/check-pitch.py` checks in CI that it has the slides of the PDF, in order.
- Slides about qed for a technical audience (`docs/pitch/qed-pitch.tex`), built on every push to `main` and published with the documentation at <https://alter-ego-eng.github.io/qedra/pitch/qed-pitch.pdf>.
- Roadmap step 47: performance analysis from the model, the generated code, query plans and measurements on an infrastructure, with fixes proposed as patches (keyed maps, query rewrites, indexes, proved equivalent algorithms).
- The objects of an end holding a list are read in rules, guards and effects: `the number of the orders`, `for each order of the orders, …`, `there is an order of the orders such that …` (step 28d). The gate types them; services load the list by its foreign key and check such a rule again when one of the objects is added, changed, moved or deleted. The shop limits each customer's orders.
- Following an association in rules, guards and effects: `the customer` and `the blocked of the customer` read the object at an end holding one object, chained as `the code of the country of the customer` (IR `Linked`, `LinkedFrom`); the gate types them; generators refuse them for now (step 28d).
- An end of an association that may be empty (`assignee: optional Person`) is read as an optional value: `the assignee is present`, and a comparison that reads it holds only when it is there (step 28d). Services refuse it for now, as they refuse optional values.
- The gate evaluates other objects (step 28d): its semantics is over a population, so a number read from another object lies within that attribute's range, narrowed by conditions. `set the quota to the order limit of the customer` is accepted when the ranges fit, and otherwise refused with the condition to add (`if the order limit of the customer is at most 50`), where before it was refused as a number without a range.
- `2 to the power of N`: an integer whose range the gate derives from the exponent's; qed's own rule for T.TypeRange is written with it and decides that check (step 28c). Services and fixed-size targets refuse it for now, with a reason naming the construct.
- Rules, postconditions and finders may read another object through an association (step 28d): services check such a rule when its object is written and again when the other object changes, finders read it by a SQL subquery, and the gate proves postconditions knowing an event changes only its own object. The shop's orders stay within their customer's credit limit.
- Services read the objects a guard or an effect follows through associations: the handler loads them by their foreign keys in the event's transaction and passes them to the event (`item.place(&customer)`); the shop's `place` now refuses orders of blocked customers, checked end to end (step 28d).
- Associations read as verbs (step 37d, for step 49): `- the house stands on the parcel` after an association's ends declares a reading; rules, conditions and preferences then write `the parcel that the house stands on`, `the house that contains the space`, `for each space that the house contains, …` and `there is (no) space that the house contains such that …`, resolved to the navigation and quantifiers the gate already checks ([Language](docs/guide/language.md#associations-read-as-verbs)).
- Command cartridges: a profile names programs outside qed under `[commands.NAME]`; `qed gen` sends each the model, with the models it uses and its instances, and the profile as JSON on standard input, and writes the files it answers, text or base64-encoded bytes. A refusal, a failure, a path outside the output, a run past `timeout_seconds` or a second run giving other bytes (`rerun = "on-check"`: only with `--check`) fails the generation ([Command cartridges](docs/guide/commands.md), step 49).
- Measures with decimals (step 49): `measure in metres with 2 decimals from 0.6 to 30`, written and kept as decimals, lowered to whole numbers of the resolution for the gate, the evaluator and the generators (fixed point, no floating point). A value with more decimals than the measure holds is refused where it is written, or by the gate (U.Mismatch, U.Set), also beside measures without decimals (`900.5` beside millimetres) ([Measures](docs/guide/measures.md#decimals)).
- Declared synonyms (step 37a): `A Customer, also called Client or Patron, has:` and `- email, also called mail address: text` give classes and attributes other names, read as the element wherever its name would be; the gate refuses another name that names another element (S.Synonym), and `qed fmt` keeps the names as written ([Language](docs/guide/language.md#other-names)).
- A house domain model (`model/domain/house.tuml`): rooms with uses, areas and levels, openings with orientations, an end that may be empty for openings to the outside, and rules over the rooms of a house; the working case for building design (roadmap step 49).
- Instances (step 38a): objects written in a model, `The House Courtyard has:` with one value per line, in the model of their classes or in one that uses it; checked by the gate (rules I.*: types, ranges, objects, multiplicities, required values, and every rule of the class evaluated on the instance), changed by patches (`Add:`, `Replace:`, `Remove Courtyard.`), and in canonical JSON as the IR package `Instances`. The patch operation `Use House.` adds a used model. Example: `model/domain/home.tuml`. The house model gains partitions, a class between two rooms with its own attributes, linked to them by two associations.
- The JSON contract `qed.v1`: `qed parse`, `qed check` and `qed apply` with `--format json` print one object per run (`format`, `command`, `file`, `passes`, `problems`, and per command `model`, `applied`, `corrections`, `text`), documented in the reference and stable within the version.
- Services answer queries of a list whose condition reads other objects (`the heaviest of the sponsor`, `the number of the deliveries`): the handler loads them and passes them to the class's method.
- Measures with units: `measure in millimetres`, `measure in square metres`, `measure in millilitres per hour`, whole numbers of a unit named from the unit catalogue `model/units/units.tuml` (a model of instances; square, cubic and per composed). The unit is in the IR (`unit` on attributes and parameters), and the gate refuses sums, comparisons, choices and effects across units (U.Mismatch, U.Set), with products of units computed ([Measures](docs/guide/measures.md), steps 48 and 49). The house example states its areas and lengths as measures.
- Services read optional values and ends that may be empty: `is present` and `is absent`, comparisons that hold only when the value or object is there, objects that may be missing loaded as `Option` (and those reached through them), and lists whose objects may have no owner.
- Decimals on the parameters of events and operations (`new width (measure in metres with 2 decimals from 0.6 to 30)`), lowered like attributes, with arguments of calls scaled to their parameter; and exact conversions between units of one quantity (`the width in millimetres`), by a whole factor qed computes and the gate checks (U.Convert); conversions to a coarser unit are refused ([Measures](docs/guide/measures.md#conversions)).
- Preferences (step 49): `Preference "NAME" for a CLASS:` with a weight, an applicability condition, conflicts, a mandatory source and a fix. The gate checks them (P.*) and evaluates them on instances; `qed check` prints a summary and `--format json` lists `evaluations`, with fixes as patches. Catalogues of preferences are models that use the model of their classes ([Preferences](docs/guide/preferences.md)).
- Roadmap step 48: approximate numbers (decimal precision and stated rounding, money with currencies, measures with units and dimensions, uncertainties and tolerances, floating point as a profile choice, fixed point on fixed-size targets).
- Roadmap steps 50, cartridges outside qed made stable and simple (protocol schema, conformance test, views, starter kits, optional sandboxed templates), and 51, design systems lifted into models and coupled with interaction flows to generate accessible, consistent interfaces, and existing interfaces reverse engineered into a coherent design system with their flaws fixed or hinted.
- Roadmap step 49: a design project as a working case (JSON contract, instances, command cartridges, building measures, preferences, declared verbs).
- Services check rules that read two objects of one class (`the origin` and `the border`) or one of the rule's own class (`the sponsor` of a customer); the objects of one class a handler locks are locked in the order of their ids.
- Services check rules that read through several associations (step 28d): `the open of the country of the customer` in a delivery's rule is checked when the delivery is written, and again when the customer moves or the country changes, the handler walking the associations back to the deliveries concerned.
- Services answer `409` with `"error": "busy"` when the database undoes a change that met a concurrent one locking the same objects in the opposite order, so the client can send it again.
- Sums over the objects of an association (step 28d): `(the sum, for each order of the orders, of the total of the order)` adds an integer or decimal value of each object, in rules, guards and conditions, typed and evaluated by the gate and generated for services, which check such a rule again when an object of the list is added, changed or moved. The shop limits the total of each customer's orders to their credit limit, checked end to end. Storing such a sum in an attribute with a range is refused with a hint to compare it in a condition instead.
- Verbs of associations agree in number (`the house that the space lies in` for `the spaces lie in the house`) and read in the passive from the object's side (`for each space that is contained by the house, …`), with regular participles formed by spelling (step 37h) ([Language](docs/guide/language.md#associations-read-as-verbs)).
- `qed conform --learn` learns what hand-written C, Python or Rust does by active automata learning (L*), with the model as the mapper (its ranges and thresholds give the inputs) and as the equivalence oracle; it states the verdict at its real strength (a complete test suite for implementations with at most N states, `--extra K` for more) or gives the shortest word the code answers differently, and `--machine FILE.md` draws the learned machine.
- Readings in the passive accept irregular participles (`the space that is held by the house`) from a list of common verbs written in qed.
- With the word table installed, `qed check` hints at likely duplicates: classes whose names share a WordNet sense and most attributes (`Customer` and `Client`), and attributes of one class with synonymous names and the same type.
- Rewrites for clauses ending in a preposition (`the parcel the house stands on`), `there is a … such that`, other tenses, and a lone preposition read through its only reading (`each space in the house`): 22 of 25 benchmark phrases rewritten to the same model, none wrong.
- Association ends, states and enumeration values may declare other names (`- spaces, also called rooms: list of Space`, `Running (also called Active)`, `Eco (also called Economy)`), read as the element wherever its name is and checked by S.Synonym in their scope.
- A patch may name the class, attribute, state or value it changes by another name the model declares; the element keeps its own name.
- `qed-bench phrases`: how often qed's rewrite of a refused phrase gives back the model's meaning (23 cases: 15 right, 0 wrong).
- A sentence the grammar refuses that names two objects of one association and a form of its verb gets a hint with the clause the language reads (`the parcel on which the house stands` → `the parcel that the house stands on`); with the word table, related verbs are fitted too and new readings are proposed.
- qed's own verb lexicon, `model/lexicon/verbs.tuml`: classes of verbs as models use them and the irregular participles, compiled in, so verb hints and rewrites work without the fetched word data.
- A refused phrase fitted to a reading is offered as a rewrite fix (in reports, JSON and the editor) when the edited model reads on that line; never applied unasked.
- `qed translate` reads more hand-written Rust: `let` bindings, queries (`&self` methods with one value), helpers (`&mut self` methods returning nothing) and `matches!` are read where they are used; a binding read after a field its value reads was assigned is refused rather than misread.
- `qed translate SOURCE.rs`: hand-written Rust in the state idiom (an `enum` of states, `match self.state`, `Result` or `bool` events) is lifted into a model and checked back to back against the Rust, compiled with `rustc` (step 18d).
- The word table of step 37: `scripts/fetch-lexicon.sh` fetches pinned releases of Open English WordNet and VerbNet, checks their checksums and builds a small table with their notices (not committed); with it, a verb that matches no reading is refused with a hint naming the declared verb it may mean (same VerbNet class, a common WordNet sense, not antonyms).

### Fixed
- Conformance on Python keeps the source's standard input and output apart
  from the driver's: a source that printed broke the comparison.
- Conformance on Python imports the source as a registered module: a
  source with a dataclass with string annotations (or
  `from __future__ import annotations`) stopped on import.
- Conformance stops a program under test after 10 s and a compiler after
  60 s, with whatever they started, and reads at most 16 MiB of their
  output; a program that never stopped used to hang `qed conform`.
- `qed conform` on embedded C names the object after its class, not the
  model (a model whose class has another name did not compile).
- `qed translate` on a C file without a header no longer links the source
  twice; conformance on Python writes no bytecode next to the source.
- When several fixes repair a line of a model, the one after which the
  line's names also resolve is applied (`set the level to oNrmal`: `Normal`,
  not `insert "the"`); a lowercase word after `each` is offered the class it
  was meant to be.
- The gate's call checks now follow calls inside sums over a list and values computed in rounds, as they do in other values.
- The gate refuses a class that is a kind of itself (`S.Inheritance`, from the new rule "inheritance has no circles" of `model/self/qed.tuml`); only the parser did, so an IR file with a circle of superclasses passed the gate. The parser now reports the circle at its `is a kind of`, and no longer reports classes that only inherit from a class on a circle.
- Renaming a parameter no longer renames the variable of `the parts of` inside its own condition when both have the same name.
- Generated services stay rustfmt-clean with long query names: a route whose arguments pass 60 characters, and a database call whose chain does, are broken as rustfmt breaks them; a query of every element of a list clones the list.
- The README and the benchmark summary give the current gate-fault result, 37 of 37 repaired in one round (`docs/benchmarks/results/gate.json`), instead of an older 35 of 35.
- Generated Rust for a `no two … have the same K` rule with one key no longer has double parentheses (clippy `double_parens`).
- An association with a misspelt class no longer makes each read of its ends (`the customer`) a second reported problem: those reads are follow-ons of the first.
- Services whose text attribute is initially empty pass Clippy (`unwrap_or_default`).
- A finder whose function name is long is generated rustfmt-clean (the call goes on a line of its own).
- The gate's semantics no longer takes an optional value of another object (`the nickname of the contact is present`) to be absent: like the other object's values, it is unknown to the gate.
- A rule header missing `for` (`Rule "x" an Order:`) is reported and read as if it were there, so the names in its condition are checked in the same report.
- Generated Rust writes `x == false` as `!x` and `x == true` as `x`, as Clippy asks.
- Generated services are rustfmt-clean for every model: expressions are laid out by a port of rustfmt's rules (binary operators, method chains, call arguments, `if` expressions, closures, blocks, the right-hand side of `let`), checked against rustfmt on every fixture and on random expressions. A value computed in rounds on the left of an operator is in parentheses, so it is not read as a statement.
- A model named by a bare file name (`qed apply home.tuml …`, no directory) finds the models it uses in the current directory.
- `qed fix` inserts a required word the parser expected where it tried nothing else (`(the sum, each order of the orders, …)` gets its `for` back); before, such a problem came with no fix.
- A rule that reads the objects at the ends of associations (`there is a space that the house contains such that …`) is no longer refused as broken by a new object (R.InitialRule): links are made after the object, so instances are checked against it instead (I.Rule).
- Resolving an object no longer panics when one of its class's associations lost an end to an earlier problem.
- Generated services are rustfmt-clean for queries with long names or long conditions (attributes and filters laid out as rustfmt does).
- An attribute skipped for a problem of its own (a misspelled type) is still offered as the correction of a misspelling of its name, and reading it through another object (`the use of the room`) is a follow-on problem, not reported again; before, qed could offer another attribute as the fix (found by the fault benchmark on the house model).
- Conformance of hand-written Rust no longer passes an argument its parameter's type cannot hold (it was cast, `-1` becoming 65535 for a `u16`): such an event is not taken, as the model says.

### Changed
- Each branch of a procedure carries what it does as language-independent
  values (step 21c): its condition, writes, list updates, calls and
  postcondition (`Value`, `Write`, `Update`, `Invocation` in
  `model/self/procedure.tuml`), made by the transformation written in qed.
  The C, `no_std` Rust and SystemVerilog cartridges, and the shared Rust
  translator, print values; their output is unchanged byte for byte.
  `qed-sim` runs the branch content on its own evaluator, back to back with
  the machine.
- The transformation engine makes an abstract class by the mapping for the
  source object's kind (`a Value from the guard of the transition`); two
  mappings equally close are an error.
- The embedded C, `no_std` Rust and SystemVerilog cartridges print each event from its
  procedure (step 21b): the arguments checked, the branches in order, the
  refused states, and which parameters are read. These decisions are no
  longer made in each cartridge. They come from the transformation written
  in qed. Generated code is unchanged, byte for byte.
- File ranking (`qed lift --rank`, localisation benchmarks). A capitalised
  word of the text that is a file's stem (`<Rating />`, `[Link]`) adds to
  that file's score by its rarity. Files under examples, docs, demos,
  benchmarks and scripts count half. Tuned on the development split of
  every language, then frozen. Held out, TypeScript's top 5 went from 46%
  to 63%, Java's from 71% to 77%, and no language lost anything
  (`docs/benchmarks/swe-ceiling.md`, third round).
- Step 32f: changes are recorded as fragments, one file each in
  `changes/unreleased/<section>/`, so parallel branches no longer edit the
  same lines of `CHANGELOG.md`; `scripts/changelog.py` checks them (CI),
  prints the joined `[Unreleased]` section and joins them at release. Steps
  28 to 33 of the roadmap have their own pages in `docs/roadmap/`.
- Step 32d (first part): the self cartridge generates `children` and
  `children_mut` for every recursive abstract class of the metamodels
  (`Expr`, procedure `Value`, transformation `Term`); the hand-written walks
  in `qed_model::expr` and `qed_cartridge_api::procedure` now use them, so a
  new kind of expression is walked by every generic pass without editing them.
- `qed lower`, `qed gen` and `qed check --profile` run the lowering written in
  qed (`model/transformations/lowering.tuml`); the Rust lowering is kept as its
  oracle (`qed_mda::oracle`). When the platform cannot hold a model, every
  reason is reported, each at its element, instead of the first only.
- Step 32e: no source file above 1000 lines. The parser, resolver, printer,
  the C, `no_std` Rust and SystemVerilog cartridges, the self cartridge, the
  harness commands, translation, lifting, the simulator, OCL import and the
  Lean range gate are split by concern into modules; nothing else changed
  (generated artifacts are identical byte for byte). CI keeps the limit
  (`scripts/check-file-sizes.py`, exceptions with a ceiling in
  `scripts/file-sizes.allow`).
- no_std Rust writes a long conditional value as a function with an `if` chain, so the crate stays rustfmt-clean when calls expand into nested choices; services and no_std write `x - 0`, `x + 0` and `x * 1` as `x`.
- qed's naming conventions (snake case, plural, kebab case) are written in `model/self/naming.tuml` and generated in Rust and Lean; `qed_model::naming` calls the generated functions, compared with the former hand-written ones on every word of the repository.
- Roadmap step 27 (a more expressive language, and more of qed generated from its own models) is done: its last items were list ends, query orderings, metamodel queries, structural checks from rules, the change loop as a state machine and qed's own requirements.
- The gate's check that a type resolves (S.TypeResolves) runs code generated from `qed.tuml`: an operation `resolves` with a case for each kind of type, proved to decide the gate's specification (`resolves_iff`) and compared with the gate on every fixture in Rust. The self cartridge generates operations and rules that read classes and attributes of the models a metamodel uses.
- qed's walks `calls` (an expression calls an operation), `reads` (it reads a list attribute) and `binds` (it names one of its own variables) are written in the metamodel and generated as Rust and Lean; renaming a parameter asks `binds`, and the self cartridge accepts `identifier` parameters.
- The change loop's state machine decides acceptance: `accept` and `refuse` become one event, `check with errors`, which accepts a patch exactly when the grammar and the gates report no error (proved in `lean/Qed/Process.lean`).
- The language gate decides `L.Unique`, `L.Spelling`, `L.Tolerated` and `L.Accepted` with rules of `model/self/language.tuml`, proved in Lean to imply its specification; diagnostics are unchanged.
- The target gate decides `T.Covers`, `T.Exact`, `T.Outcomes`, `T.Escape`, `T.Refuses`, `T.Emulation`, `T.Overflow`, `T.Idiom` and the uniqueness of type names with fourteen rules of `model/self/target.tuml`, proved in Lean to imply its specification; its diagnostics are unchanged, and a test runs the generated Rust rules on every target model. The self cartridge generates `(the X if the X is present, otherwise D)` as one value.
- The IR's `Model` has a new field `instances` (step 38a), an empty list for a model that writes none: `qed parse` prints `"instances": []`, and readers of qed's IR that refuse unknown fields need regenerating.
- The IR gains `unit` (null for a plain number) on every attribute and parameter, so IR JSON written before needs the field added.
- `qed check --format json` and `qed apply --format json` print an object with the problems under `problems` instead of a bare list; every problem has the same keys, and severities are lower case (`error`, `warning`). `apply --fix --format json` lists its corrections in the object instead of printing lines before it.
- A name that starts with a word of the language (`has court`) is refused with the reason and a suggestion (`"court" rather than "has court"`).
- Generated services report every broken rule of a change at once, those of other objects that read the changed one included (step 28d); before, the first rule that read another object stopped the check.
- Crates are ready for crates.io: the language is the crate `tuml` (with `tuml::parse`, `tuml::print` and `tuml::apply` at its root), the OCL export and the review pages are `tuml-ocl` and `tuml-review`, the rest `qedra-*`; each crate is packaged and built alone in CI (`scripts/vendor-crates.py`, `.github/workflows/crates.yml`) and published on a `v*` tag; the minimum Rust is 1.88, checked in CI.
- The project is published as Qedra: crates are `qedra-*` (the main crate `qedra`), and the VS Code extension, the Claude Code plugin (`/plugin install qedra@qedra`), the Gemini extension and release archives are named `qedra`; the command, the MCP server and library names stay `qed`.

### Added
- The README pitches qed from measured facts, with diagrams of how people,
  LLMs, the model and the code interact, the Lean gate's diagnostics on an
  example, use with or without an LLM, several agents on one codebase,
  translation of existing code and self-hosting. New pages: *How qed
  works* (`docs/overview.md`, with what works today) and *Benchmarks at a
  glance* (`docs/benchmarks/summary.md`); sections on qed as a harness, seeing and
  reviewing the model, and standards and limits; a worked change from
  request to checked C and Rust (`docs/guide/walkthrough.md`), *Extending
  qed* (`docs/guide/extending.md`), and determinism and supply chain
  (`docs/packaging.md`).
- Roadmap step 25: visual model modification, diagram gestures turned into
  patches checked by the gate, layout kept outside the model.
- `qed translate` on Python reads calls made as statements whose value is
  not used, on something other than `self` (`log.debug(...)`, `print(...)`):
  each is an assumption that it does not change the object, checked by
  conformance. Words reserved in models are left out of lifted names
  (`is_alive` is the event `alive`), as recorded choices. States that no
  transition read reaches stay outside the model, with their
  transitions. A refusal with no event left gives the reason of each.
- The `translate-bench` workflow runs the translation benchmark with
  conformance on a disposable GitHub runner: the downloaded code runs as an
  unprivileged user with no network and no secrets.
- A translation benchmark on open-source code (step 20e,
  `docs/benchmarks/translate.md`): a corpus of C and Python files in the
  state idiom chosen by GitHub code search and a syntactic filter, pinned
  to commits, one copy per content, split by hash into development and
  held-out parts (`bench/translate/corpus.json`, `scripts/translate-corpus.py`;
  the code is never committed), and a runner that sorts the outcomes and
  the reasons for refusal (`scripts/translate-bench.py`).
- `qed translate --lift-only` stops after the gate and runs nothing from
  the source.
- `A Light has no attributes.`: a class known by its states alone.
- `qed translate` keeps what it cannot read outside the model and lists it
  in the report, instead of refusing the file: other structures and
  classes, fields that are not plain values or of a type not lifted,
  Python fields set from `__init__`'s parameters or calls, class attributes
  that are not constants, and event functions it cannot read (set aside;
  the model describes the object under its other events). A C object
  without a starting function starts zeroed, in the state of value 0 (an
  assumption). Event results follow most event functions.
- Python to Rust (step 20d): `qed translate SOURCE.py` lifts a Python class
  in the state idiom into a model and a binding, with types and ranges
  proposed from evidence (annotations, the values given and compared,
  `assert`) and listed as assumptions; the tests derived from the model run
  on the Python through the binding (`qed conform --binding`, needs
  `python3`), and on the generated C and `no_std` Rust. `qed conform DIR`
  on a generated Rust crate runs the tests on it (needs `rustc`). A
  Python language model (`model/targets/python.tuml`); the binding
  metamodel describes Python bindings.
- Idiom catalogues (step 20c): target models list their idioms under
  `Idioms:` with their meaning; the target gate checks them (`T.Idiom`).
  The C lifter reads compound assignments and `#define` constants
  (`#define NAME 12`, `(-3)`, `5U`, `0x10`) only as the C model lists them;
  the Rust printer writes iterator quantifiers and sums only as the Rust
  model lists them.
- `qed translate` splits a field the C reuses for unrelated values into
  one attribute per meaning (step 20c): reaching definitions over the state
  machine, joined where the values given share one (booleans are never
  split), named after the state that holds them. The binding states where
  the field holds each attribute (`FieldBinding.states`); conformance
  compares it only there. New example: `model/fixtures/translate/door/`.
- Language models (step 20b): target models state language facts under
  `Language:` (typing, absent values, unsigned and signed overflow, errors,
  each with its evidence) and the other spellings of each type (`"int32_t":
  …, also written "int", "signed"`). The target gate checks them (`T.Fact`,
  `T.Overflow`, `T.Spelling`; `lookup_sound` for lifters). `qed translate`
  reads C's types and overflow from the C language model; its assumptions
  cite it.
- Postconditions over changed lists (step 23b): after `add … to the L`,
  `the number of the L` is one more and `the sum of the L` grows by the
  value; after `clear the L`, both are 0. The gate proves them
  (`Qed.Post.wp_sound`, now an implication from after to before). The
  sampler states the size of its window after each event.
- Embedded C: the note that a postcondition reading a list is left to the
  derived tests is a C comment before the contract, not a `//` line inside
  it (MISRA C:2012 rule 3.1); a cartridge test checks the rule without
  cppcheck.
- `P.Unproved` gets a concrete hint: the condition the postcondition needs
  before the event (`add "and the number of the samples is at most 2"`), or
  the part of the condition that contradicts it. The gate-fault benchmark
  repairs every removed condition of the sampler in one round again, and
  catches and repairs a moved bound that passed before.
- WebAssembly components export the queries of a class's lists as methods
  of its resource (`high-readings: func(floor: s32) -> result<list<u16>,
  refusal>`); the wasmtime host checks the sampler's.
- `qed translate SOURCE.c` (step 20a): hand-written embedded C in the
  switch-on-state idiom is lifted into a model and a binding
  (`model/self/binding.tuml`, crate `qed-translate`), checked by the gate,
  run back to back with the model on the source (`qed conform --binding`)
  and on the C generated from the model; `report.md` lists assumptions and
  results. Guide: `docs/guide/translation.md`.
- The procedure gate (step 21e): the transformation from the bounded view
  to procedures is written a third time, in Lean, and the procedures qed
  makes from every model must equal its result (rule `P.Refines`,
  `qed-check --procedures`, `qed view --procedures --transformed`).
- Traces as one model (step 21e, `model/self/trace.tuml`): `qed trace
  MODEL --dir DIR` gives the spans of lines of every generated file and the
  model element each comes from; `qed trace` and `qed lift` read spans. The
  Lean trace gate checks it (rules `X.Model`, `X.Element`, `X.Lines`,
  `X.Order`; `qed-check --trace`), on every generated directory in CI.
- The bounded-view gate (step 21e): every view qed gives a fixed-size
  target equals the one computed in Lean from the model (rule `B.Faithful`,
  `qed-check --view`, `Qed.ViewGate.sound`).
- A Lean refinement proof (`lean/Qed/Refinement.lean`): the procedure of
  an event does what the model's transitions on it do, for every object,
  argument and outside world (`Qed.Refinement.refines`, `ofView_refines`).
- Rewrites chosen by target models (step 21d): `Emulated:` in target models
  (`Rewrite`, `Emulation` in the target metamodel; Lean rule `T.Emulation`).
  The first, lists unrolled (`qed_cartridge_api::rewrite`), stores a list of
  at most N as N values and a count and rewrites sums, quantifiers,
  additions, rules and queries over the positions; `qed-sim` runs it back to
  back with the model on every model with lists, and catches four kinds of
  wrong unrolling.
- Hardware targets accept bounded lists and queries of lists: one register
  per position and a count; a query is a mask output with its parameters as
  inputs. The sampler is generated for hardware
  (`generated/hardware/sampler/`), with a testbench, synthesis and formal
  proofs in CI.
- Procedure metamodel: `Element`, `Choice` values and `Store`s (made by
  rewrites); transformation language: `nothing`.
- A second rewrite, quantifiers as loops, chosen by the C target: sums and
  quantifiers become `Loop` values stating the names each function takes;
  the C printer only writes them (output unchanged byte for byte).
- Queries (step 24): `Query NAME [for a CLASS] [with PARAMS]:` followed by
  `each Order such that …` (a finder of stored objects), `the [distinct] X
  of each Order` (a projection), or `each reading of the readings such that
  …` (the elements of a list of the class). The gate checks them (`Q.Source`,
  `Q.Type`, `Q.Projection`, with `Qed.Queries.sound`); patches add, replace
  and remove them (`Remove query NAME.`); removing a class removes its
  queries. Services answer finders in SQL (the condition as the `WHERE`
  clause) and queries of lists with Rust iterators, behind
  `GET …/queries/NAME` routes (a new `Query` operation kind in the platform
  model). `no_std` Rust gives iterators, embedded C a function that fills
  the caller's array under an ACSL contract; SystemVerilog and finders on
  fixed-size targets are refused with the reason. `qed export --ocl` writes
  them as operations with a `body`; the review page lists them; `qed diff`
  reports changed queries as hazards. The C conformance tests
  (`qed conform`, `qed-sim`) call every query after every step.
- Postconditions on transitions (step 23): `…, afterwards CONDITION`, reading `the X before the event` for the values before it (OCL's `@pre`). The Lean gate proves each one from the transition's condition, effects and ranges (`Qed.Post`, rules `P.Type`, `P.Unproved`, `P.Unsupported`): linear arithmetic with cancellation, ranges narrowed by the condition, literal comparisons and the condition's parts. The embedded C carries them as ACSL `ensures` (proved by Frama-C), the SystemVerilog as formal assertions on the values a transition leaves, the simulator and derived tests check them after every step, and `qed export --ocl` / `qed import --ocl` exchange them. The pump states that a tick conserves the delivered plus the remaining.
- OCL as qed's semantic reference and exchange format (`docs/guide/ocl.md`): conditions, values and transformation terms are a strict, two-valued subset of OCL 2.4. `qed export --ocl` writes rules, ranges, initial values, events (each a chain of its transitions as one postcondition, with `@pre`) and operation contracts; `qed import --ocl` reads them back as a patch, refusing OCL outside the subset with the line and the reason (new crate `qed-ocl`). Transformation runs now stop where OCL gives `invalid`: `the first of` an empty list, navigation from nothing.
- Model transformations written in qed (step 21, `docs/guide/transformations.md`).
  A controlled natural language for mappings between metamodels
  (`Make a Branch from a Transition:`), with derived attributes, lookups
  by id, comprehensions and containment queries. Its structure is a
  self-hosted metamodel (`model/self/transformation.tuml`). The parser and
  canonical printer are in `qed_model::tuml::transformation`, the
  interpreter in the new crate `qed-transform`. `qed transform`, plus
  `qed check`, `qed fmt` and `qed parse` on transformations.
- The procedure transformation is now written in qed
  (`model/transformations/procedures.tuml`), and it is the one qed runs. It
  gives exactly the procedures of the hand-written Rust oracle on every
  model of the repository. Seven wrong edits of it are each caught.
- The `self` cartridge derives no `DecidableEq` in Lean for nested
  inductive types (a class holding a list or an optional value of itself),
  or for what contains them.
- Procedures (step 21a, `model/self/procedure.tuml`): what each event of a
  bounded class does, independent of the language: arguments checked
  first, branches tried in order, the states where the event is refused.
  `qed view MODEL --target c --procedures` prints them. An interpreter of
  procedures (`qed-sim`) agrees with the model's interpreter at every step
  of the derived tests, on every model of the repository, and wrong
  procedures (refused states, conditions, ranges, targets) are caught.
- VerilogEval census (step 19d, deterministic, `scripts/verilog-eval-census.py`,
  `docs/benchmarks/verilog-eval.md`). Yosys elaborates each reference and
  sorts it by the constructs a qed model would need. 12 of 156 problems are
  in reach today; with combinational outputs, 58; adding bit vectors, 126.
  Those two constructs are the next hardware language step.
- `qed conform DIR --model MODEL` (step 18d, first rungs of the conformance
  ladder). An interpreter of the model's state machines (`crates/sim`)
  derives tests: boundary values of parameters and of the model's
  constants, a breadth-first search, a branch-distance search toward every
  transition not yet fired, and seeded random walks. Integrator's functions
  are test inputs. The tests run back to back on the model and on the
  embedded C, and the command prints the shortest test where they differ.
  Pump, sampler and probe conform and fire every transition. Condition
  mutants are killed: all of them on the pump and the sampler, and all but
  two equivalent ones on the probe.
- The embedded C carries ACSL contracts, proved by Frama-C WP and Alt-Ergo
  (`scripts/check-frama-c.sh`, in CI through the official Frama-C image).
  There is a predicate per class (ranges and arithmetic rules). The rule
  check is proved right, and every event keeps the object valid and leaves
  it unchanged on failure. When every rule is stated, no event ever fails
  its rule check: the gate's proof, redone on the C. There is no overflow,
  unsigned wrap, lossy cast or out-of-bounds access. Loop invariants and
  variants are written for every loop. Library operations carry their
  contracts. Pump, sampler and probe: 1,051 goals, all proved, and a
  self-test that a loosened guard fails.
- `scripts/install-tools.sh`: the tools of the checks (Rust with its
  targets, wasm-tools, elan, cppcheck, Verilator, Yosys, z3, the Arm
  compiler, the Frama-C image), as in CI.
- `qed lift DIR --model MODEL --profile PROFILE`: edits of generated code
  lifted back into a model patch (roadmap step 18c), by the generators
  themselves. Candidate model changes are proposed for each edited region
  (numbers, one off for strict comparisons, names in the model's spelling,
  comparisons, description phrases), and each candidate is regenerated. A
  candidate is accepted only when regeneration reproduces every edit and a
  `Replace:` patch reaches it, then the gate runs. Other places that follow
  from the same elements are reported. Edits with no counterpart are refused
  with their model element. New crate `qed-roundtrip`; the `lift` tool of
  `qed mcp`; the guard hook points to it.
  - The lens laws are tested on every domain model and profile: GetPut, and
    PutGet for 204 single-number and single-name edits, complete or in one
    place.
- `qed lift` reads Go (packages from `go.mod`, receivers, embedded types,
  `TestX` functions), Java (packages, nested types, overloads, `@Test`
  methods) and TypeScript and JavaScript (ES imports and re-exports,
  `require`, workspace packages by their `package.json` name, root paths;
  `describe`/`it`/`test` calls named by their titles; test scripts).
  Retrieval recognises a source path of any language in an issue.
  Multi-SWE-bench held-out: Go reaches 89% of failing tests with 1.9% of
  the suite selected; Java 96%, TypeScript 73% (`benchmarks/swe-ceiling.md`).
- `qed lift DIR --check`: imports of the codebase's own modules that name
  nothing there (`C.Import`), functions declared in a header and defined
  nowhere (`C.Undefined`). C++ reading: stand-alone macro calls (namespace
  macros) no longer swallow what follows, partial specialisations keep
  their name, `A::A::f` is `A::f`; a `.h` with C++ syntax is C++ in a C
  codebase; Fortran headers and CMake build trees are not read.
- `qed check DIR` checks every model under DIR, then the models together
  (the assembly gate, `lean/Qed/AssemblyGate.lean`): `uses` names a model of
  the assembly (`A.Uses`), names are unique (`A.Unique`), a library is not an
  own model (`A.Library`); dependency cycles are reported once per tangle
  with a checked cycle (`A.Cycle`, warning). `qed lift --tuml OUT` then
  `qed check OUT`: the Python standard library in 4 seconds.
- The gate finds incoherent models: a new object that breaks a rule of its
  class (`R.InitialRule`, an error); a rule no value within the ranges
  meets (`R.Never`), a transition whose condition never holds (`SM.Never`),
  a reachable state with no way out that is not final (`SM.Stuck`), a state
  from which no final state is reachable (`SM.Progress`), all warnings proved
  true (`lean/Qed/Gate/Coherence.lean`).
- `qed lift` reads C++: namespaces, classes and members (in the class or
  `A::f` out of it), aliases, templates, googletest, Catch2 and doctest
  tests; a header declaration and its definition share a qualified name.
  C and C++ conditional branches that open one body differently are read as
  alternatives (the last). C arrays with initialisers are concepts.
  `qed-bench swe --lang` takes a list (`c,cpp`), maps googletest names, and
  reports tests that run a program (reached through `main`) apart.
  Multi-SWE-bench C++ held-out: a gold file in the top 5 for 96% of tasks.
- `qed lift` reads Rust and C as well as Python: Cargo packages and targets
  (`[lib]`, `[[bin]]`, `src/bin`), `use` trees, paths in bodies, `impl`
  methods, `#[test]` and macro-written tests, doc comments; C functions,
  types, globals, macros, both branches of `#if`, and one global namespace.
  Tests that can only run a binary depend on its `main`. Build outputs are
  skipped at the root only. `qed-bench swe` reads Multi-SWE-bench rows
  (`--lang rust|c`); `scripts/multi-swe-ceiling.sh`. Held-out results: a
  gold file in the top 5 for 82% of Rust tasks and 69% of C tasks
  (`docs/benchmarks/swe-ceiling.md`).
- The guide shows how an operation defined in code becomes a port, by a
  patch giving it a contract.
- The structure level in the language: `Model Orders, version 1, uses
  Catalog and the library Stripe.` (a model is one module of an assembly of
  loosely coupled models); `A Basket is defined in code.`, `Operation place
  order is defined in code.` (a symbol that is not a name in quotes). A patch
  that adds a class or an operation of the same name makes the element
  precise. Metamodel: `Model.uses`, `Model.libraries`, `Model.declared`,
  `CodeElement`, `CodeKind` (recorded session `self-code`); IR fixtures,
  schema, exported grammar and editor words updated. `qed lift DIR --tuml
  OUT` writes one canonical, gated model per Python module
- `qed lift --rank`: file paths (tracebacks) and qualified names the text
  names, identifiers weighted by rarity; impact through pytest fixtures.
  SWE-bench Verified, held-out split: a gold file first for 49% of tasks
  (was 43%), in the top 5 for 78% (71%), top 10 for 86% (83%).
  `qed-bench swe --split dev|test`. Roadmap step 19 lists Multi-SWE-bench,
  SWE-bench Multilingual, Pro and SWE-rebench, SWE-PolyBench, Loc-Bench,
  Defects4J, VerilogEval, RTLLM and CVDP
- `qed-bench swe` and `scripts/swe-ceiling.sh`: the deterministic ceiling on
  SWE-bench Verified, no LLM. First results on all 500 tasks
  (`docs/benchmarks/swe-ceiling.md`): a gold file in the top 5 for 71% of
  held-out tasks; the impact of the gold patch reaches 77% of the tests that
  must flip, selecting a median 6.8% of the suite; the outline of the gold
  files is a seventh of their tokens
- `qed lift DIR`: the structure level of an existing Python codebase, lifted
  deterministically (declarations only, no LLM): modules, classes, functions,
  attributes and their resolved dependencies, libraries as external concepts;
  `--outline`, `--impact` (concepts and tests a change reaches) and `--rank`
  (files an issue is about, BM25). New crate `qed-lift`; guide page
  "Existing code"
- Design: reverse engineering is deterministic, with precision per concept
  (structure, contract, behaviour, executable), typed ports between generated
  and hand-written code, and concurrent evolution as a merge of patches
  (roadmap step 18, research report); public benchmarks and the deterministic
  ceiling study (step 19, `docs/benchmarks/plan.md`)
- Research: reverse engineering models from existing projects and lifting
  edits of generated code back into the model
  (`docs/research/reverse-engineering.md`, four topic notes); roadmap step 18 and the README's
  mission.
- One pass (step 13, first part): every problem reading a model or a patch
  at once, in source order: all syntax errors (a patch now resumes at the
  next `Add`, `Replace` or `Remove`), each patch operation that does not
  apply, and every name that does not resolve. A declaration, attribute,
  case or transition with a problem is skipped and the rest read; uses of a
  skipped element are not reported again. Before, only the first name
  problem was reported.
- Fixes with applicability (`qed_model::tuml::fix`): a misspelled name is
  compared with the names of the right kind in scope; the nearest is applied
  automatically when it is the only plausible one, otherwise suggested.
  `qed fix MODEL [--patch PATCH] [--dry-run]`, `qed apply --fix`, the MCP
  `apply` tool and the change loop apply them and say so (the transcript
  records `corrected`); `qed check`, `qed apply` and the language server
  show the fixes with each problem.
- Syntax repair (Burke–Fisher): each single-token repair the grammar allows
  at an error is tried and kept if the declaration then parses; exactly one
  is applied automatically. The parser recovers per transition and per
  attribute; names are resolved even where another declaration has a syntax
  error (names in the skipped lines are not reported).
- Visual change review (step 12): the change set finds renames and moves
  (a removed and an added element alike but for the name or the owner) and
  folds the elements that only follow a rename; one sentence per change and
  a badge (`+4 ~1 ⇄1 -1`). The review page puts the sentences first, then one
  merged class diagram (green added, amber changed, blue renamed, red dashed
  removed), with before and after folded. `qed diff --format term`: coloured
  boxes per class with changed words in place (`wdiff` marks without
  colours); `qed diff --patch` reviews a patch without applying it;
  `--format json` gives the change set. Merged state diagrams (removed
  states and transitions kept, transitions marked `+`, `~`, `−`). VS Code:
  **qed: Review the change** (a model since its last commit, or the open
  patch against its model). The documentation book draws Mermaid diagrams
  and shows the refunds review as an example.
- Embedded C: structure members ordered by alignment, widest first (model
  order within a width), so there is no padding between them: the probe's
  state is 18 bytes instead of 20, the sampler's 24 instead of 26, and the
  code is smaller. `scripts/measure-resources.sh` compares the state of the
  generated C and circuit with the least the model needs (bits and bytes),
  with code size, stack and cells (`docs/benchmarks/resources.md`); CI puts
  the table in the job summary. no_std Rust: a list's count is the smallest
  unsigned type that holds the largest list (`u8` here, was `usize`): the
  sampler's state is 24 bytes instead of 28, the probe's 20 instead of 24.
- `qed-bench gate` adds five faults a model can have and still parse:
  comparison reversed, bound moved by one, transition to another state,
  `otherwise` removed, transition removed (88 sites). It also reads parse
  errors (severity `error`), which it ignored. For faults that pass the
  gate it records whether the gate warns and whether a review hazard says
  what changed: all 53 do.
- Review hazards say what changed: a condition with one comparison changed
  is "reversed", "weaker" or "stronger", with both texts (transitions and
  cases of operations, inside quantifiers too); a transition replaced on the
  same event from the same state is "now becomes T instead of S" (it was
  "the event is no longer accepted", which was false).
- `SM.Reachable` gets concrete hints: a state reached only from another
  unreachable state follows from it ("change nothing here"); otherwise the
  one transition whose event is named after the state is named, with its
  target to write.
- `qed fix` repairs a name whose swapped letters make it start in lowercase
  (`lPaced` for `Placed`): it tries the capitalised names of the model within
  two edits and applies the one strictly nearest (two swapped letters count
  as one edit). `qed-bench faults`: every single fault restored; with five
  faults `qed fix` restores 84% → 98%, rounds after it 0.16 → 0.03; no
  wrong fix.
- The parser expects `then` after a comma that follows a transition's target
  or condition, and `initially` after a comma that follows an attribute's
  type (the only words the grammar allows there), so a dropped keyword is
  reported where it belongs and `qed fix` inserts it. `qed-bench faults`:
  dropped keywords restored 53% → 100%; with five faults, shown in the first
  report 85% → 99%, `qed fix` restores 38% → 84%, rounds after `qed fix`
  1.02 → 0.16. No wrong fix.
- `qed trace MODEL [FILE:LINE...]`: the model element a place in generated
  code comes from, and its line in the model; without places, findings of
  gcc, clippy, cppcheck or Verilator read from standard input, each followed
  by `= model: …`. `--coverage` measures the share of code lines traced to
  an element within a class: C 81–100%, SystemVerilog 87%, no_std Rust
  50–87% (its fields and accessors now name their elements).
- no_std Rust: an event keeps its result through `commit(&next)` instead of
  a copy of the state, and each transition sets its state before its
  effects, so transitions that differ only in their target share their code.
  Cortex-M4 code of the sampler 794 → 700 bytes (its C: 668), of the probe
  576 → 524.
- no_std Rust: conditions over a list (`there is`, `for each`, element
  ranges) and sums are plain loops on the list (`any_int`, `all_int`,
  `sum`) instead of iterator adapters, which rustc instantiated once per
  condition: Cortex-M4 code of the sampler 1002 → 794 bytes, of the probe
  672 → 576. The pump's three extra flip-flops are explained: the 3-bit
  `status` output.
- `SM.Exclusive` (a gate warning, proved sound in Lean): two transitions from
  the same state on the same event that may both happen, unless a part of
  each condition excludes the other (opposite comparisons of the same
  calculation, two enumeration values, `there is` against `for each`); a
  transition without a condition rivals any other. The concrete hint adds
  the opposite of a part of the rival's condition. Problems that only follow
  from a range written backwards now say so ("change nothing here") instead
  of proposing a condition no value meets. `qed-bench gate` counts a repair
  only without warnings and reports how many are restored exactly: 34 of 34
  repaired in one round; every error of the benchmark now has a concrete
  hint (backwards ranges 52% → 100%, removed conditions 71% → 100%: a
  calculation without the attribute itself is bounded as a whole).
- The range gate narrows a calculation as a whole: a condition such as
  `if the delivered plus the remaining is at most 5000` bounds that sum where
  the effect uses it (Lean: `known`, `addFact`, proved sound). The concrete
  `R.EffectRange` hint proposes it for a calculation with another attribute.
- Rationale, impact and risk (step 14): reviews name **hazards** first,
  each a sentence with a category (safety, data, interface, behaviour,
  resources) and an icon, found by typed rules per kind of change and
  element, counted, never scored; range changes drawn on a number line.
  `qed diff --impact` (or `--profile P`) generates every profile before and
  after and lists the generated files and lines each changes, and profiles
  that start or stop taking the model. `--because TEXT`: the requester's
  rationale, labelled. `qed diff --format json` is one object: changes,
  hazards, impact, because. Changes are listed most significant first,
  related changes together; changed interface files (WIT, C headers, SQL
  schemas, HTTP API) are named. `qed change --review` puts the request
  first as the labelled rationale.
- The review study: protocol, six tasks whose changes all pass the gate
  (`model/fixtures/study/`, `docs/study/tasks.tsv`), an answer key, and
  `scripts/study-materials.sh`, which writes each task in three conditions
  (text diff, review page, review page with hazards; `QED_HAZARDS=off`)
  and one booklet per Latin-square group.
- The end-to-end check of the generated shop reports its image size,
  memory and request latency (p50/p95/p99) in the CI job summary.
- Speed: the Lean gate decodes and prints JSON with its own module
  (`lean/QedJson.lean`, Lean's core library only) instead of
  `Lean.Data.Json`, and the `self` cartridge generates explicit codecs for
  qed's IR: the gate binary is 6 MB instead of 124 MB and starts in
  milliseconds; `qed check` is 3 to 10 times faster, generation 2.5 to 6
  times (`docs/benchmarks/speed.md`). Canonical JSON unchanged.
  `qed-bench speed`: median time of each qed step per model; CI puts it in
  the job summary.
- Concrete gate hints: for `R.EffectRange` the exact condition that keeps
  the attribute in range (`if the level is at most 80`), for
  `R.RangeEmpty` the bounds in order, for `R.InitialRange` the nearest value
  that fits, computed from the model; also for contracts and event
  parameters. `qed-bench gate`: every site of three gate faults in the
  domain models through the real gate, a literal repairer applying hints as
  written: 34 of 34 repaired in one round with concrete hints, 2 with the
  gate's generic ones (`QED_HINTS=generic`). Reproduced in CI.
- One report of every tool: `qed check MODEL --profile P` (repeatable), the
  MCP `check` tool's `profiles` and `qed change --profile P` add what each
  profile's lowering, platform gate and cartridges refuse (rules
  `Gen.<cartridge>`, `Lower.<profile>`), located in the model, in the same
  report as the gate's. Recorded session `pump-patient`.
- `qed-bench faults`: a fault-injection benchmark without LLM (misspelled
  names and dropped keywords in the example models; an oracle repairer).
  With five faults, rounds fall from 5.0 (first problem only) to 1.44 (all at
  once) and 1.02 after `qed fix`; `qed fix` restores 88% of single-fault
  models and never makes a wrong fix. Results in
  `docs/benchmarks/results/faults.json`, reproduced in CI.
- Library operations (step 11c): an operation with a body of cases
  (`Operation NAME ... gives T:` then `- VALUE if CONDITION`, `- refuses
  if CONDITION`, `- VALUE otherwise`), the first whose condition holds
  deciding. Lean rules `L.Body`, `L.Cover` and `L.Meets`
  (`lean/Qed/Gate/Library.lean`) with the theorem `body_meets`: a body that
  passes the gate meets its contract. The range proofs now also narrow by
  conditions known to be false (`refineFalse`), so each case is proved
  knowing that the cases before it did not apply; body calculations are
  checked for overflow. Embedded C generates a `static` function and no_std
  Rust a private function for each library operation the model calls, with
  no check of the result; the `Library` trait and C declarations list only
  bridges. `qed context` shows bodies only at the full level. New reserved
  word `otherwise`; IR `Operation.cases` and `Case`. no_std Rust writes
  range comparisons with `contains`, as clippy asks. The probe example
  classifies a faulty sensor with library operations.
- Bridges (step 11b): `Operation NAME with P (T) and ... gives T [or refuses].`
  declares an operation of a library by its contract, and a transition calls
  it with `set the X to the result of NAME with (A, B) [or refuse]`. Lean gate
  rules `B.Contract`, `B.Call`, `B.Pre`, `B.Post` and `B.Refusal`
  (`lean/Qed/Gate/Bridges.lean`, with soundness theorems); call arguments are
  also checked for overflow (`R.Overflow`). Patches add, replace and remove
  operations (`Remove operation NAME.`). Embedded C declares one function per
  operation for the integrator; no_std Rust declares a `Library` trait passed
  to the events that call one; both check each result against the contract
  and turn a refusal into the event's refusal. New target construct "a call
  to an operation", refused by SystemVerilog and WIT; services refuse calls
  for now. IR: `Model.operations`, `Transition.calls`, `Parameter.capacity`;
  bounded view: `operations`. Example `model/domain/probe.tuml`, generated
  into `generated/embedded/probe`, with C and Rust behaviour tests.
- Generation of bounded lists and texts (step 11.2). Services: arrays
  (`bigint[]`, `text[]` restricted to an enumeration's values) checked with
  `cardinality`, `varchar(N)`, `Vec`/`String` fields whose sizes, element
  ranges and lengths are checked with the rules, parameters longer than their
  length refused, `add`/`clear` effects; new PSM column fields `maxElements`
  and `maxLength` with the platform rule `P.Column`. Embedded: C stores a list
  as an array and a count, with one static function per sum or quantifier;
  no_std Rust generates a heapless `List<T, N>`; the target construct "a list
  without a maximum" (refused by C and Rust, which now accept bounded lists).
  WebAssembly components return lists as `list<T>`. The bounded view, target
  and platform metamodel changes are the sessions `self-bounded-lists`,
  `self-target-lists`, `self-psm-lists`. New example `model/domain/sampler.tuml`
  with C and Rust behaviour tests. `R.ListFull` now counts every value one
  transition adds.
- Bounded lists and texts in the action language (step 11.1): `list of at
  most N`, `text of at most N characters` (attributes and parameters), `the
  number of the L`, `the sum of the L`, `the length of T`, `T contains U`,
  `there is a X of the L such that …`, `for each X of the L, …`, and the
  effects `add V to the L`, `clear the L`. The metamodel change is recorded as
  the session `model/sessions/self-collections`. The Lean gate gives them a
  semantics (lists in `Env`, sizes in `Fits`) and proves the new rules sound:
  `R.ListFull`, `R.TextLength`, `R.Aggregate`, `R.Length`, `E.UpdateTarget`,
  `E.UpdateType` (`lean/Qed/Gate/Lists.lean`); `R.EffectRange` covers added
  elements.
- qed for coding agents (step 10b): `qed mcp`, an MCP server (tools
  context, grammar, check, apply, review, render, generate, complete; paths
  stay inside the project; instructions sent at start-up); one instructions
  source rendered by `qed agent-files` as a Claude Code skill, `AGENTS.md`
  and `GEMINI.md`; `qed guard`, a hook refusing edits of generated files and
  existing models; a Claude Code plugin and marketplace
  (`/plugin marketplace add Alter-Ego-Eng/qed`), a Gemini CLI extension.
  qed's own repository uses them (`.mcp.json`, `.claude/settings.json`,
  pinned copy via `scripts/pin-qed.sh`).
- Documentation site: `pages` workflow publishing the mdBook to GitHub Pages,
  off until a maintainer enables Pages and sets `QED_PAGES=true`.
- Benchmark harness `qed-bench` (`crates/bench`): runs the change tasks of
  `bench/suite.toml` through `qed change` (recorded patches or any LLM client
  via `--command`), with hidden acceptance checks (elements, events,
  deterministic generation, expected refusals) and per-run metrics; report
  with Wilson intervals. Replay results committed and reproduced in CI;
  `bench` workflow for LLM runs, by hand.
- Packaging: release workflow (archives of `qed` and `qed-check` for Linux,
  macOS and Windows with checksums, smoke-tested; draft release on `v*`
  tags), container image (`Dockerfile`, ghcr.io on tags); `qed` finds the
  gate next to its executable; `qed --help`, `qed --version`. The CLI
  package is now `qed-cli` (crates.io naming scheme).
- Language metamodel `model/self/language.tuml` (generated Rust and Lean
  types): `qed language` computes the words and their roles (opener,
  connector, type word, value) from the grammar; the TextMate grammar and
  the VS Code language settings are generated from it (`--format
  textmate|editor`); the Lean language gate (`--check`, rules `L.Unique`,
  `L.Spelling`, `L.Grammars`, `L.Types`, `L.Values`, proved sound) checks it
  and that the type words are exactly the IR's built-in types. Rust/Lean
  agreement covers it.
- `qed lsp`, a language server (no new dependencies): diagnostics (every
  syntax error as you type, the Lean gate on save), completion from the
  parser's expected sets and the model's names (for patches, of the model
  they name), hover, go to definition, outline, quick fixes (insert the only word allowed;
  nearest name of the right kind; add a new state or attribute). VS Code extension in
  `editors/vscode` (thin client; syntax colouring generated by
  `qed language --format textmate`; "Show the model as a document");
  CI tests it and builds the `.vsix`. Editor guide with Neovim and Helix.
- Roadmap: the action-language evolutions (steps 11 to 11c), each construct
  with its Lean semantics and gate rules: bounded collections and text
  (`for each item of`, `the sum of`, `the number of`, `there is … such
  that`, `the length of`, `contains`; stated maximum sizes, proved like
  ranges); bridges (external operations with typed contracts, bound per
  target to libraries such as serde, checked at every call); library models
  (operations written in the action language, proved against their
  contracts; readers see only the contracts).
- Parser error recovery and expected sets: syntax errors carry what the
  grammar allows at their position (recorded from the parser's own probes at
  the furthest token, so they are exact); the parser resumes at the next
  declaration and `qed check` reports every syntax error at once;
  `tuml::problems` and `tuml::expected_at` (completion at a cursor) for
  editors.
- `model review` workflow: on a pull request that changes a model, one
  comment (updated on each push, also in the job summary) with the review of
  each changed model, sentences and Mermaid diagrams before and after
  (`scripts/review-changes.sh BASE [HEAD]`).
- Formal proofs of the generated SystemVerilog (`scripts/check-formal.sh`,
  in CI): a `` `ifdef FORMAL `` section states, from reset, that ranges, rules
  and enumerated encodings hold, that every narrowing cast is lossless, and
  covers every transition; Yosys and yosys-smtbmc (z3) prove the base case and
  k-induction and reach the covers; a weakened condition must make the proof
  fail (self-test).
- The change loop, `qed change`: a source proposes a patch, the grammar and
  the Lean gate check it, every problem goes back (Markdown report), up to N
  rounds; the model is written only by a patch that passes. Sources: recorded
  patches, any command (JSON on stdin), the Claude Messages API (cached
  prompt, append-only rounds, adaptive thinking, server-side fallback; feature
  `claude`). Transcripts record each round and its tokens; recorded sessions in
  `model/sessions/` replay byte for byte in CI (`scripts/check-sessions.sh`).
- Workspace scaffolding: `qed` command, cartridge API, Lean project, CI.
- Self-hosting seed: IR generated from `model/self/qed.tuml` (Rust, Lean).
- Canonical IR JSON, identical in Rust and Lean; JSON Schema (`qed schema`).
- `.tuml` controlled natural language: deterministic parser, canonical printer,
  error messages with positions (`qed parse`, `qed fmt`).
- `self` cartridge and `qed gen PROFILE [--check]`: qed regenerates its own IR
  (Rust and Lean) from `model/self/qed.tuml`, and CI checks the fixed point.
- Lean verification gate: 15 rules (structure, state machines, expression
  typing), each with a specification, a checker reporting every violation with
  a fix hint, and a soundness proof; `Qed.gate_sound` ties them together.
  `qed check FILE [--json]` runs it. Golden diagnostics in `model/fixtures/gate/`.
- Patches (`.tpatch`) in the model language: `Add:` (merging into existing
  elements), `Replace:`, `Remove`; errors point into the patch and list the
  existing targets. `qed apply MODEL PATCH [--dry-run] [--json]` writes the
  model only if the patch applies and the Lean gate passes.
- `qed grammar model|patch --format ebnf|gbnf|lark [--vocabulary MODEL]`:
  grammars for constrained decoding from one definition; with a vocabulary,
  patch targets are restricted to the model's elements. CI checks the Lark
  export against every model, patch and documentation example.
- Markdown presentation in models and patches is layout for the lexer:
  heading markers, `*` bullets, emphasis and code markers around words.
  Markers inside a word, unbalanced or stray markers are errors with exact
  positions; `qed fmt` removes the decoration.
- Descriptions: free Markdown text on every element (`>` lines), kept
  verbatim and ignored by the gate. `qed fmt` prints them canonically, using
  one-item-per-line states and values when needed. Patches add or replace
  them. The grammar exports describe them, and the `self` cartridge turns
  them into Rust and Lean doc comments, through shared escaping helpers
  (`qed_cartridge_api::doc`).
- `qed context MODEL --detail structure|summary|full`: the model as an LLM
  should see it, with no descriptions, their first sentence, or all of them.
- Cartridges for deployment profiles (`qed gen local|cloud --model MODEL
  [--out DIR]`, gates included): `sql-postgres` (schema with comments from
  descriptions), `rust-axum` (a complete service: domain types, rules and
  life cycles as pure Rust; CRUD and event routes; static-token or OIDC
  authentication; JSON logs; OTLP traces and metrics; schema creation),
  `deploy-compose` (Compose, collector, generated secrets) and `deploy-k8s`
  (Deployment, Service, autoscaler, disruption budget, network policy, TLS
  Ingress). Generated Rust is rustfmt- and clippy-clean; CI builds every
  model's service and runs the shop end to end with Docker Compose.
- `qed_cartridge_api::rust`: Rust names and expression translation shared by
  the `self` and `rust-axum` cartridges (toward qed generating its own crates).
- Platform model: reserved CPU and memory per service replica (profile keys
  `cpu_millicores`, `memory_mebibytes`); OTLP goes over HTTP (port 4318).
- MDA lowering (`qed-mda`, `qed lower MODEL --profile local|cloud`): a domain
  model becomes a platform-specific model (PSM) with tables, columns, keys
  and comments, an API (CRUD plus one operation per state-machine event),
  security, observability, scaling and deployment components. Typed profiles
  reject unknown keys.
- PSM metamodel `model/self/psm.tuml`, generated into Rust and Lean by the
  `self` cartridge, which now generates every model a profile lists. Rust and
  Lean agree on PSM JSON. `qed schema --platform` prints its JSON Schema.
- Lean platform gate: 8 rules (`P.Auth`, `P.SecretValue`, `P.SecretRef`,
  `P.Tls`, `P.Route`, `P.PrimaryKey`, `P.ForeignKey`, `P.Replicas`) with
  `platform_gate_sound`. `qed lower` runs it on every result, and
  `qed check FILE.psm.json` runs it on any PSM. Review page of a PSM
  (`--format markdown`) with an entity-relationship diagram.
- Gate diagnostics carry source locations: `file:line:column` of the element
  in the model, or in the patch that wrote it (`tuml::parse_located`,
  `tuml::apply_located`). `qed check` and `qed apply` take
  `--format text|json|markdown`; the Markdown report quotes the offending
  line (a rule with its condition).
- Review projections (`qed-review` crate), as Markdown pages with Mermaid diagrams:
  - `qed render MODEL`: a documentation page with a class diagram,
    description tooltips, state diagrams and every description;
  - `qed diff OLD NEW [--json]`: a review page listing each changed element
    in the language, with class and state diagrams before and after and the
    changes highlighted;
  - `qed apply --review FILE`: writes the review page of a patch.

  Model text is escaped for Mermaid and Markdown. Committed example pages
  live in `model/review/`, and CI renders every diagram with mermaid-cli.
- Integer ranges and initial values in the language:
  `- rate: integer from 0 to 1200, initially 0`, and ranges on event
  parameters (`with dose (integer from 1 to 100)`). New metamodel element
  `Range`; `Attribute` gains `range` and `initial`, `Parameter` gains `range`
  (IR JSON: new fields, `null` when absent). Grammar exports updated.
- Lean range rules with soundness proofs (`Qed.Gate.Ranges`): `R.RangeType`,
  `R.RangeEmpty`, `R.InitialType`, `R.InitialRange`, `R.EffectRange` (every
  effect keeps a ranged attribute within its range, using the ranges of what
  it reads and the comparisons of the transition's condition) and
  `R.Overflow` (no intermediate result leaves 32-bit integers). They are
  stated over an evaluator of expressions; interval arithmetic, including
  signed multiplication, is proved correct. The gate now has 22 rules.
- `embedded` profile and `c-embedded` cartridge: C11 for microcontrollers,
  written with MISRA C:2012 in mind: fixed-width types chosen from the ranges,
  no heap, status codes, transactional events, traceability comments with
  model ids. Unsafe models (integers without ranges, values without initial
  values, decimals, text, references) are refused with the element at fault.
  Profiles without a `[deployment]` section generate from the checked model
  alone (`generated/<profile>/<model>/<cartridge>/`).
- Example model `model/domain/pump.tuml`: an infusion pump controller, with
  its generated C committed and a hand-written C behaviour test. CI compiles
  it with strict warnings, runs the test and the cppcheck MISRA checker
  (`scripts/check-embedded.sh`).
- The `rust-axum` cartridge honours ranges and initial values: out-of-range
  values break a rule (`422`), out-of-range parameters refuse the event, and
  absent fields of a new object take their initial values.

- `hardware` profile and `verilog` cartridge: synthesisable SystemVerilog
  (a package of enumerations, one module per class) with registers exactly
  as wide as the ranges, one event per clock cycle with range-checked
  parameters, transactional updates with a status output, and ranges and
  rules as SystemVerilog assertions. The pump's RTL is committed; CI lints it
  with Verilator `-Wall`, simulates a hand-written testbench and synthesises
  it with Yosys (`scripts/check-hardware.sh`).
- The bounded view of fixed-size cartridges is generated from
  `model/self/bounded.tuml` (AndroMDA-style metafacade shape, hand-written
  logic); `qed view MODEL --target NAME` prints it (`qed schema --view`), and
  Rust and Lean agree on its JSON. What a target cannot store is stated in its
  target model (`Refused:`), and refusals use that text; the target gate
  requires fixed-width targets to refuse unranged integers and wide ranges
  (`T.Refuses`). Unbounded storage and prefix-and-suffix escapes for the new
  Lean target model, which the `self` cartridge now uses to escape Lean
  keywords (`«class»`): a latent bug the bounded metamodel revealed.
- `wasm-tools` checks of the component: valid, imports nothing, exports
  exactly the generated interface.
- Target models (`model/targets/{c,rust,systemverilog,wit}.tuml`): the
  conventions of each target language in controlled natural language (the
  first type that holds a range, reserved words and their escape, statuses by
  meaning), instances of the new metamodel `model/self/target.tuml`. `qed
  fmt`, `parse`, `check`, `grammar target` and `schema --target` support
  them. The Lean target gate (`T.TypeRange`, `T.Covers`, `T.Exact`,
  `T.Unique`, `T.Escape`, `T.Outcomes`) checks them, with `choose_sound` and
  `choose_total`; every cartridge now reads its tables from them, with
  byte-identical output.
- `rust-no-std` cartridge (in the `embedded` and `wasm` profiles): a
  `#![no_std]`, `#![forbid(unsafe_code)]` crate with private fields of the
  smallest type for each range, `Result<(), Refusal>` events that change
  nothing when refused, `i32` calculations and `TryFrom` conversions that the
  gate proves safe. rustfmt- and `clippy::pedantic`-clean; a hand-written test
  with a 100,000-event random walk; builds for `thumbv7em-none-eabihf`.
- `wasm` profile and `wasm-component` cartridge: a WIT interface generated
  from the model (enums, one resource per class, events returning
  `result<_, refusal>`, model descriptions as documentation) and a `no_std`
  wrapper around the same core. The pump component is about 16 KB and imports
  nothing; CI runs it in a wasmtime host with an empty linker
  (`scripts/check-wasm.sh`).
- `qed_cartridge_api::bounded`: the bounded view of a model shared by the C
  and SystemVerilog cartridges, with the same refusals for both.

### Changed
- Rule names in generated messages are written in the model's words
  (`rule "non negative total"`).
- Gate rule `S.Identifier`: every name in the IR is an identifier (16 rules).
- Research notes on the standards
  (`docs/research/notes/executable_uml_and_standards.md`).
- Metamodel: diagnostics carry an optional `hint` (changed in
  `model/self/qed.tuml` and regenerated by qed itself).
- Paper draft (`docs/paper/qed.tex`, pdflatex) with a bibliography taken from
  the research notes.
- Documentation: user guide, tutorial, reference, research bibliography, paper notes.

