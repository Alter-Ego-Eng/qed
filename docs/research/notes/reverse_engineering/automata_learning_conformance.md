# Dynamic model inference and conformance checking for qed (automata learning, specification mining, invariant inference, model-to-implementation conformance)

Access legend used throughout:
- **[OPENED]**: the page was fetched and read for these notes.
- **[SEARCH-VERIFIED]**: bibliographic details and abstract-level claims confirmed from search-result snippets of primary/bibliographic pages (author pages, DBLP-like records, publisher landing pages). The full text was not opened.
- **[NOT OPENED]**: cited from background knowledge as a seminal reference; details (venue, year) are the standard citation but were not re-checked in this session. Verify before quoting.
- OA = open access; PW = paywalled (publisher), with an author copy noted where one was found.

qed context assumed: CNL textual UML with state machines, guarded transitions over integer attributes with ranges, rules/invariants, operations; Lean gate; deterministic generators to C, no_std Rust, SystemVerilog, services. Goals: (a) recover a model from an existing project, (b) check that code changed outside qed still conforms, or lift the change back into the model.

---

## 1. Active automata learning (L*, TTT, L#, Mealy machines, LearnLib, AALpy) and its industrial record

### Takeaway
Active learning of Mealy machines is mature, has open tools (LearnLib in Java, AALpy in Python, both permissive licences), and has a strong industrial record on control software and protocol stacks (Océ ESM: 77 inputs, 3,410 states; Philips refactoring; TLS, SSH, TCP, EMV). The bottleneck is always the equivalence oracle (conformance testing) and the hand-built input/output abstraction (the "mapper"), not the learning algorithm itself.

### Cited Findings
Annotated bibliography (title, authors, year, venue, URL, access, implication for qed):

- **Angluin, "Learning regular sets from queries and counterexamples"**, D. Angluin, 1987, Information and Computation 75(2):87–106. https://doi.org/10.1016/0890-5401(87)90052-6 — [NOT OPENED], PW (Elsevier). The L* / minimally-adequate-teacher (MAT) framework: membership + equivalence queries. *qed:* the conceptual basis for any "learn the state machine of a legacy controller" command; qed's generated code can serve as a perfect teacher for its own model (useful for self-testing the learner).
- **"The TTT Algorithm: A Redundancy-Free Approach to Active Automata Learning"**, M. Isberner, F. Howar, B. Steffen, 2014, RV 2014, LNCS 8734, pp. 307–322. https://link.springer.com/doi/10.1007/978-3-319-11164-3_26 — [SEARCH-VERIFIED], PW. TTT handles counterexamples redundancy-free and achieves optimal (linear) space complexity — [Springer record](https://link.springer.com/doi/10.1007/978-3-319-11164-3_26). *qed:* default choice when counterexamples are long (e.g. traces from an embedded test bench).
- **"A New Approach for Active Automata Learning Based on Apartness" (L#)**, F. Vaandrager, B. Garhewal, J. Rot, T. Wißmann, 2022, TACAS 2022, LNCS 13243, pp. 223–243. https://link.springer.com/chapter/10.1007/978-3-030-99524-9_12 ; arXiv https://arxiv.org/abs/2107.05419 — [SEARCH-VERIFIED], OA. L# works on tree-shaped observations with "apartness" instead of observation tables/discrimination trees; same asymptotic query complexity as the best algorithms; adaptive distinguishing sequences integrate naturally; prototype written in **Rust**; the arXiv v1 abstract claimed it "outperforms" existing algorithms, softened to "competitive" in the published version — [Springer](https://link.springer.com/chapter/10.1007/978-3-030-99524-9_12), [arXiv](https://arxiv.org/abs/2107.05419v1). *qed:* a Rust reference implementation of a state-of-the-art learner exists, so a native `qed learn` in the Rust harness is plausible without a JVM dependency.
- **LearnLib** (tool site) — https://learnlib.de/ — [OPENED], OA, Apache-2.0, Java. Active algorithms: AAAR, ADT, DHC, Kearns–Vazirani, Lambda, L#, L*, NL*, Observation Pack, Procedural, TTT; passive: OSTIA, RPNI; equivalence approximations: depth-bounded exploration, random words, random walk, (partial) W-method, state/transition covers, black-box checking; features: query cache, parallel oracles, abstract-to-concrete symbol mapping, automated alphabet abstraction refinement — [learnlib.de](https://learnlib.de/). *qed:* the reference industrial toolkit; qed could emit a LearnLib/AALpy harness ("SUL adapter") from the model's operation signatures.
- **AALpy** (tool) — https://github.com/DES-Lab/AALpy — [OPENED], OA, MIT, Python. Learns DFAs, Mealy and Moore machines (L*, KV, L#, hW), non-deterministic FSMs, MDPs/stochastic Mealy/Markov chains, visibly pushdown automata; passive RPNI, EDSM, k-tails, Alergia/IoAlergia, PAPNI; tool paper at ATVA 2021 (Muškardin et al.) — [GitHub](https://github.com/DES-Lab/AALpy). *qed:* lowest-friction prototype path (Python harness driving a generated C/Rust binary via stdin); k-tails and RPNI also cover passive mining of logs.
- **"Model Learning"**, F. Vaandrager, 2017, Communications of the ACM 60(2):86–95. https://cacm.acm.org/research/model-learning/ — [NOT OPENED: fetch returned HTTP 403], CACM articles are generally free to read on the CACM site; author copy expected on Vaandrager's Radboud pages. Survey of Mealy-machine learning and its case studies (Océ, Philips, ASML, TLS, SSH, TCP, bank cards). *qed:* the canonical framing to cite in `docs/research/` and the paper.
- **"Applying Automata Learning to Embedded Control Software"**, W. Smeenk, J. Moerman, F. Vaandrager, D.N. Jansen, 2015, ICFEM 2015, LNCS 9407. Project page https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/ — [OPENED project page], PW publisher, author copy on project page. Océ Engine Status Manager learned with **77 inputs and 3,410 states** using **about 60 million queries**; LearnLib built hypotheses but could **not find counterexamples** with existing conformance-testing methods; the authors implemented Lee–Yannakakis adaptive distinguishing sequences, verifying states with about **3 test queries on average**; they also built a model directly from the source code and showed it equivalent to the learned model; claimed first application of active learning to industrial control software — [ESM page](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/). *qed:* the closest precedent to "learn the state machine of an embedded controller, then compare with a statically extracted model"; budget for tens of millions of queries, so learning must run against a fast simulation (generated C/no_std Rust, or Verilator), on `aec`/CI.
- **"Refactoring of Legacy Software using Model Learning and Equivalence Checking: An Industrial Experience Report"**, M. Schuts, J. Hooman, F. Vaandrager, 2016, iFM 2016, LNCS 9681, pp. 311–325, DOI 10.1007/978-3-319-33693-0_20. https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/ (PDF https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/SchutsHoomanVaandrager2016.pdf) — [OPENED project page], author PDF OA. Philips power-control service: models learned from both legacy and refactored implementations, compared with a model checker's equivalence check, gradually widening input stimuli until equivalent — [SHV16 page](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/). Follow-ups: Schuts & Hooman Onward! 2023 toolchain (learning + equivalence checking + metaprogramming) and a BENEVOL 2024 paper on C++ X-ray code at Philips — [search results](https://ceur-ws.org/Vol-3941/BENEVOL2024_TECH_paper12.pdf) [SEARCH-VERIFIED]. *qed:* exactly the "legacy vs regenerated" workflow: learn the legacy component, learn the qed-generated replacement, check equivalence; differences become model patches or explicit deviations.
- **"Protocol State Fuzzing of TLS Implementations"**, J. de Ruiter, E. Poll, 2015, USENIX Security 2015, pp. 193–206. https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/de-ruiter — [OPENED], OA. Black-box state-machine learning of TLS servers/clients; new security flaws found in GnuTLS, JSSE and OpenSSL by inspecting learned models for spurious behaviour — [USENIX](https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/de-ruiter). *qed:* shows learned models are reviewable by humans; qed's Mermaid/visual diff could show "learned vs modelled" machines side by side.
- **"Model Learning and Model Checking of SSH Implementations"**, P. Fiterău-Broştean, T. Lenaerts, E. Poll, J. de Ruiter, F. Vaandrager, P. Verleg, 2017, SPIN 2017, DOI 10.1145/3092282.3092289. Author PDF https://www.cs.ru.nl/~erikpoll/papers/spin2017.pdf — [SEARCH-VERIFIED], OA author copy. OpenSSH, Bitvise, Dropbear learned, then model-checked against RFC properties; security properties held, but standard violations were found — [search record](https://www.cs.ru.nl/~erikpoll/papers/spin2017.pdf). *qed:* learned model + model checking of model-derived properties = the qed Lean rules applied to a learned model.
- **"Combining Model Learning and Model Checking to Analyze TCP Implementations"**, P. Fiterău-Broştean, R. Janssen, F. Vaandrager, 2016, CAV 2016, LNCS 9780, pp. 454–471. https://sws.cs.ru.nl/publications/papers/fvaan/FJV16/ — [SEARCH-VERIFIED], author PDF OA. Linux, Windows, FreeBSD TCP learned, composed and model-checked; several RFC non-conformances found; learning the "real thing" is the stated advantage over hand-crafted models — [FJV16](https://sws.cs.ru.nl/publications/papers/fvaan/FJV16/). TCP needed a mapper (abstraction of sequence numbers), which is the same problem as qed's integer attributes.
- **"Formal Models of Bank Cards for Free"**, F. Aarts, J. de Ruiter, E. Poll, 2013, SECTEST 2013 (ICST workshops, IEEE). Author PDF https://www.cs.ru.nl/~erikpoll/papers/emvlearning_sectest13.pdf — [SEARCH-VERIFIED], OA author copy. LearnLib plus simple abstraction learned Mealy models of EMV applications on cards from several Dutch banks, a German bank, MasterCard and a UK Visa Debit card; "automated, little effort, fast" — [author PDF](https://www.cs.ru.nl/~erikpoll/papers/emvlearning_sectest13.pdf). *qed:* small reactive components (smart-card-sized) are learnable cheaply; a good first target class for `qed learn`.
- **Radboud Automata Wiki benchmark collection** — https://automata.cs.ru.nl/ — [SEARCH-VERIFIED] (benchmark pages for SSH, TCP, bank cards, ESM appear in results). *qed:* ready-made Mealy models to test a qed importer (learned `.dot` → `.tuml`).
- **"Model Learning: A Survey on Foundation, Tools and Applications"**, S. Ali, H. Sun, Y. Zhao, 2018/2019, arXiv:1901.01910 — https://arxiv.org/abs/1901.01910 — [OPENED abstract], OA, not peer reviewed per arXiv page. Survey of techniques, tools and applications — [arXiv](https://arxiv.org/abs/1901.01910).

Equivalence oracles / conformance testing:
- **Chow, "Testing software design modeled by finite-state machines"** (W-method), T.S. Chow, 1978, IEEE TSE SE-4(3). — [NOT OPENED], PW. Complete test suites for FSMs up to a bound on extra states.
- **Fujiwara et al., "Test selection based on finite state models"** (Wp-method), 1991, IEEE TSE 17(6). — [NOT OPENED], PW.
- **Lee & Yannakakis, "Testing finite-state machines: state identification and verification"**, 1994, IEEE Trans. Computers 43(3). — [NOT OPENED], PW. Adaptive distinguishing sequences; the method that unblocked the Océ case ([ESM page](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/ESM/)).
- **Peled, Vardi, Yannakakis, "Black Box Checking"**, 1999, FORTE/PSTV (journal version J. Automata, Languages and Combinatorics 2002). — [NOT OPENED]. Interleaves learning with model checking of properties; implemented in LearnLib's equivalence approximations ([learnlib.de](https://learnlib.de/)). A December 2025 arXiv paper "Systematic Evaluation of Black-Box Checking for Fast Bug Detection" (arXiv 2512.07434) appeared in results — [NOT OPENED].

### Inferences
- For qed's own generated code the learner has a perfect teacher (the model), so a learned machine of generated code equal to the model is a cheap end-to-end regression check of the cartridges; the same harness applied to a hand-modified copy detects drift.
- The industrial record says: learning works when inputs are a finite, abstracted alphabet of operations/events and the component is deterministic and resettable. qed operations without parameters, or with small enumerated parameters, map directly; integer-parameterised operations need a mapper (see Section 2).
- Equivalence is only approximated (bounded extra states). qed should report learned-model conformance as "conforms up to k extra states / N random tests", never as proof, and keep the Lean gate and formal equivalence (Section 4) as the proof-grade layer.
- Query counts in the tens of millions (Océ) imply the system under learning must run in-process or against a fast simulator; this argues for running learning against generated/compiled C or Rust linked into a harness, and on CI/`aec`, not on the shared local machine.

### Gaps
- Exact contents of Vaandrager's CACM 2017 article (ASML numbers, any scalability table) could not be read (HTTP 403); verify via the author copy.
- No independent recent benchmark comparing TTT, L#, ADT on industrial-size Mealy machines was opened in this session.
- ASML-specific case studies (e.g. learning of ASML components with the "Lambda"/"AAAR" algorithms) were not located with a primary source in this session.

---

## 2. Learning models with data guards and counters (register automata, EFSMs; Tomte, RALib/SL*, MINT, GK-tail)

### Takeaway
Black-box learning of data-dependent behaviour exists (register automata: SL*, SLλ in RALib; Tomte), but mature tools mostly support equality (and some inequality) theories over data, not arbitrary integer arithmetic, so qed's range guards and counters will typically need a hand-written or model-derived mapper or must be inferred passively with classifier/Daikon-based guard inference (GK-tail, MINT). Scalability of register-automata learning is still a research topic (SLλ, TACAS 2024).

### Cited Findings
- **"Active learning for extended finite state machines"**, S. Cassel, F. Howar, B. Jonsson, B. Steffen, 2016, Formal Aspects of Computing 28(2):233–263, DOI 10.1007/s00165-016-0355-5 — https://link.springer.com/doi/10.1007/s00165-016-0355-5 — [SEARCH-VERIFIED], PW (check OA status). Black-box active learning of register automata: finite control plus registers, assignments and guards — [search record](https://link.springer.com/doi/10.1007/s00165-016-0355-5). *qed:* the formal class closest to qed's state machines with attributes, but with restricted data theories.
- **"Learning Extended Finite State Machines" (SL\*)**, S. Cassel, F. Howar, B. Jonsson, B. Steffen, 2014, SEFM 2014, LNCS 8702, pp. 250–264 — https://link.springer.com/chapter/10.1007/978-3-319-10431-7_18 — [cited via RALib README, OPENED README; paper NOT OPENED], PW.
- **"Scalable Tree-based Register Automata Learning" (SLλ)**, S. Dierl, P. Fiterău-Broştean, F. Howar, B. Jonsson, K. Sagonas, F. Tåquist, 2024, TACAS 2024, pp. 87–108, DOI 10.1007/978-3-031-57249-4_5 — [cited via RALib README, OPENED README; paper NOT OPENED], TACAS proceedings are OA. *qed:* the current scalable register-automata learner.
- **RALib** (tool) — https://github.com/LearnLib/ralib — [OPENED], OA, Apache-2.0, Java/Maven, LearnLib extension. Implements SL* and SLλ; example configs use `IntegerEqualityTheory`; includes a class analyzer that learns register-automaton models of Java classes (e.g. `java.util.LinkedList`) and a simulator for e.g. a SIP model; the README does not document inequality or arithmetic theories — [RALib README](https://github.com/LearnLib/ralib). *qed:* equality-only data is too weak for `when level > 80` guards; ordered/inequality theories would have to be checked in the papers or added.
- **Tomte** (Aarts, Vaandrager et al., Radboud): automatic construction of mappers/abstractions for learning register-automaton-like systems; e.g. F. Aarts, B. Jonsson, J. Uijen, F. Vaandrager, "Generating models of infinite-state communication protocols using regular inference with abstraction", FMSD 46(1), 2015; Aarts, Fiterău-Broştean, Kuppens, Vaandrager, "Learning register automata with fresh value generation", ICTAC 2015. — [NOT OPENED]. *qed:* Tomte's abstraction refinement (counterexample-guided splitting of data into abstract classes) is the technique for discovering qed-style integer thresholds actively.
- **"Inferring extended finite state machine models from software executions"** (MINT), N. Walkinshaw, R. Taylor, J. Derrick, 2016 (online 2015), Empirical Software Engineering 21(3):811–853, DOI 10.1007/s10664-015-9367-7 — https://link.springer.com/doi/10.1007/s10664-015-9367-7 ; author copy https://eprints.whiterose.ac.uk/92919/ — [SEARCH-VERIFIED], author copy OA. Passive EFSM inference from traces where off-the-shelf machine-learning classifiers infer data guards on transitions; addresses non-determinism and inflexibility of earlier approaches; evaluated on three diverse systems; earlier version WCRE 2013 pp. 301–310 — [search record](https://eprints.whiterose.ac.uk/92919/). *qed:* the best fit for recovering `when attribute compares constant` guards from logs: decision-tree classifiers yield exactly threshold predicates over integer attributes, which qed's CNL can print.
- **"Automatic generation of software behavioral models" (GK-tail)**, D. Lorenzoli, L. Mariani, M. Pezzè, 2008, ICSE 2008, pp. 501–510, DOI 10.1145/1368088.1368157 — https://plse.cs.washington.edu/daikon/pubs/LorenzoliMP2008-abstract.html — [SEARCH-VERIFIED], PW (ACM; abstract page OA). Builds EFSMs from interaction traces, annotating edges with data conditions (Daikon-inferred); precursor at WODA 2006 — [abstract page](https://plse.cs.washington.edu/daikon/pubs/LorenzoliMP2008-abstract.html). *qed:* k-tails merge + Daikon guards = a direct recipe for "states + guarded transitions over attributes".
- Walkinshaw et al. also published an ICSME 2016 paper (author PDF https://eprints.whiterose.ac.uk/127869/1/ICSME2016FinalSubmission.pdf, appeared in results) — [NOT OPENED]; title not confirmed.

### Inferences
- qed has an advantage most EFSM-learning work lacks: the model (or an LLM/static extraction) proposes candidate attributes, ranges and thresholds. Supplying these as the abstraction (mapper) turns an infinite-data learning problem into a finite Mealy problem, which LearnLib/AALpy handle at scale. Dynamic learning then confirms or refutes the proposed partition; counterexamples identify missing thresholds (Tomte-style refinement).
- Passive EFSM inference (MINT/GK-tail) gives guards that hold on observed traces only; qed should present them as *proposed* patches that still pass through the Lean gate and human review, never auto-accepted.
- Counters (e.g. retry counts) are where register automata and k-tails both struggle; qed's explicit integer attributes with ranges let a counter be modelled as an attribute rather than unrolled into states, which keeps learned machines small if the mapper exposes the counter value.

### Gaps
- Whether RALib's released theories include integer inequality (`<`, `<=`) with constants could not be confirmed from the README; the SL*/SLλ papers need reading.
- No reported industrial case study of register-automata learning on embedded C controllers with integer thresholds was found in this session.
- Tomte's current maintenance status and tool URL were not verified.

---

## 3. Passive mining from logs and traces (k-tails, Ammons et al., Perracotta, Synoptic, CSight, Texada) and invariant inference (Daikon)

### Takeaway
Passive mining recovers FSMs (k-tails, Synoptic, CSight), temporal rules (Perracotta, Texada) and data invariants (Daikon) from logs or instrumented runs without driving the system. It is cheap and works on deployed systems but is only as complete as the traces; it is the natural source for qed rules/invariants and attribute ranges, and for a first-cut state machine that active learning then refines.

### Cited Findings
- **Biermann & Feldman, "On the synthesis of finite-state machines from samples of their behavior"** (k-tails), 1972, IEEE Trans. Computers C-21(6):592–597 — [NOT OPENED], PW. The k-tails state-merging heuristic; implemented in AALpy ([AALpy](https://github.com/DES-Lab/AALpy)).
- **Ammons, Bodík, Larus, "Mining specifications"**, 2002, POPL 2002, pp. 4–16, DOI 10.1145/503272.503275 — [NOT OPENED], PW (ACM). Seminal: learns API usage protocols (automata) from traces.
- **Yang, Evans, Bhardwaj, Bhat, Das, "Perracotta: mining temporal API rules from imperfect traces"**, 2006, ICSE 2006 — [NOT OPENED], PW. Mines alternating/response patterns with tolerance to imperfect traces.
- **Synoptic / CSight / InvariMint** (tools) — https://github.com/ModelInference/synoptic — [OPENED]. Synoptic infers an FSM of a sequential system from logs (FSE 2011; SLAML 2010); CSight infers communicating FSMs of distributed systems from logs (ICSE 2014; SLAML 2011); InvariMint expresses FSM-inference algorithms in a common framework (ICSE 2013) — [GitHub](https://github.com/ModelInference/synoptic). Paper: I. Beschastnikh, Y. Brun, S. Schneider, M. Sloan, M.D. Ernst, "Leveraging existing instrumentation to automatically infer invariant-constrained models", FSE 2011 — [NOT OPENED]. *qed:* Synoptic's mined temporal invariants ("A always followed by B", "A never followed by B") correspond to qed rules; its log-regex input format is a model for a `qed mine --log` front end.
- **"General LTL Specification Mining" (Texada)**, C. Lemieux, D. Park, I. Beschastnikh, 2015, ASE 2015, pp. 81–92, DOI 10.1109/ASE.2015.71 — https://plse.cs.washington.edu/daikon/pubs/LemieuxPB2015-abstract.html — [SEARCH-VERIFIED], abstract page OA, author PDF linked from it. Mines LTL properties of arbitrary length/complexity, including "almost invariants" with imperfect confidence; tool demo ASE 2015 pp. 870–875 — [abstract page](https://plse.cs.washington.edu/daikon/pubs/LemieuxPB2015-abstract.html). *qed:* confidence-scored rules map well to proposing CNL rules for human review; LTL templates qed can express should be whitelisted.
- **"Dynamically discovering likely program invariants to support program evolution"** (Daikon), M.D. Ernst, J. Cockrell, W.G. Griswold, D. Notkin, 2001, IEEE TSE 27(2):99–123, DOI 10.1109/32.908957 — author copy https://homes.cs.washington.edu/~mernst/pubs/invariants-tse2001-abstract.html — [SEARCH-VERIFIED], author copy OA. Daikon's techniques and implementation; accurate and useful on small programs — [abstract page](https://homes.cs.washington.edu/~mernst/pubs/invariants-tse2001-abstract.html).
- **Daikon** (tool) — https://plse.cs.washington.edu/daikon/ — [OPENED], OA, licence "permits unrestricted use". Front ends for C, C++, C#, Eiffel, F#, Java, Visual Basic, plus spreadsheet/other data sources; no Rust front end listed; example invariants include `x.field > abs(y)`, `y = 2*x+3`, sortedness, implications — [Daikon](https://plse.cs.washington.edu/daikon/). *qed:* Daikon's CSV/"other data" input means qed can feed it attribute snapshots from any target (C, Rust, RTL simulation) and translate range/one-of/linear invariants into CNL rules and attribute ranges.
- **"A Systematic Literature Review on Mining LTL Specifications"** (Univ. Verona, 2025?) — https://iris.univr.it/bitstream/11562/1159009/1/A_Systematic_Literature_Review_on_Mining_LTL_Specifications.pdf — [NOT OPENED], appeared in search results; year and authors unverified.

### Inferences
- Pipeline proposal for qed: instrument (or log) state, event, and attribute values at operation boundaries → Daikon for per-state ranges and rules → k-tails/Synoptic/MINT for states and guarded transitions → emit a candidate `.tuml` patch → Lean gate → human review with visual diff. Each mined element should carry its evidence (number of supporting traces, confidence), consistent with qed's "model is the whole context" principle.
- Because qed generates code, it can also generate the instrumentation (trace points) for code it produced; for legacy code the instrumentation is the hard, manual part.
- Mined invariants are "likely" and overfit to test inputs; for safety-critical targets they must be confirmed by bounded model checking (Section 4) before becoming model rules.

### Gaps
- No primary source opened on precision/recall of k-tails vs. Synoptic vs. MINT on embedded-controller logs; Walkinshaw's evaluation details need the full paper.
- Ammons et al. and Perracotta details are from background knowledge only.

---

## 4. Model-to-implementation conformance and equivalence (ioco, back-to-back testing, translation validation, CBMC, Kani, Yosys eqy/SymbiYosys) and hardware FSM extraction

### Takeaway
Two complementary layers exist: testing-based conformance (ioco theory, W/Wp complete test suites, back-to-back testing of legacy vs generated code), which scales but only approximates, and formal equivalence/bounded model checking (CBMC for C, Kani for Rust, Yosys EQY and SymbiYosys for RTL), which proves properties up to bounds on real code. For hardware, netlist FSM extraction (RELIC/REFSM, REFSM-SAT) recovers state transition graphs from gate-level designs but struggles with counters.

### Cited Findings
- **"Model Based Testing with Labelled Transition Systems"**, J. Tretmans, 2008, in *Formal Methods and Testing* (Hierons, Bowen, Harman eds.), LNCS 4949, pp. 1–38, DOI 10.1007/978-3-540-78917-8_1 — https://link.springer.com/doi/10.1007/978-3-540-78917-8_1 — [SEARCH-VERIFIED], PW. Tutorial on LTS-based MBT with the ioco implementation relation — [record](https://link.springer.com/doi/10.1007/978-3-540-78917-8_1). *qed:* ioco is the right conformance notion when the implementation may refuse or produce outputs nondeterministically (services, protocols); for deterministic generated C/Rust controllers Mealy equivalence suffices.
- **"A conformance relation and complete test suites for I/O systems"**, arXiv 1902.10278 — https://arxiv.org/abs/1902.10278 — [NOT OPENED], appeared in search; authors unverified (believed to be Bos, Tretmans? verify).
- **Schuts, Hooman, Vaandrager iFM 2016** (Section 1): back-to-back comparison of legacy vs refactored code via learned models plus model-checker equivalence — [SHV16 page](https://www.mbsd.cs.ru.nl/publications/papers/fvaan/SHV16/). *qed:* the same approach validates "qed-generated replacement equals legacy component" for migration.
- **Kani** (tool) — https://model-checking.github.io/kani/ — [OPENED], OA (Apache-2.0/MIT, per repo, not confirmed on page). Bit-precise model checker for Rust; checks undefined behaviour, panics, arithmetic overflow and custom assertions/function contracts via proof harnesses; proves, disproves with counterexample, or runs out of resources; concurrency not supported — [Kani](https://model-checking.github.io/kani/). *qed:* qed can generate Kani harnesses from model rules (invariant preserved by every operation; guards imply transitions) for both generated no_std Rust and a hand-modified copy, giving proof-grade conformance up to unwinding bounds. Also usable for equivalence: a harness calling generated and modified step functions on the same symbolic input and asserting equal outputs/state.
- **CBMC**: E. Clarke, D. Kroening, F. Lerda, "A Tool for Checking ANSI-C Programs", TACAS 2004, LNCS 2988 — [NOT OPENED], PW. Bounded model checking of C; Kani's backend (background knowledge, not confirmed on the opened Kani page). *qed:* same harness idea for generated C (`__CPROVER_assume`/`assert` on model invariants and step equivalence).
- **Translation validation**: A. Pnueli, M. Siegel, E. Singerman, "Translation Validation", TACAS 1998, LNCS 1384; G. Necula, "Translation validation for an optimizing compiler", PLDI 2000 — [NOT OPENED], PW. *qed:* rather than proving the generators correct, check per generation that the emitted code refines the model (e.g. Kani/CBMC/SymbiYosys obligations generated alongside the code); fits qed's determinism and Lean-gate philosophy.
- **EQY** (tool) — https://yosyshq.readthedocs.io/projects/eqy/en/latest/ — [OPENED docs index], OA. "Front-end driver program for Yosys-based formal hardware equivalence checking"; config sections Collect/Match/Partition; strategies `sat`, `sby`, `dummy`; documentation sections on safe-replacement equivalence and formal X-propagation — [EQY docs](https://yosyshq.readthedocs.io/projects/eqy/en/latest/). *qed:* equivalence of a legacy RTL FSM and qed's generated SystemVerilog when state encodings match or can be matched; partitioning lets large designs be proved piecewise. Sequential equivalence with different state encodings needs the `sby` strategy (induction) or a miter in SymbiYosys.
- **SymbiYosys / yosys-smtbmc**: already used by qed's `scripts/check-formal.sh` (repo CLAUDE.md). A miter of legacy RTL vs generated RTL with k-induction is the hardware analogue of the Kani step-equivalence harness.
- **Hardware FSM extraction from netlists** — [SEARCH-VERIFIED, papers NOT OPENED]: RELIC identifies state registers by pairwise fan-in structural similarity; REFSM reconstructs the FSM (state transition graph) of a register set; part of the NETA toolset (RELIC, REBUS, REPCA, REFSM, REPATH); "Improving FSM State Enumeration Performance for Hardware Security with RECUT and REFSM-SAT" (arXiv 2311.10273) recasts topology enumeration as SAT, reporting up to 99% runtime reduction; a related paper notes the methods could not identify counters and extracted compositions of smaller FSMs; RELIC-GNN (arXiv 2512.15037, Dec 2025) uses graph neural networks for state-register identification — [arXiv 2311.10273](https://export.arxiv.org/pdf/2311.10273), [arXiv 2512.15037](https://arxiv.org/pdf/2512.15037), [NSF PAR](https://par.nsf.gov/servlets/purl/10095777). *qed:* for RTL source (not netlists) static extraction from Yosys's `fsm_detect`/`fsm_extract` passes is simpler (background knowledge, not verified this session); netlist methods matter only for legacy designs without source. Counters again need to become qed integer attributes, not states.

### Inferences
- Recommended conformance ladder for qed (cheap to expensive): (1) replay recorded traces/`qed` sessions against modified code; (2) model-derived random + W/Wp test suites (back-to-back with generated code as oracle); (3) active learning of the modified code and Mealy equivalence with the model (finds unknown extra behaviour); (4) Kani/CBMC/SymbiYosys obligations generated from model rules and step-equivalence miters (proof up to bounds/induction). Failures at any level become structured, model-referenced diagnostics, the same shape as Lean gate failures.
- "Lift the change into the model": when step 3 finds a learned machine that differs from the model, the difference (added transition, changed guard threshold) is itself a candidate patch; the Lean gate then decides whether the lifted model is still sound.
- Because qed generators are deterministic and qed controls state encoding, generated-vs-modified equivalence for RTL can often be combinational (matched registers) and hence cheap with EQY; for legacy RTL with different encodings, sequential equivalence via induction is required.

### Gaps
- EQY's handling of retimed/re-encoded sequential designs was not visible on the opened index page.
- Kani's limitations (unwinding, no_std support specifics) were not on the opened page; read the Kani "Limitations" chapter.
- No opened source on industrial-scale ioco tools (e.g. TorXakis, Axini) for this session.
- No source found on applying active automata learning directly to RTL simulations (Verilator) for FSM recovery, although it is technically straightforward; flagged as an experiment idea, not a finding.

---

## 5. Books, tooling summary and access status (PAYWALLED / MUST OBTAIN)

### Takeaway
All core tools are open source with permissive licences (LearnLib Apache-2.0, AALpy MIT, RALib Apache-2.0, Daikon unrestricted, Kani open source, Yosys/EQY/SymbiYosys open source). Several seminal papers and the two key books are paywalled and should be obtained through a library rather than downloaded into the repository (repo rule: never commit papers).

### Cited Findings
Tool summary (all [OPENED] unless marked):
- LearnLib — Java, Apache-2.0, active+passive learning, equivalence approximations incl. W-method and black-box checking — [learnlib.de](https://learnlib.de/).
- AALpy — Python, MIT, deterministic/nondeterministic/stochastic/VPA learning, passive k-tails/RPNI/Alergia — [GitHub](https://github.com/DES-Lab/AALpy).
- RALib — Java, Apache-2.0, register automata (SL*, SLλ) — [GitHub](https://github.com/LearnLib/ralib).
- Synoptic/CSight/InvariMint — log-based FSM and CFSM inference — [GitHub](https://github.com/ModelInference/synoptic).
- Daikon — dynamic invariant detection, C/C++/Java/etc. — [Daikon](https://plse.cs.washington.edu/daikon/).
- Kani — Rust bounded model checker — [Kani](https://model-checking.github.io/kani/).
- EQY — Yosys-based formal equivalence — [EQY docs](https://yosyshq.readthedocs.io/projects/eqy/en/latest/).
- L# Rust prototype — mentioned in the TACAS 2022 abstract — [Springer](https://link.springer.com/chapter/10.1007/978-3-030-99524-9_12) [SEARCH-VERIFIED]; repository URL not located.

### PAYWALLED / MUST OBTAIN

*Status, 2026-12-10: many items below are now held locally; [`../wanted.md`](../wanted.md) lists what is still missing and [`../../library.md`](../../library.md) what is held.*

Books:
- **M. Broy, B. Jonsson, J.-P. Katoen, M. Leucker, A. Pretschner (eds.), *Model-Based Testing of Reactive Systems: Advanced Lectures*, LNCS 3472, Springer, 2005.** [NOT OPENED] Why: the standard reference for FSM conformance testing (W/Wp/UIO/distinguishing sequences), ioco, and a chapter on automata learning; underpins qed's equivalence-oracle and conformance-test design.
- **C. de la Higuera, *Grammatical Inference: Learning Automata and Grammars*, Cambridge University Press, 2010.** [NOT OPENED] Why: definitive textbook on passive (RPNI, EDSM, state merging) and active learning; needed to choose and justify qed's passive mining algorithms.
- **B. Steffen, F. Howar, M. Merten, "Introduction to Active Automata Learning from a Practical Perspective", SFM 2011, LNCS 6659, pp. 256–296.** [NOT OPENED; cited as "Introduction to Active Automata Learning" on learnlib.de] Why: practical guide to mappers, oracles and LearnLib usage.
- **F. Howar, B. Steffen, "Active Automata Learning in Practice", in *Machine Learning for Dynamic Software Analysis*, LNCS 11026, 2018.** [NOT OPENED] Why: updated practical survey with lessons from industry.

Papers:
- Angluin 1987 (Information and Computation) — foundation of L*; Elsevier PW. [NOT OPENED]
- Isberner, Howar, Steffen, TTT, RV 2014 — algorithm choice for long counterexamples; Springer PW. [SEARCH-VERIFIED]
- Cassel, Howar, Jonsson, Steffen, FAoC 2016 and SEFM 2014 — register automata/EFSM learning, closest formal class to qed machines; Springer PW. [SEARCH-VERIFIED / NOT OPENED]
- Aarts et al., Tomte papers (FMSD 2015; ICTAC 2015) — automatic abstraction for data parameters, needed for integer thresholds. [NOT OPENED]
- Lorenzoli, Mariani, Pezzè, GK-tail, ICSE 2008 — EFSM inference with Daikon guards; ACM PW. [SEARCH-VERIFIED]
- Ammons, Bodík, Larus, POPL 2002 — seminal specification mining; ACM PW. [NOT OPENED]
- Yang et al., Perracotta, ICSE 2006 — temporal rule mining from imperfect traces; ACM/IEEE PW. [NOT OPENED]
- Beschastnikh et al., Synoptic FSE 2011; CSight ICSE 2014 — log-based model inference. [NOT OPENED] (author copies likely OA)
- Chow 1978 (W-method), Fujiwara et al. 1991 (Wp), Lee & Yannakakis 1994 (ADS) — IEEE PW; conformance-test construction for qed's equivalence oracle. [NOT OPENED]
- Peled, Vardi, Yannakakis, Black Box Checking, 1999/2002 — learning + model checking of model-derived properties. [NOT OPENED]
- Tretmans 2008, LNCS 4949 — ioco tutorial; Springer PW. [SEARCH-VERIFIED]
- Clarke, Kroening, Lerda, CBMC, TACAS 2004 — C bounded model checking. [NOT OPENED]
- Pnueli, Siegel, Singerman, TACAS 1998; Necula, PLDI 2000 — translation validation, the pattern for per-generation qed checks. [NOT OPENED]
- Smeenk et al., ICFEM 2015 (LNCS 9407) and Schuts et al., iFM 2016 (LNCS 9681) — publisher versions PW, but author copies are on the Radboud project pages (OA). [OPENED project pages]
- Fiterău-Broştean et al., SPIN 2017 (ACM) and CAV 2016 (Springer) — author copies OA on Radboud pages. [SEARCH-VERIFIED]
- Walkinshaw, Taylor, Derrick, EMSE 2016 — Springer PW, author copy OA on White Rose. [SEARCH-VERIFIED]
- Vaandrager, "Model Learning", CACM 2017 — fetch blocked (403); obtain the author copy. [NOT OPENED]

### Inferences
- A practical qed stack: Rust-native harness generation in `crates/harness`, learning via AALpy (prototype) or LearnLib (scale), with an importer from learned Mealy `.dot` to `.tuml` patches; Daikon for ranges/rules; Kani/CBMC/EQY+SymbiYosys obligations generated by cartridges for proof-grade conformance. Heavy learning runs belong on CI or `aec`.
- Since L# already has a Rust prototype and qed is Rust, a native learner avoiding JVM/Python dependencies is a realistic later step, but not required to start.

### Gaps
- Licence and repository URL for the L# Rust prototype not found.
- Whether Synoptic/Texada are still maintained was not checked.
- No source opened that combines LLM-proposed models with automata learning as the oracle/abstraction (a likely 2024–2026 research thread); a targeted search is recommended.
