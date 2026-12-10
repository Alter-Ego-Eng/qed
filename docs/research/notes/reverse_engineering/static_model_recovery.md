# Classic (non-LLM) reverse engineering of models from code: static model recovery

Scope: methods and tools (2000–2026, with older seminal works) that recover structural models (data models, constraints) and behavioural models (state machines, business rules) from existing code, with reported accuracy and limits, and what qed's reverse-engineering feature should take from each.

Legend for each source: **[OPENED]** = I fetched and read the full text or the primary page during this research. **[SEARCH ONLY]** = details come from search-result metadata or abstracts, page not fully opened. **[CITED-IN]** = known only from another paper's bibliography that I opened; not opened itself. OA = open-access full text.

## Standards and frameworks for model-driven reverse engineering (OMG ADM/KDM/ASTM, MoDisco)

### Takeaway
The OMG Architecture-Driven Modernization (ADM) family (KDM, adopted as ISO/IEC 19506:2012) standardises a *metamodel for representing existing software* for tool interchange, and MoDisco is the reference open-source Eclipse implementation that splits model-driven reverse engineering into **model discovery** (code to raw model) and **model understanding** (transformations to useful views). Neither recovers state machines or invariants by itself; they give an intermediate-representation architecture qed can mirror.

### Cited Findings
- ISO/IEC 19506:2012, "Information technology — OMG Architecture-Driven Modernization (ADM) — Knowledge Discovery Meta-Model (KDM)", 1st edition April 2012; defines a metamodel for representing existing software assets, their associations and operational environments; stated purpose is interchange between vendors' tools; listed as reviewed and confirmed in 2025. ISO text is paywalled (the OMG text is free). [SEARCH ONLY] — [ISO 32625](https://www.iso.org/standard/32625.html)
- KDM was issued by OMG (document ptc/06-06-07); ASTM (Abstract Syntax Tree Metamodel) and SMM appear in the ADM family, but I could not open the OMG ADM page (HTTP 522) and found no primary text describing the ASTM–KDM relationship. [SEARCH ONLY] — [Wikipedia: KDM](https://en.wikipedia.org/wiki/Knowledge_Discovery_Metamodel); OMG page tried: [omg.org/adm](https://www.omg.org/adm/)
- MoDisco: Brunelière, Cabot, Dupé, Madiot, "MoDisco: a Model Driven Reverse Engineering Framework", *Information and Software Technology* 56(8):1012–1032, 2014, DOI 10.1016/j.infsof.2014.04.007. Organised in "Model Discovery" and "Model Understanding" phases; ships a Java metamodel and discoverer; official Eclipse Modeling project. Elsevier version paywalled; an author preprint is on HAL / core.ac.uk (core.ac.uk returned 403 to me). [SEARCH ONLY] — [HAL hal-00534417](https://hal.archives-ouvertes.fr/hal-00534417); [core.ac.uk PDF](https://core.ac.uk/download/50617049.pdf); [Eclipse wiki](https://wiki.eclipse.org/MoDisco)
- Earlier MoDisco introductions: ASE 2010 tool paper and a 2010 book chapter (listed on the Eclipse wiki). [SEARCH ONLY] — [Eclipse wiki](https://wiki.eclipse.org/MoDisco)

### Inferences
- **qed takeaway (KDM/ASTM):** keep a two-level pipeline: a language-specific *syntax* model (ASTM-like; one per input language: C, Rust, Java, Python, TS, SQL, Verilog) and a language-neutral *knowledge* model (KDM-like: code elements, data, actions, platform), from which `.tuml` is produced. qed's IR can play the KDM role; it need not adopt KDM itself.
- **qed takeaway (MoDisco):** separate "discoverers" (deterministic, per language, fully traceable) from "understanding" transformations (abstraction, naming, state recovery) so each step can be checked and re-run; discoverers map naturally onto reverse "cartridges".

### Gaps
- Could not open the OMG ADM page or the MoDisco full paper, so MoDisco's reported evaluation (scale, industrial cases by Mia-Software) and the current KDM/ASTM version numbers are unverified.
- I found no source reporting measured accuracy for KDM-based extraction.

## Static extraction of state machines from code (embedded C, protocols, industrial reports)

### Takeaway
Two families exist: (1) **pattern/idiom-based** extraction (state variable + switch/if + assignment of constant), which is precise and traceable but only covers implementations matching the pattern (best reported: 74 of 100 industrial automotive state machines fully extracted, 8 partially); (2) **symbolic/concolic execution** over path conditions, which finds implicit state machines but explodes (up to 6,144 states / 19,127 transitions for one function) and needs user constraints to become readable. Industrial Dutch work (Philips, Océ, ASML) mostly uses **active automata learning** (black-box) rather than static extraction, with long run times and no completeness guarantee.

### Cited Findings
**Pattern-based**
- Grosche, Igel, Spinczyk, "Transformation- and Pattern-based State Machine Mining from Embedded C Code", ICSOFT 2020 (SciTePress), DOI 10.5220/0009769801040115. OA. [OPENED] — [PDF](https://www.scitepress.org/Papers/2020/97698/97698.pdf)
  - Normalises program and pattern (CIL-like, e.g. switch to if, `!=` to `==`), matches a pattern written in C with metavariables on control dependence graphs, extracts UML state machines with states, transitions, events, guards and actions, with fine-grained traceability to source.
  - Evaluation on industrial automotive code (286 handwritten .c files, 147,333 physical LOC): a simplified pattern produced 165 state-variable candidates; manual review (removing counters, externally fetched state, pointers) left 100 ground-truth state machines. Results: 74 completely extracted, 8 partially, 14 in 3 files "too complex for analysis", 4 "too complex for verification" (diagrams unreadable). Typical analysis time: seconds to a few minutes.
  - Limits: only nested-switch technique demonstrated; temporary variables and state machines spread over multiple files not supported; no hierarchical/orthogonal states; requires a fixed preprocessor configuration (variability-aware parsing is future work).
  - Ground-truth heuristic for a state variable: global or static local, compared with a constant in an if/switch, with at least one state change (constant assignment) control-dependent on that comparison.
- Knor, Trausmuth, Weidl (1998), "Reengineering C/C++ source code by transforming state machines" (title per Grosche bibliography, truncated): pattern-matched state machine code fragments for manual refactoring; defines the information a pattern must provide. [CITED-IN Grosche 2020]
- van den Brand, Serebrenik, van Zeeland, "Extraction of state machines of legacy C code with Cpp2XMI", Proc. 7th Belgian-Netherlands Software Evolution Workshop (BENEVOL) 2008, pp. 28–30. Finds nested if/switch; Grosche notes it supports simple syntactic variations but must be explicitly extended for others. No copy found. [CITED-IN Grosche 2020]
- Somé and Lethbridge, "Enhancing Program Comprehension with Recovered State Models", IWPC 2002, pp. 85–93, DOI 10.1109/WPC.2002.1021325. Finds state variables by **naming conventions** and uses a state-variable definition graph to recognise idioms (per Grosche). IEEE, paywalled; a related 1999 uOttawa report exists. [SEARCH ONLY] — [researchr](https://researchr.org/publication/SomeL02); [uOttawa 1999 report](https://www.site.uottawa.ca/~tcl/papers/somestates99/SomeStates99.pdf) (not opened)
- Jiresal, Makkapati, Naik (2011), "Statechart extraction from code" (heuristic abstractions, specific to variable-based communication). [CITED-IN Grosche 2020]

**Symbolic / concolic execution**
- Walkinshaw, Bogdanov, Ali, Holcombe, "Automated discovery of state transitions and their functions in source code", *Software Testing, Verification and Reliability* 18(2):99–121 (DBLP says 2008; Simula says 2007). Uses symbolic execution to identify the code paths governing each transition, **given the states supplied by the developer**; prototype with preliminary evaluation. Wiley, paywalled. Precursor: TAIC PART 2006. [SEARCH ONLY] — [DBLP](https://dblp1.uni-trier.de/rec/journals/stvr/WalkinshawBAH08.html); [Simula](https://www.simula.no/research/automated-discovery-state-transitions-and-their-functions-source-code); [TAIC PART 2006 IEEE](https://ieeexplore.ieee.org/document/1691669)
- Kung et al. (1994) symbolic execution of C++ object state behaviour; Sen and Mall (2016) for Java. [CITED-IN Grosche 2020 and Said 2018]
- Said, Quante (Bosch), Koschke, "Towards Interactive Mining of Understandable State Machine Models from Embedded Software", MODELSWARD 2018 (SciTePress). OA. [OPENED] — [PDF](https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf)
  - Implements Kung/Sen path-condition mining with concolic testing and Z3 on Bosch engine-control C and ASCET functions (9 functions, 49–807 LOC, NPATH up to 863,115).
  - Raw models: 720 states / 1,652 transitions (SPD), 6,144 / 19,127 (VDA), 1,157 / 5,904 (VPR). Keeping only "pure" literals (conditions on state variables only, not mixed with inputs) cut states to 0–25% in most functions; 2–12 user constraints reduced transitions further (e.g. SPD to 0.5% of transitions).
  - Solver calls are O(P·S²); AVG took 16 s with all variables vs 2.5 s with three. Transition conditions "quickly become quite complex and unreadable"; evaluation is described by the authors as "only a first step".
- Said, Quante, Koschke, "Do extracted state machine models help to understand embedded software?", ICPC 2019, pp. 85–93, and an *Empirical Software Engineering* 2020 article (DOI 10.1007/s10664-020-09865-0) with developer experiments. Springer redirected to login, so I could not confirm OA or results. [SEARCH ONLY / CITED-IN Grosche 2020] — [DOI](https://doi.org/10.1007/s10664-020-09865-0)
- Corbett et al., "Bandera: extracting finite-state models from Java source code", ICSE 2000: models for model checking, not for humans. [CITED-IN Grosche 2020]

**Protocol implementations**
- Shi, Xu, Zhang, "Extracting Protocol Format as State Machine via Controlled Static Loop Analysis" (StateLifter), arXiv:2305.13483 (v4 July 2024; the arXiv page names no venue). Treats each parsing-loop iteration as a state and inter-iteration dependencies as transitions; merges paths by designed rules to avoid path explosion; reports about 5 minutes per protocol and >90% precision and recall; improved fuzzers' coverage by 20–230%. Limited to C, no inline assembly. OA. [OPENED abstract page] — [arXiv](https://arxiv.org/abs/2305.13483)
- DuVarney and Iyer, "C Wolf" toolset: extracts finite labelled transition systems from C using abstraction and slicing; tested on an ftp daemon and the GNU i-protocol (Springer LNCS chapter). [SEARCH ONLY] — [Springer PDF](https://rd.springer.com/content/pdf/10.1007/3-540-36135-9_17.pdf)
- FSMExtractor (Penn State): static identification and synthesis of implemented FSMs. [SEARCH ONLY] — [Penn State](https://pure.psu.edu/en/publications/automated-finite-state-machine-extraction/)

**Industrial reports (Philips, Océ, ASML) — model learning rather than static extraction**
- Schuts (Philips), Hooman (TNO-ESI), Vaandrager (Radboud), "Refactoring of Legacy Software using Model Learning and Equivalence Checking: an Industrial Experience Report" (iFM 2016, LNCS; venue from my recollection, not shown in the extracted text). OA author copy. [OPENED] — [PDF](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf)
  - LearnLib learned Mealy machines of old and new power-control-service implementations; mCRL2 equivalence check found counterexamples; after fixes, the learned behaviours were equivalent.
  - Numbers: 9 stimuli; old implementation 8 states / 43 transitions in 32,531 s (about 9 hours), new 3 states / 8 transitions in 1,231 s; a single membership query took about 10 s; the adapter took about 8 hours to write. Authors: "the learned Mealy machine models are very small. Nevertheless, learning these tiny models already took up to 9 hours."
  - Cites the Océ printer-controller case: 3,410 states, 77 stimuli, more than 60 million test sequences, about 9 hours (0.0005 s per query).
- Smeenk, Moerman, Vaandrager, Jansen, "Applying automata learning to embedded control software", ICFEM 2015, LNCS 9407, pp. 67–83 (the Océ case). Springer. [CITED-IN Schuts 2016]
- ASML: active learning of interface protocols for 202 MDE-based components, validated against reference models where they exist; authors state it is typically impossible to guarantee a learned model represents legacy behaviour (Springer SoSyM, DOI 10.1007/s10270-020-00809-2). [SEARCH ONLY] — [SoSyM](https://link.springer.com/article/10.1007/s10270-020-00809-2)
- Hooimeijer et al., "Constructive Model Inference: Model Learning for Component-based Software Architectures", ICSOFT 2022: learns large parts of ASML's software, combining knowledge of the architecture with execution logs. OA. [SEARCH ONLY] — [SciTePress](https://www.scitepress.org/PublishedPapers/2022/111457)
- Philips, BENEVOL 2024: 14 FSMs of a legacy C++ state-machine framework semi-automatically replaced by Dezyne models, with model-checked equivalence between models from different techniques. OA. [SEARCH ONLY] — [CEUR Vol-3941](https://ceur-ws.org/Vol-3941/BENEVOL2024_TECH_paper12.pdf)

### Inferences
- **qed takeaway (Grosche):** start with a *pattern catalogue* (switch-on-enum, if-chains, function-pointer tables, Rust `match` on enum, Verilog `case` on state reg), normalise first, keep per-element traceability, and report "not matched / too complex" honestly; expect around 75% full recovery on idiomatic embedded C.
- **qed takeaway (Said):** separate state variables from inputs ("pure vs mixed literals"), let the user restrict ranges and state variables, and keep guards as separate checkable expressions; otherwise the output is unreadable and will not pass a human review.
- **qed takeaway (Somé/Lethbridge, Walkinshaw):** naming conventions and user-chosen states are cheap, legitimate hints; a CLI flag such as "state variable = X" fits qed's patch workflow.
- **qed takeaway (Philips/Océ/ASML):** a recovered model should be checked against the legacy code (equivalence/conformance testing or learning) before it replaces it; qed could generate code from the recovered model and compare it with the original by differential testing. Static and dynamic recovery complement each other.
- Inference: no static approach in these sources recovers hierarchical/orthogonal states reliably; qed should emit flat machines and let the user restructure through patches.

### Gaps
- Could not open Somé & Lethbridge 2002, Walkinshaw 2008, van den Brand 2008 or the Said 2019/2020 papers; their accuracy numbers are not reported here.
- Function-pointer-table state machines: no source opened that measures recovery of this idiom.

## Recovery of data models and constraints (SQL DDL, ORM/JPA, invariants and ranges)

### Takeaway
Database reverse engineering (Hainaut, Namur, DB-MAIN) established that DDL alone misses **implicit constraints** (foreign keys, identifiers, value domains), which must be recovered from application programs by pattern search, dependency graphs and slicing. Dynamic invariant detection (Daikon) recovers likely range bounds and linear relations but is unsound (true only on observed runs).

### Cited Findings
- Hainaut et al.: DBRE has two phases, data structure extraction and conceptualization; extraction adds implicit constraints to the schema; DDL analysis alone misses implicit constructs. [SEARCH ONLY] — [Data Structure Extraction in DBRE](https://www.academia.edu/12987830/Data_Structure_Extraction_in_Database_Reverse_Engineering); [core.ac.uk](https://core.ac.uk/download/198247506.pdf)
- Recovery of hidden constraints from application programs using pattern searching, dependency graphs, program slicing and visualisation, implemented in DB-MAIN (DEXA'98 and a French article). [SEARCH ONLY] — [core.ac.uk 198246553](https://core.ac.uk/download/198246553.pdf); [core.ac.uk 198246552](https://core.ac.uk/download/198246552.pdf)
- Hainaut, "Introduction to Database Reverse Engineering" (2002 course text, OA PDF on the Namur site). [SEARCH ONLY] — [DBRE-2002.pdf](https://staff.info.unamur.be/dbm/Documents/Publications-LIBD/Ouvrages-Web/Database-Reverse-Engineering/DBRE-2002.pdf)
- Foreign-key elicitation in DB-MAIN: "Structure elicitation in database reverse engineering" (1996) and JASE 1996. [SEARCH ONLY] — [academia.edu](https://www.academia.edu/30802082/Structure_elicitation_in_database_reverse_engineering); [JASE-1996](https://staff.info.unamur.be/dbm/Documents/Publications-LIBD/Journaux/JASE-1996/JASE-1996.pdf)
- Ernst et al., "The Daikon system for dynamic detection of likely invariants", *Science of Computer Programming* 69(1–3):35–45, Dec 2007. Reports properties true over observed runs: constants, non-zero, ranges (a ≤ x ≤ b), linear relations, orderings; C, C++, Java, Perl. OA PDF. [SEARCH ONLY] — [UW PDF](https://homes.cs.washington.edu/~mernst/pubs/daikon-tool-scp2007.pdf); foundational TSE 2001 paper: [PDF](https://www.cs.purdue.edu/homes/xyzhang/spring07/Papers/invariants-tse2001-1.pdf)

### Inferences
- **qed takeaway (Hainaut):** reverse SQL in two steps: parse DDL (tables, types, CHECK, FK) then mine the application code (joins, `WHERE a.x = b.y`, validation code) for undeclared associations and identifiers; present these as *proposed* patches for the user to accept.
- **qed takeaway (Daikon):** dynamic invariants are good *candidates* for `.tuml` integer ranges and rules, but must be labelled "observed, unproven" and then checked statically (Lean gate or abstract interpretation) before being accepted.
- ORM/JPA: entity annotations (`@Entity`, `@Column(nullable=…)`, `@Size`, `@Min/@Max`, Bean Validation) map almost one-to-one to qed classes, ranges and rules; this is a direct translation rather than a research problem, but I opened no primary source on it.

### Gaps
- No primary source opened for ORM/JPA-to-class-model tools (e.g. Hibernate reverse-engineering tools) or for measured accuracy of implicit-FK recovery.

## Business-rule extraction from legacy code (COBOL and others) and program slicing

### Takeaway
Business-rule extraction (BRE) is a long line of work, from Sneed and Erdos (1996, slicing) to model-driven COBOL extraction (Cosentino et al., 2013, MoDisco-style). Consistent findings: slicing is necessary but pulls in technical statements, so rule extraction needs filters and human validation; evaluations are small and expert-judged.

### Cited Findings
- Sneed and Erdos, "Extracting business rules from source code", 4th Workshop on Program Comprehension (IWPC), Berlin, March 1996, pp. 240–247 (IEEE CS). Later papers describe it as using program slicing and conclude data-flow analysis and partial-path extraction are needed; later extended to COBOL, C/C++, Java. [SEARCH ONLY; secondary citations] — [Osaka Univ. paper citing it](https://sel.ist.osaka-u.ac.jp/lab-db/betuzuri/archive/1032/1032.pdf)
- Osaka University work: plain slicing extracts technical statements, so a slicing variant excluding technical statements is proposed. [SEARCH ONLY] — [Osaka 967](https://sel.ist.osaka-u.ac.jp/lab-db/betuzuri/archive/967/967.pdf)
- Huang, Tsai et al., "Business rule extraction from legacy code" (ASU). [SEARCH ONLY] — [ASU record](https://asu.elsevierpure.com/en/publications/business-rule-extraction-from-legacy-code)
- Sneed and Verhoef, "From COBOL to Business Rules — Extracting Business Rules from Legacy Code" (2020 chapter; keywords include data slicing). [SEARCH ONLY] — [record](https://katalog.lib.cas.cz/KNAV/EdsRecord/edsair,edsair.doi.dedup.....276335e87b463a5a80f119dbd60c1dd2)
- Cosentino, Cabot, Albert, Bauquel, Perronnet, "Extracting Business Rules from COBOL: A Model-Based Framework", WCRE 2013 (+ tool paper; Java version at RuleML 2012). Semi-automatic BREX on IBM Rational Developer's COBOL model plus a control-flow-graph model, then model transformations. Early validation: IBM COBOL application of 14 programs, 130 variables, about 6,500 LOC, judged by four IBM experts for completeness and understandability. OA preprints on core.ac.uk. [SEARCH ONLY] — [core.ac.uk 53004721](https://core.ac.uk/download/53004721.pdf); [tool paper](https://core.ac.uk/download/50615844.pdf); [DBLP](https://dblp1.uni-trier.de/rec/conf/wcre/CosentinoCABP13.html); [slides](https://es.slideshare.net/valerio_84/wcre2013-final)
- Program slicing survey (arXiv 1108.1352) notes slicing is very useful for rule extraction. [SEARCH ONLY] — [arXiv](https://arxiv.org/pdf/1108.1352)

### Inferences
- **qed takeaway:** slice backwards from each *business output* or state write to the conditions that guard it, filter technical statements (I/O, logging, retries, error codes), and emit each rule as a separate `.tuml` rule with a source trace; show it to a human for acceptance, as Cosentino et al. did with experts.
- qed's controlled natural language is a strong fit: BRE papers aim to make rules readable by non-developers, which is exactly `.tuml`'s purpose.

### Gaps
- No quantitative precision/recall for BRE found in opened sources; evaluations seen are expert judgements on small systems.

## Hardware: FSM extraction from RTL and netlists

### Takeaway
At RTL, FSM recognition is a solved, **deterministic** problem for well-formed designs: Yosys `fsm_detect` and `fsm_extract` find state registers by structural rules and build a transition table, and can export KISS2. At the gate-level netlist (hardware security/reverse engineering), state-register identification is the hard part and is approached with graph heuristics or GNNs.

### Cited Findings
- Yosys FSM handling (docs v0.40). OA. [OPENED] — [Yosys FSM docs](https://yosyshq.readthedocs.io/projects/yosys/en/0.40/using_yosys/synthesis/fsm.html)
  - `fsm_detect` marks a multi-bit wire as state (`fsm_encoding = "auto"`) if: no existing `fsm_encoding`; not a module output; driven by a single `$dff`/`$adff`; its D input is a mux tree whose leaves are only constants or the old state; and it is used only in that mux tree or in relational cells (usually `$eq`) comparing it to a constant. Users can force (`"auto"`) or exclude (`"none"`); forcing an unsuitable register can make synthesis fail or give invalid results.
  - `fsm_extract` walks the mux tree (select inputs become control inputs, leaves become states), evaluates next state and outputs per state with ConstEval, recursing on blocking inputs with 0 and 1, and emits a `$fsm` cell. It "fails if a non-constant leaf that is not the state signal itself is found".
  - `fsm_export` writes KISS2 when `fsm -export` is used. Must run after `proc`.
- Kibria, Farahmandi, Tehranipoor, FSMx-Ultra (IACR ePrint 2022/1582): graph-theoretic separation of state registers from other registers and gate-level state transition graphs; 14 open-source benchmarks. OA. [SEARCH ONLY] — [ePrint](https://eprint.iacr.org/2022/1582)
- ReIGNN (Chowdhury, Yang, Nuzzo; arXiv 2112.00806): GNN-based state-register identification before FSM extraction. OA. [SEARCH ONLY] — [arXiv](https://arxiv.org/pdf/2112.00806v1.pdf)
- HAL (open-source gate-level netlist RE framework, arXiv 1910.00350). OA. [SEARCH ONLY] — [arXiv](https://arxiv.org/pdf/1910.00350)

### Inferences
- **qed takeaway:** for Verilog input, run Yosys (`read_verilog; proc; fsm_detect; fsm_extract; fsm -export` or JSON) and map `$fsm` cells and KISS2 to `.tuml` state machines; this gives a deterministic, tool-backed path. The Yosys structural conditions are a good template for qed's own C/Rust state-variable detector (single writer, constant assignments, compared only with constants).
- VHDL needs a front end (e.g. GHDL's Yosys plugin); not verified here.

### Gaps
- No peer-reviewed paper found measuring Yosys `fsm_detect` recall on real designs; the docs only say the heuristic works well in practice.

## Abstraction: symbolic execution and abstract interpretation for guards and ranges

### Takeaway
Abstract interpretation (Frama-C Eva) gives **sound** over-approximated value ranges per program point, which can seed `.tuml` integer ranges; symbolic or concolic execution gives path conditions that become guards but needs simplification and user constraints. Sound but imprecise (Eva) vs precise but incomplete (symbolic) is the key trade-off.

### Cited Findings
- Frama-C Eva: abstract-interpretation value analysis computing variation domains (intervals with congruence, k-sets, memory) as an over-approximation; reports alarms with possible "false alarms"; recursion not supported. OA docs/manual. [SEARCH ONLY] — [Eva plug-in page](https://frama-c.com/fc-plugins/eva.html); [Eva manual](https://www.frama-c.com/download/frama-c-eva-manual.pdf)
- Formal verification of a C value analysis based on abstract interpretation (arXiv 1304.3596). [SEARCH ONLY] — [arXiv](https://arxiv.org/pdf/1304.3596)
- Said et al. 2018: path conditions from concolic execution (Z3) become states and transition conditions, but guards "quickly become quite complex and unreadable"; user range limits shrink both models and run time. [OPENED] — [PDF](https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf)
- StateLifter: path merging with designed rules keeps path sensitivity without explosion, >90% precision/recall on protocol parsers. [OPENED abstract] — [arXiv](https://arxiv.org/abs/2305.13483)

### Inferences
- **qed takeaway:** use sound range analysis (Eva for C; for Rust, MIR-based interval analysis) to propose `range` attributes, and use Lean to check that proposed rules are consistent; use symbolic path conditions only for guards, simplified and restricted to state variables. Combine with Daikon-style observations as cross-checks.

### Gaps
- No source found that feeds value-range analysis results directly into a UML/textual model; this appears to be an open combination qed could contribute.

---

## PAYWALLED / MUST OBTAIN

*Status, 2026-12-10: many items below are now held locally; [`../wanted.md`](../wanted.md) lists what is still missing and [`../../library.md`](../../library.md) what is held.*


| # | Item | Why it matters for qed |
|---|------|------------------------|
| 1 | Somé & Lethbridge, "Enhancing Program Comprehension with Recovered State Models", IWPC 2002, IEEE, DOI 10.1109/WPC.2002.1021325 | Naming-convention state detection and state-variable definition graphs; a cheap heuristic for C/C++ |
| 2 | Walkinshaw, Bogdanov, Ali, Holcombe, "Automated discovery of state transitions and their functions in source code", STVR 18(2), Wiley, 2007/2008 | Symbolic execution with user-given states: the "user names the states, tool finds transitions" mode |
| 3 | Said, Quante, Koschke, Empirical Software Engineering 2020, DOI 10.1007/s10664-020-09865-0 (and ICPC 2019 paper) | Only controlled experiment on whether extracted state machines help developers; Springer login blocked access, may be OA |
| 4 | van den Brand, Serebrenik, van Zeeland, "Extraction of state machines of legacy C code with Cpp2XMI", BENEVOL 2008 | Early Dutch C extraction; no copy found online |
| 5 | Knor, Trausmuth, Weidl, 1998 (C/C++ state machine reengineering by pattern matching) | Origin of the pattern-based approach used by Grosche |
| 6 | Kung et al. 1994 (C++ object state behaviour by symbolic execution); Sen & Mall 2016 (Java) | Basis of path-condition state mining |
| 7 | Brunelière et al., "MoDisco", Information and Software Technology 56(8), 2014, Elsevier | Reference MDRE architecture; HAL preprint exists but I could not open it (core.ac.uk 403) |
| 8 | ISO/IEC 19506:2012 (KDM) | Standard IR for recovered knowledge; OMG version is free, ISO copy is paid |
| 9 | Sneed & Erdos, "Extracting business rules from source code", IWPC 1996, IEEE | Seminal slicing-based BRE |
| 10 | Cosentino et al., WCRE 2013 (IEEE) | Model-driven COBOL BRE; preprint on core.ac.uk likely suffices |
| 11 | Smeenk, Moerman, Vaandrager, Jansen, "Applying automata learning to embedded control software", ICFEM 2015, Springer LNCS 9407 | Océ case: 3,410 states learned; scale reference for checking recovered models |
| 12 | ASML interface-protocol inference, SoSyM 2020, DOI 10.1007/s10270-020-00809-2 | 202 industrial components; validation against reference models (possibly OA) |
| 13 | Corbett et al., "Bandera", ICSE 2000, ACM | Finite-state model extraction from Java for model checking |
| 14 | Hainaut et al., DEXA 1998 (constraint recovery from programs) | Implicit FK and constraint recovery for SQL reverse engineering |
| 15 | Jiresal et al. 2011, statechart extraction | Heuristic abstractions for statecharts |
