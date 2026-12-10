# LLM-based extraction of models and specifications from existing code (2021–2026)

Conventions. "Opened" means I read the primary page: the arXiv abstract page or arXiv API record, the NDSS page, or the vendor doc. "NOT OPENED" means the item is known only from a search snippet or from memory, and it must be checked before citing. arXiv preprints are open access unless marked otherwise. Numbers are as the authors report them in their abstracts; I did not reproduce them. Note: many 2026 arXiv IDs (26xx.xxxxx) are recent preprints that have not been peer reviewed unless a venue is given.

---

## Q1. LLMs generating UML class, sequence or state diagrams from code; legacy reverse engineering (COBOL); architecture recovery

### Takeaway
The most reliable code→model results come from hybrids: deterministic structure extraction (parsers, dependency graphs, rule-based UML) plus LLM steps for abstraction (which classes are *domain* concepts, which components are architecturally significant, what a rule means). Pure LLM output shows typical defects: missing key classes, confused or missing relationships, hallucinated elements. Peer-reviewed accuracy figures are scarce and use incompatible metrics. Behavioural diagrams (state, sequence) recovered *from code* are much less studied than class diagrams.

### Cited Findings
**Class / domain models from code**
- *Towards Automated Domain Model Extraction from Source Code using Heuristics and Open-Source LLMs*. Mancas, Ammam, Ali, Delcourt, Sahraoui. MODELS 2026. Open (arXiv). Opened. It combines structural and semantic heuristics with iterative LLM reasoning over *ranked subsets* of code elements, so it runs on small local models without the whole system in context. The abstract reports "high F1-scores" on 10 projects with curated domain models, but gives no number there. — [arXiv 2608.12228](https://arxiv.org/abs/2608.12228). **qed:** this is the closest template for `qed reverse`. Extract implementation structure deterministically, then let the LLM rank and abstract it into domain classes.
- *UML Class Diagram Evaluation and Repair Strategies based on LLMs*. Jie Liang, Peng Liang, Chong Wang. Journal submission, 2026. Open (arXiv). Opened. Using SDMetrics plus expert review, it finds that LLM class diagrams miss key classes, confuse or omit relationships, lack inheritance, and contain unused classes and circular dependencies. Detection-guided repair fixes 85% of key-class problems, 46% of coupling problems, 69% of inheritance problems and 100% of unused-class and cycle problems. — [arXiv 2608.28800](https://arxiv.org/abs/2608.28800). **qed:** relationship and association errors are the hardest to repair. Derive associations deterministically from field types or foreign keys, not from the LLM.
- *Query2Diagram: Answering Developer Queries with UML Diagrams*. Baryshnikov, Alekseev, Nikolenko. 2026. Open (arXiv, code on GitHub). Opened. A fine-tuned Qwen2.5-Coder-14B produces query-focused diagrams in structured JSON. The authors check them with automatic structural-defect detection and report lower defect rates than state-of-the-art general LLMs. — [arXiv 2604.23816](https://arxiv.org/abs/2604.23816). **qed:** structured output (JSON/IR) plus a structural defect checker matches qed's grammar-constrained patches. Partial, query-scoped models are a useful mode.
- *Large Language Models for Software Engineering Diagrams: A Systematic Review of UML and ER modelling*. Rahmanian, Sami, Yu. 2026. Open (arXiv). Opened. It covers 64 studies from 2023–2025. Most target class diagrams built from natural language. Little work covers transformation and consistency checking. Recurring limitations are hallucinated diagram elements, prompt sensitivity, weak reproducibility and non-standard metrics. — [arXiv 2607.26100](https://arxiv.org/abs/2607.26100). **qed:** the gap the review names (consistency checking, multi-view) is where the Lean gate adds value.
- *Generating Software Architecture Description from Source Code using Reverse Engineering and LLM*. Hatahet, Knieke, Rausch. 2025. Open (arXiv). Opened. The pipeline is reverse-engineered component diagram → LLM filter for "core components" → few-shot LLM-generated **state machine diagrams from code logic** (C++ examples). It is a demonstration with no quantitative accuracy in the abstract. — [arXiv 2511.05165](https://arxiv.org/abs/2511.05165).

**Architecture recovery**
- *Semref: Semantic-Enhanced Automatic Refinement of Architecture Recovery Results Using LLMs*. Zhang, Liu, Sun, Xu et al. ICSE 2026. Open (arXiv). Opened. The LLM plus dependency analysis refines the output of 10 existing recovery tools on 9 projects with ground truth. Normalized gains are 17.72–43.35%, with relative improvements of +118.57% on MoJoFM and +100.41% on a2a_adj. — [arXiv 2607.23774](https://arxiv.org/abs/2607.23774). **qed:** the LLM works best as a *refiner* of deterministic output, not as the primary extractor.
- *ArchAgent: Scalable Legacy Software Architecture Recovery with LLMs*. Pan, Mao, Ma, Ling. ICASSP 2026. Open (arXiv). Opened. It combines static analysis, adaptive code segmentation and contextual pruning. In its ablation, adding dependency context improves accuracy. — [arXiv 2601.13007](https://arxiv.org/abs/2601.13007).

**COBOL / legacy modernization**
- *AgentModernize*. Ahmed, Galib. 2026. Open (arXiv). Opened. An explicit intermediate "Behavioral Specification Graph" captures **92.3% of gold-standard rules at 90.2% precision**, but the regenerated code preserves only 23.0% mean business-equivalence rate (GPT-4o-mini). The paper says "the bottleneck is code generation, not extraction". The benchmark is synthetic (8 scenarios). — [arXiv 2605.17535](https://arxiv.org/abs/2605.17535). **qed:** this supports qed's split. LLM extraction into an inspectable spec works, and deterministic generators should replace LLM code generation.
- *From Code to Requirements: Agentic Reverse Engineering of Business Rules at Enterprise Scale*. Agrawal, Das et al. 2026. Open (arXiv). Opened. Seven agents with static analysis and human escalation points produce business requirements documents in under 9 minutes per service. The authors corroborate extracted rules against production defect records and claim a >98% cost reduction from a modelled (IFPUG) baseline. This is an industrial self-report, not a controlled study. — [arXiv 2609.22719](https://arxiv.org/abs/2609.22719).
- *XMainframe: A Large Language Model for Mainframe Modernization*. Dau et al. (FPT AI). 2024. Open (arXiv). Opened. It introduces MainframeBench. XMainframe scores +30% accuracy over DeepSeek-Coder on multiple-choice questions and 6× GPT-3.5 on COBOL summarization (BLEU-type metrics, not fidelity). — [arXiv 2408.04660](https://arxiv.org/abs/2408.04660).
- *CoSTAR: Constraint-Aware COBOL Section Summarization*. Lin, Jiang et al. 2026. Open (arXiv). Opened. It trains 7B/8B models on 3,764 execution-validated synthetic COBOL-summary pairs. Average relative gains are +25.38% ROUGE-L, +53.84% METEOR and +37.22% chrF. On an enterprise evaluation, Qwen3-8B beats the enterprise baseline. — [arXiv 2609.11332](https://arxiv.org/abs/2609.11332). **qed:** the training data is *execution-validated*, which is a cheap fidelity filter.
- *Quality Evaluation of COBOL to Java Code Transformation* (IBM watsonx Code Assistant for Z). Froimovich, Gal, Ibraheem, Ziv. Submitted to ASE 2025. Open (arXiv). Opened. The evaluation system combines analytic checkers with LLM-as-a-judge in CI. The abstract gives no accuracy figures. — [arXiv 2507.23356](https://arxiv.org/abs/2507.23356).
- IBM WCA4Z Code Explanation product docs. Opened via search result. Explanations are generated by a Granite-based model trained on COBOL, JCL, PL/I, REXX and Assembler explanations, with Simple, Detailed and Guided levels. They were tested against Enterprise COBOL for z/OS V6. No public accuracy numbers. — [IBM docs](https://www.ibm.com/docs/en/SSK5UBS_2.0/code-explanation/code-explanation-nav.html).
- *LLM Vs Rule-Based: The COBRAIN Tool and an Empirical Study on Extracting Business Rules from COBOL*. ACM, 2025. **NOT OPENED** (ACM returned 403). The snippet says that few-shot LLM extraction compared with the rule-based COBREX shows "strong precision and respectable accuracy". — [ACM DOI 10.1145/3756681.3756982](https://dl.acm.org/doi/10.1145/3756681.3756982). See PAYWALLED.
- *Leveraging Generative AI for Extracting Business Requirements from Legacy COBOL and PL/I Code*. Kalohia. SSRN 2025. **NOT OPENED** (snippet only). The snippet claims 93% agreement with expert rules on 3.2 MLOC and 70% less documentation effort. This is a single-author self-evaluation. — [SSRN 6055934](https://papers.ssrn.com/sol3/papers.cfm?abstract_id=6055934).
- *LLM-Assisted Retro-Documentation for Legacy COBOL Applications in Banking* (BNP Paribas). ACM. **NOT OPENED**. Per the snippet, single-LLM setups maximize factual fidelity, multi-LLM setups capture more business semantics, and implicit rules and edge cases are missed. — [DOI 10.1145/3786170.3788390](https://doi.org/10.1145/3786170.3788390).

### Inferences
- A qed reverse-engineering pipeline should extract classes, fields, enums and integer ranges with deterministic per-language front ends (tree-sitter, clang, rustc). The LLM should do (a) domain-concept selection and naming in CNL, (b) rule and invariant proposal, and (c) state-machine abstraction. The Lean gate and differential tests then decide.
- Extraction fidelity (≈90% recall/precision on rules in AgentModernize) is higher than LLM regeneration fidelity, which favours qed's deterministic generators.

### Gaps
- I found no peer-reviewed study giving precision and recall for **state machine diagrams extracted from embedded or general application code**, as opposed to protocols (see Q3). Hatahet et al. is a demonstration only.
- Siala and Lano's work (LLM plus abstraction rules for UML from code, "comparable to rule-based tools") is cited by 2608.12228 and 2607.26100. **NOT OPENED**, and its venue is unknown.
- I found no independent accuracy evaluation of IBM WCA4Z explanation.

---

## Q2. LLMs inferring formal specifications (invariants, pre/postconditions, contracts; Dafny/Verus/ACSL) and how verifiers filter hallucinations

### Takeaway
"LLM proposes, verifier disposes" is the dominant and best-validated pattern. Verifier-in-the-loop systems verify roughly 70–90% of benchmark programs. But **verifier acceptance overstates specification quality**: a spec can be proved and still be weak or wrong. Strength and intent need a second, independent check: symbolic or I/O tests, mutants, or comparison with a reference.

### Cited Findings
- *SpecGen: Automated Generation of Formal Program Specifications via LLMs*. Ma, Liu, Li, Xie, Bu. ICSE 2025. Open (arXiv). Opened. It runs a conversational generation phase, then four **mutation operators** on failing specs with heuristic selection of the verifiable ones (JML/OpenJML). It produces verifiable specs for **279/385** programs (SV-COMP Java plus a manual set), beating pure-LLM baselines, Houdini and Daikon. — [arXiv 2401.08807](https://arxiv.org/abs/2401.08807). **qed:** mutating near-miss proposals is a cheap way to repair rules the gate rejects, without another LLM call.
- *Enchanting Program Specification Synthesis by LLMs using Static Analysis and Program Verification* (AutoSpec). Wen, Cao, Su, Xu, Qin, He et al. CAV 2024. Open (arXiv). Opened. Static analysis decomposes the program, the LLM proposes ACSL specs bottom-up, and Frama-C/WP validates **each round** to avoid error accumulation. It verifies **79%** of programs (1.592× over prior work) and was applied to a real X509-parser. — [arXiv 2404.00762](https://arxiv.org/abs/2404.00762). **qed:** decompose (per class or state machine) and gate each increment. Do not accept a whole extracted model at once.
- *Can LLMs Transform Natural Language Intent into Formal Method Postconditions?* (nl2postcond). Endres, Fakhoury, Chakraborty, Lahiri. FSE 2024 (PACMSE). Open (arXiv). Opened. It defines metrics for **correctness** (the postcondition holds on the reference) and **discriminative power** (it rejects mutants). Generated postconditions were mostly correct and caught **64 real historical bugs in Defects4J**. — [arXiv 2310.01831](https://arxiv.org/abs/2310.01831). **qed:** use the same two metrics for extracted rules: true on the legacy behaviour, and kills mutants.
- *Evaluating LLM-driven User-Intent Formalization for Verification-Aware Languages*. Lahiri. FMCAD 2024. Open. Opened. It proposes **symbolic testing of specifications** for Dafny and F*, which covers rich specs (quantifiers, ghost state) that cannot be executed. The metric agrees closely with human labels. — [arXiv 2406.09757](https://arxiv.org/abs/2406.09757).
- *Lemur: Integrating LLMs in Automated Program Verification*. Wu, Barrett, Narodytska. ICLR 2024. Open. Opened. A calculus of transition rules in which the LLM proposes invariants as sub-goals and automated reasoners check them, with a **proof of soundness**. The abstract shows improvements on synthetic and competition benchmarks but gives no figures. — [arXiv 2310.04870](https://arxiv.org/abs/2310.04870). **qed:** a formal argument that an untrusted oracle cannot break soundness, which suits the paper's "trust by design" claim.
- *Clover: Closed-Loop Verifiable Code Generation*. Sun, Sheng, Padon, Barrett. Open (arXiv). Opened. It checks consistency **among code, docstring and formal annotations** in Dafny. It accepts up to 87% of correct instances with **zero false positives** on adversarial incorrect ones, and found 6 wrong programs in MBPP-DFY-50. — [arXiv 2310.17807](https://arxiv.org/abs/2310.17807). **qed:** three-way consistency (code ↔ model ↔ CNL description) is a direct analogue for lifted models.
- *ClassInvGen: Class Invariant Synthesis using LLMs*. Sun, Agashe, Chakraborty, Taneja, Barrett, Dill et al. 2025. Open. Opened. It **co-generates executable class invariants and test inputs** for C++, outperforms pure-LLM generation and Daikon, measures correctness and completeness with tests and mutants, and includes a case study on a high-integrity C++ codebase. — [arXiv 2502.18917](https://arxiv.org/abs/2502.18917). **qed:** this is closest to qed's class "rules". Generate the rule together with tests that exercise it.
- *Ranking LLM-Generated Loop Invariants for Program Verification*. Chakraborty, Lahiri et al. EMNLP Findings 2023. Open. Opened. A contrastive ranker orders candidates so fewer verifier calls are needed. — [arXiv 2310.09342](https://arxiv.org/abs/2310.09342).
- *Finding Inductive Loop Invariants using LLMs*. Kamath et al. 2023. Open. Opened. LLM candidates are checked by sound symbolic tools, and the LLM plus symbolic combination beats a purely symbolic baseline. — [arXiv 2311.07948](https://arxiv.org/abs/2311.07948).
- *LLM For Loop Invariant Generation and Fixing: How Far Are We?* Akhond, Chakraborty, Uddin. 2025. Open. Opened. Generation reaches at most **78%** success, but **repair of incorrect invariants reaches only 16%**. Domain knowledge and examples help substantially. — [arXiv 2511.06552](https://arxiv.org/abs/2511.06552). **qed:** do not rely on the LLM to fix gate rejections. Prefer resampling, mutation (SpecGen) or deterministic repair (`qed fix`).
- *AutoVerus: Automated Proof Generation for Rust Code*. Yang et al. OOPSLA 2025. Open. Opened. Agents generate, refine and debug proofs from verifier errors, producing correct proofs for **>90% of 150** tasks, more than half in under 30 s or 3 LLM calls. — [arXiv 2409.13082](https://arxiv.org/abs/2409.13082). Note that this generates proofs, not specs; the specs were given.
- *DafnyBench*. Loughridge et al. 2024. Open. Opened. It covers 750+ programs (~53k LOC). The best model reaches **68%** at generating the hints Dafny needs. Success improves with error feedback and drops as required code and hints grow. — [arXiv 2406.08467](https://arxiv.org/abs/2406.08467).
- *Verus-SpecGym*. Agarwal et al. 2026 preprint. Open. Opened. Specs are made executable (exec_spec) and tested against Codeforces tests and "hacks". The best model (Gemini 3.1 Pro) solves **77.8%**, other frontier models 51.1–57.8%, and open models 21.5–25.5%. **LLM-as-a-judge misses 26%** of the failures their evaluator catches. Failure modes include omitted input assumptions, accepting wrong outputs and rejecting valid ones. — [arXiv 2605.26457](https://arxiv.org/abs/2605.26457).
- *VerusEval: Evaluating LLM-Generated Verus Specifications Beyond Verifier Acceptance*. Wang et al. 2026 preprint. Open. Opened. It covers 13,716 artifacts on 762 tasks. **Only 42.3% of verifier-accepted artifacts pass all three semantic checks.** I/O evaluation rejects 23.6% of accepted ones, and of those that pass I/O, only 63.2% are proved equivalent to the reference. It also found 36 candidate defects in 61 *reference* contracts. — [arXiv 2610.26464](https://arxiv.org/abs/2610.26464). **qed:** the strongest evidence that passing the Lean gate (well-formedness and soundness) is necessary but not sufficient for an extracted model. It must also be checked against the legacy code's behaviour.

### Inferences
- For qed, the Lean gate plays the role of Frama-C, Verus or Dafny in these loops. It rejects ill-formed and inconsistent models. Hallucinated *but consistent* rules (too weak, too strong, or simply invented) pass it, so qed needs a behavioural oracle against the source (Q5).
- Per-element incremental gating (AutoSpec) and candidate ranking or mutation (SpecGen, ranker) cut LLM calls, which matches qed's token-efficiency goal.

### Gaps
- Pei et al., "Can Large Language Models Reason about Program Invariants?" (ICML 2023, PMLR) is **NOT OPENED** and known from memory only.
- I found no study of LLM spec extraction targeting **bounded-integer or embedded C state machines with MISRA-style constraints**, which is qed's core audience.

---

## Q3. LLMs extracting state machines from protocol implementations, RFCs, or embedded code

### Takeaway
Protocol FSM extraction is the most mature behavioural-model extraction area. Precision of 80–90%+ is reported, mostly from spec text (RFCs, 3GPP), and once from implementation code (ProtocolGPT). Validation is usually downstream: fuzzing coverage, or message acceptance by real implementations. That is a form of "test the model against the code".

### Cited Findings
- *Unleashing the Power of LLM to Infer State Machine from the Protocol Implementation* (ProtocolGPT). Wei, Chen, Du, Wu, Huang, Liu et al. 2024. Open (arXiv). Opened. It uses RAG over implementation **source code**. Precision is **>90%** on 6 protocol implementations, more than 30 points above baselines. Fuzzing with the inferred FSM gives **>20% more coverage** and found 2 zero-days. — [arXiv 2405.00393](https://arxiv.org/abs/2405.00393). **qed:** this is direct evidence that code→state machine works with retrieval. Recall is not reported in the abstract.
- *Large Language Model guided Protocol Fuzzing* (ChatAFL). Meng, Mirchev, Böhme, Roychoudhury. NDSS 2024. Open (NDSS). Opened. The LLM supplies message grammars and predicts next messages and states. Compared with AFLNet and NSFuzz it covers **+47.6% / +42.7% state transitions**, +29.6% / +25.8% states and +5.8% / +6.7% code coverage, and found 9 new vulnerabilities (against 3 and 4). — [NDSS page](https://www.ndss-symposium.org/ndss-paper/large-language-model-guided-protocol-fuzzing/). **qed:** the LLM's model is never trusted directly; the implementation's responses validate it.
- *Synthesizing Precise Protocol Specs from Natural Language for Effective Test Generation* (AUTOSPEC). Liu, Chakraborty, Liggesmeyer, Zeller. 2025. Open. Opened. It works in two stages: the LLM extracts protocol elements from RFCs, then a protocol *implementation* is used to refine them into a formal I/O-grammar spec. Test generation **needs no LLM**, and specs are human-readable, version-controlled and traceable to the text. It recovers **92.8% of client and 80.2% of server message types**, with **81.5% message acceptance** across SMTP, POP3, IMAP, FTP and ManageSieve. — [arXiv 2511.17977](https://arxiv.org/abs/2511.17977). **qed:** this is architecturally the same idea as qed: LLM to formal model once, deterministic tooling after, and the implementation as the refinement oracle.
- *FlowFSM: An Agentic Flow for Finite State Machine Extraction using Prompt Chaining*. Wael, Maklad, Hamdi, Elsersy. 2025. Open. Opened. It chains prompts over RFCs (FTP, RTSP) and reports "high extraction precision while minimizing hallucinated transitions". The numbers are not in the abstract; a third-party summary claims >81% precision and >85% recall (not verified). — [arXiv 2507.11222](https://arxiv.org/abs/2507.11222).
- *SpecGPT: Automated Extraction of Protocol State Machines from 3GPP Specifications with Domain-Informed Prompts and LLM Ensembles*. Zhang et al. 2025. Open. Opened. It segments specs, uses chain-of-thought and **ensembles** for reliability, and is evaluated on 5G NAS, NGAP and PFCP against manual ground truth, where it beats prior approaches. The abstract gives no figures. — [arXiv 2510.14348](https://arxiv.org/abs/2510.14348). **qed:** ensembles or majority vote on transitions are a cheap hallucination filter.
- *RAG-based LLM evaluation for protocol state machine inference with CoT*. Maklad et al. 2025. Open. Opened. It evaluates generated packets only with BLEU, ROUGE and WER (+18.19% / +14.81% / +23.45%), which are weak fidelity metrics. — [arXiv 2502.15727](https://arxiv.org/abs/2502.15727).
- RFSeek (RFC summary visualization) was found in search only. **NOT OPENED** — [arXiv 2509.10216](https://www.arxiv.org/pdf/2509.10216).

### Inferences
- For embedded code (switch-on-state, function-pointer tables, flags), a deterministic recogniser of state variables and transition sites plus LLM naming and guard abstraction is likely more precise than RAG alone. I found no published evaluation of this, so it is an inference.
- Conformance can be checked the ChatAFL / AUTOSPEC way: drive the legacy binary with event sequences generated from the extracted qed state machine and compare observed states and outputs.

### Gaps
- I found no LLM study extracting state machines specifically from **embedded or firmware C** with measured precision and recall.
- RFCNLP (Pacheco et al., IEEE S&P 2022, non-LLM) and PROSPER (LLM, HotNets 2023) are cited as baselines but were **NOT OPENED**.

---

## Q4. Code → requirements / documentation and its fidelity; hallucination in code summarization

### Takeaway
Code→NL is the least trustworthy direction. Hallucinated entities and intents are common, automatic detection reaches only about 73% F1, and an academic attempt to build code→requirements datasets with LLMs concluded that it "is not yet viable" without human supervision. Industrial reports claim large savings but are not controlled studies.

### Cited Findings
- *ETF: An Entity Tracing Framework for Hallucination Detection in Code Summaries*. Maharaj et al. (IBM Research). ACL 2025 Main. Open. Opened. CodeSumEval (~10K samples, summaries from 7 LLMs). Static analysis extracts code entities and the LLM maps and verifies each entity in the summary, reaching **73% F1** for hallucination detection with localisation. — [arXiv 2410.14748](https://arxiv.org/abs/2410.14748). **qed:** every name in a lifted CNL model should trace to a code entity (a deterministic check), which catches invented elements.
- *On the Viability of Requirements Generation From Code: An Experience Report*. Korn, Bartel, Unterbusch, Vogelsang. AIRE 2026 (RE workshop). Open. Opened. A RAG-supported agentic code→requirements generator with a human in the loop. The LLMs could not reliably produce high-quality requirements, could not generate non-implemented requirements, and could not inject requirement smells. Neither an LLM nor a single human reliably detected smells. — [arXiv 2606.25550](https://arxiv.org/abs/2606.25550).
- *Beyond Functional Correctness: Exploring Hallucinations in LLM-Generated Code*. Liu et al. TSE. Open. Opened. A taxonomy of 3 primary and 12 specific hallucination categories (code generation, not summarization). — [arXiv 2404.00971](https://arxiv.org/abs/2404.00971).
- *Verifiable Checks for Business Rule Consistency* (SIRNA). Tafese et al. (likely AWS). FMCAD 2026. Open. Opened. The LLM translates NL business-rule documentation into SMT. The implementation rules are also converted to SMT and checked against it, with fewer false positives and negatives than baselines and with explanations. — [arXiv 2608.00396](https://arxiv.org/abs/2608.00396). **qed:** this is the doc ↔ code consistency check qed could run between the CNL rule and the legacy rule.
- Bug-report summary hallucination study. **NOT OPENED** (snippet only). About 47.9% of 80 summaries omitted information and 12.3% contained fabrications. — [arXiv 2605.24137](https://arxiv.org/abs/2605.24137).
- Industrial code→bRD: see Agrawal et al. in Q1 (rules corroborated against production defects; the cost claims are modelled). — [arXiv 2609.22719](https://arxiv.org/abs/2609.22719).

### Inferences
- qed's CNL is formal, so a lifted rule is checkable, unlike prose requirements. This argues for skipping free-text "requirements" and emitting CNL rules plus short descriptions, then checking that the descriptions trace to entities (ETF-style).

### Gaps
- I found no measured hallucination *rate* for summarization of whole modules or repositories (ETF gives detection F1, not prevalence, in the abstract).

---

## Q5. Validating an extracted model: differential testing, equivalence/bisimulation, model-based tests against legacy code, "LLM proposes, checker disposes"

### Takeaway
Validation has three layers. (1) Formal well-formedness and soundness gates: Lemur proves soundness with an untrusted LLM. (2) Behavioural agreement with the original: I/O and differential tests, mutants, fuzzing with the model, round-trip correctness. (3) Where feasible, proved equivalence (verified lifting). The best single datum is VerusEval: verifier acceptance alone overstates quality, and under semantic checks only 42% of accepted specs come out clean.

### Cited Findings
- *Verified Code Transpilation with LLMs* (LLMLift). Bhatia, Qiu, Hasabnis, Seshia, Cheung. NeurIPS 2024 (venue from memory; the abstract page has no venue). Open. Opened. The LLM lifts source into a DSL/IR **and generates equivalence proofs**. Four DSLs are covered, beating symbolic lifting tools in benchmarks solved and time with far less build effort. — [arXiv 2406.03003](https://arxiv.org/abs/2406.03003). **qed:** for small functions (guards, effects, bounded integer operations), lift into qed's expression language and prove equivalence to the source semantics.
- *Tenspiler*. Qiu et al. ECOOP 2024 (from memory). Open. Opened. Verified lifting through a small IR (TensIR) that keeps lifting, verification and code generation cheap. — [arXiv 2404.18249](https://arxiv.org/abs/2404.18249). **qed:** a deliberately small IR is what makes the lifting search and its proof tractable, which supports qed's bounded action language.
- *Unsupervised Evaluation of Code LLMs with Round-Trip Correctness*. Allamanis, Panthaplackel, Yin. ICML 2024. Open. Opened. Predict (code → NL), feed back (NL → code), and check semantic equivalence with the original. It correlates with benchmark scores. — [arXiv 2402.08699](https://arxiv.org/abs/2402.08699). **qed:** code → qed model → `qed gen` → differential test against the original is a *deterministic* round trip, stronger than RTC because the back-translation is not an LLM.
- *SmartC2Rust*. Shiraishi, Cao, Shinagawa. 2024. Open. Opened. The iterative loop feeds compile errors, semantic discrepancies and unsafe statements back to the LLM, improving safety and equivalence over prior C→Rust work. — [arXiv 2409.10506](https://arxiv.org/abs/2409.10506).
- nl2postcond: postconditions are validated by correctness on the reference and **mutant discrimination**. — [arXiv 2310.01831](https://arxiv.org/abs/2310.01831).
- Lahiri: **symbolic testing** of specs for Dafny and F*. — [arXiv 2406.09757](https://arxiv.org/abs/2406.09757).
- Clover: three-way consistency, with **0 false positives** on adversarial cases. — [arXiv 2310.17807](https://arxiv.org/abs/2310.17807).
- Verus-SpecGym and VerusEval: executable specs tested against adversarial inputs. LLM-as-judge misses 26% of failures. — [2605.26457](https://arxiv.org/abs/2605.26457), [2610.26464](https://arxiv.org/abs/2610.26464).
- ChatAFL, ProtocolGPT and AUTOSPEC validate extracted FSMs by **running them against real implementations**: coverage, acceptance rate, bugs found. — [NDSS](https://www.ndss-symposium.org/ndss-paper/large-language-model-guided-protocol-fuzzing/), [2405.00393](https://arxiv.org/abs/2405.00393), [2511.17977](https://arxiv.org/abs/2511.17977).
- AgentModernize: extracted spec at 92.3% recall, yet regenerated code preserves only 23% of behaviour. Validation must be on *regenerated behaviour*, not just on the extracted spec. — [arXiv 2605.17535](https://arxiv.org/abs/2605.17535).

### Inferences
A proposed qed validation stack for `qed reverse` and `qed lift`, in order of cost:
1. Grammar and parse.
2. Lean gate.
3. Entity traceability, where every model name maps to a code symbol.
4. Generated tests from the model run against the legacy code: state-machine event sequences, boundary values of integer ranges, and rule violations.
5. Differential testing of `qed gen` output against the original on the same inputs.
6. Mutation discrimination: rules must reject mutants of the legacy code.
7. Bounded equivalence or bisimulation (SMT / yosys-smtbmc for hardware; Kani or CBMC for C and Rust) on small units.

Steps 1–5 are deterministic and token-free.

### Gaps
- I found no paper that **lifts direct code edits back into model patches** (round-trip engineering with LLMs for MDE). The arXiv search for LLM round-trip model synchronization returned nothing relevant. This looks like an open research niche for qed, which is a paper opportunity.
- I found no LLM study using bisimulation checking between an extracted state machine and code.

---

## Q6. Token cost and context strategies for large repositories

### Takeaway
Every scalable approach avoids feeding the whole repository. They use deterministic structure (dependency graphs, ranked repository maps, static slicing, segmentation) to choose a small context per LLM call. Few papers report token or dollar cost for model extraction specifically.

### Cited Findings
- Aider repository map. Opened. A compact map of files with key classes and function signatures, ranked by a graph algorithm over the file dependency graph and fitted to a token budget (`--map-tokens`, **default 1k tokens**), dynamically resized. — [aider docs](https://aider.chat/docs/repomap.html).
- *RepoGraph*. Ouyang et al. ICLR 2025. Open. Opened. A repository-level code graph plug-in that improves four SWE-bench systems (state of the art among open-source frameworks at the time). — [arXiv 2410.14684](https://arxiv.org/abs/2410.14684).
- *CodePlan*. Bairi et al. (Microsoft). FSE 2024 (venue from memory). Open. Opened. Incremental dependency analysis plus change may-impact analysis select context for each LLM edit across 2–97 files. — [arXiv 2309.12499](https://arxiv.org/abs/2309.12499). **qed:** may-impact analysis is the mechanism needed to lift a code edit to the *minimal* model patch.
- Domain model extraction with *ranked subsets* for small local LLMs. — [arXiv 2608.12228](https://arxiv.org/abs/2608.12228).
- ArchAgent: adaptive code segmentation and contextual pruning; dependency context improves accuracy. — [arXiv 2601.13007](https://arxiv.org/abs/2601.13007).
- AutoSpec: static-analysis decomposition to direct LLM attention, with per-round validation. — [arXiv 2404.00762](https://arxiv.org/abs/2404.00762).
- AutoVerus: more than half of tasks solved in ≤3 LLM calls. DafnyBench: success falls as required code and hints grow. — [2409.13082](https://arxiv.org/abs/2409.13082), [2406.08467](https://arxiv.org/abs/2406.08467).
- Agrawal et al.: under 9 minutes per service for an agentic code→bRD pipeline. — [arXiv 2609.22719](https://arxiv.org/abs/2609.22719).

### Inferences
- For qed, the cheapest design sends the LLM a deterministic "skeleton" (types, enums, state variables, transition sites, call graph slice) of one bounded context at a time. Its output is a qed patch, gated immediately. Lifting a code edit can be scoped by may-impact analysis to the model elements that generated the touched code; qed already has `qed trace` from generated code to model.

### Gaps
- I found no paper reporting tokens or dollars per KLOC for **model** extraction. Cost reporting is mostly time or call counts.

---

## PAYWALLED / MUST OBTAIN

*Status, 2026-12-10: many items below are now held locally; [`../wanted.md`](../wanted.md) lists what is still missing and [`../../library.md`](../../library.md) what is held.*


- **COBRAIN: LLM Vs Rule-Based, An Empirical Study on Extracting Business Rules from COBOL**. ACM, 2025. [DOI 10.1145/3756681.3756982](https://dl.acm.org/doi/10.1145/3756681.3756982). Fetch returned 403, and open-access status is unknown (a ResearchGate copy may exist). It matters because it is the only found head-to-head comparison of LLM and rule-based extraction from legacy code with precision figures: the baseline design for `qed reverse`.
- **LLM-Assisted Retro-Documentation for Legacy COBOL Applications in Banking** (BNP Paribas). ACM. [DOI 10.1145/3786170.3788390](https://doi.org/10.1145/3786170.3788390). Not opened. It is an industrial fidelity comparison of single-LLM and multi-LLM setups, and it reports missed implicit rules.
- **Kalohia, Leveraging Generative AI for Extracting Business Requirements from Legacy COBOL and PL/I Code**. SSRN / OpenReview. [SSRN](https://papers.ssrn.com/sol3/papers.cfm?abstract_id=6055934). SSRN is usually free with registration; not opened. It reports a 93% agreement claim on 3.2 MLOC, which needs scrutiny.
- **Pei et al., Can LLMs Reason about Program Invariants?** ICML 2023 (PMLR, open). Not opened; listed here only to verify. It is an early invariant-inference baseline.
- **Siala & Lano, LLM-based UML extraction from code** (venue unknown). Not opened. It is the cited comparison of LLM and rule-based class-diagram extraction.
