# LLM writes an intermediate model/spec/DSL and a deterministic generator emits code, vs the LLM writing final code directly (open-access evidence, 2020–2026)

Scope: primary papers where an LLM produces a model, DSL, IR, planning language or spec and a deterministic tool (generator, compiler, mapper, solver, planner) produces the artifact, compared with direct LLM code generation. Plus supporting evidence on nondeterminism, long-context degradation and token cost. This feeds the qed design: LLMs edit only `.tuml` models and Rust generators produce the artifacts.

Status legend: **[OPENED]** means I fetched the paper page or full text and the numbers below come from it. **[ABSTRACT ONLY]** means I opened the abstract page but not the result tables. **[NOT OPENED]** means I know it only from search snippets or secondary text, so check it before citing.

## Annotated paper list (quick reference)

1. **Comparing LLM-based and MDE-based code generation for agile MDE.** Qiaomu Xue, Kevin Lano (King's College London). 2025. Joint Proceedings of the STAF 2025 Workshops (AgileMDE et al.), CEUR-WS Vol-4122, CC BY 4.0. https://ceur-ws.org/Vol-4122/paper13.pdf **[OPENED, full text]**
2. **Less Is More: Measuring How LLM Involvement Affects Chatbot Accuracy in Static Analysis.** Krishna Narasimhan (F1Re BV). Apr 2026. arXiv 2604.21746 (preprint; a DOI 10.1145/3814885.3816409 appears in search results). https://arxiv.org/html/2604.21746 **[OPENED]**
3. **Compiled AI: Deterministic Code Generation for LLM-Based Workflow Automation.** Trooskens, Karlsberg, Sharma, De Brouwer, Van Puyvelde, Young, Thickstun, Alterovitz, De Brouwer. Apr 2026. arXiv 2604.05150 (preprint). https://arxiv.org/html/2604.05150v1 **[OPENED]**
4. **DSL or Code? Evaluating the Quality of LLM-Generated Algebraic Specifications: A Case Study in Optimization at Kinaxis.** Negin Ayoughi, David Dewar, Shiva Nejati, Mehrdad Sabetzadeh. 2026. ICSE-SEIP '26. arXiv 2601.00469. https://www.arxiv.org/pdf/2601.00469v2 **[OPENED, full text: abstract, introduction, RQ1 text; I did not transcribe the result tables]**
5. **A Hybrid Approach for EMF Code Generation: Code Templates Meet Large Language Models (iEcoreGen).** Xiao He, Ru Chen, Zeqing Zhang, Yanling Wang, Qiuyan Dong. Dec 2025. arXiv 2512.05498 (preprint). https://arxiv.org/html/2512.05498 **[OPENED]**
6. **Leveraging LLMs for Multi-File DSL Code Generation: An Industrial Case Study.** Sivajeet Chand, Alexander Pretschner (TUM), Kevin Nguyen, Peter Kuntz (BMW Group). Apr 2026. EASE 2026. arXiv 2604.24678. https://arxiv.org/html/2604.24678 **[OPENED]**
7. **LLM+P: Empowering Large Language Models with Optimal Planning Proficiency.** Bo Liu, Yuqian Jiang, Xiaohan Zhang, Qiang Liu, Shiqi Zhang, Joydeep Biswas, Peter Stone. 2023. arXiv 2304.11477 (the page names no venue). https://arxiv.org/html/2304.11477v3 **[OPENED]**
8. **Grammar Prompting for Domain-Specific Language Generation with Large Language Models.** Bailin Wang, Zi Wang, Xuezhi Wang, Yuan Cao, Rif A. Saurous, Yoon Kim. 2023. arXiv 2305.19234. The arXiv page says "camera-ready" but names no venue; I believe it is NeurIPS 2023 but did not verify. https://arxiv.org/abs/2305.19234 **[ABSTRACT ONLY]**
9. **Using Grammar Masking to Ensure Syntactic Validity in LLM-based Modeling Tasks.** Lukas Netz, Jan Reimer, Bernhard Rumpe. 2024. MODELS 2024 Workshop "MDE Intelligence". arXiv 2407.06146. https://arxiv.org/abs/2407.06146 **[ABSTRACT ONLY]**
10. **Assessing Code Generation with Intermediate Languages.** Xun Deng, Sicheng Zhong, Honghua Dong, Jingyu Hu, Sidi Mohamed Beillahi, Xujie Si, Fan Long. 2024. arXiv 2407.05411. https://arxiv.org/abs/2407.05411 **[ABSTRACT ONLY]**
11. **An Empirical Study of the Non-determinism of ChatGPT in Code Generation.** Shuyin Ouyang, Jie M. Zhang, Mark Harman, Meng Wang. 2023, revised 2024. arXiv 2308.02828, DOI 10.1145/3697010 (ACM TOSEM). https://arxiv.org/abs/2308.02828 **[ABSTRACT ONLY]**
12. **LongCodeBench: Evaluating Coding LLMs at 1M Context Windows.** Stefano Rando, Yuta Kyuragi, Luca Romani, Fabio Galasso, Alessio Sampieri, Luca Franco, John Yang, Tatsunori Hashimoto. 2025. arXiv 2505.07897v3. A search snippet says COLM 2025; the arXiv page does not. https://arxiv.org/html/2505.07897v3 **[OPENED]**
13. **An Empirical Study on Low-Code Programming using Traditional vs Large Language Model Support.** Yongkun Liu, Jiachi Chen, ..., John Grundy. 2024, revised Dec 2025. arXiv 2402.01156. https://arxiv.org/html/2402.01156v3 **[NOT OPENED: search summary only]**
14. **Semi-formal modeling as foundation for hybrid model-driven and LLM-based code generation (MoProCo).** Buchmann et al. 2026. Software and Systems Modeling, https://link.springer.com/article/10.1007/s10270-026-01442-1 **[NOT OPENED: Springer redirected to a login page, so open-access status is unverified; information below comes from a search snippet]**. The related ICSOFT 2025 paper "To Model, to Prompt, or to Code?" (Buchmann, Schwägerl, Peinl): https://scitepress.org/PublishedPapers/2025/135571 **[NOT OPENED]**
15. Found in search but **[NOT OPENED]**: "Planning-Coding Separation in LLM-Based Code Generation: An Empirical Study" (arXiv 2611.04320); "From Text to DSL: Evaluating Grammar-Based Model Generation Using Open LLMs" (arXiv 2605.15865); "Algorithm-Based Pipeline for Reliable and Intent-Preserving Code Translation with LLMs" (arXiv 2602.16106); "Is there a future for models in the LLM era?" (arXiv 2609.35281); "Formal Modeling in Software Engineering with LLMs: A Systematic Literature Review" (arXiv 2611.18577); "Diffs vs. Whole Files ... Flutter/Dart" (arXiv 2609.05779); LoCoBench (arXiv 2509.09614); "Lost in the Middle" (Liu et al., TACL 2024, arXiv 2307.03172).

---

## Q1. Studies where an LLM generates an IR, DSL, model, spec or planning language that is then compiled or generated deterministically, compared with direct generation. What differences were measured?

### Takeaway
Every head-to-head comparison I opened favours the "LLM emits a constrained intermediate form, then a deterministic tool finishes the job" design on correctness, sometimes by a wide margin: +15 to +25 pp for structured JSON IR over direct query generation on large models, 97.5–100% for a deterministic UML/OCL generator against 62.5–79% for a direct LLM, and 10–95% for PDDL+planner against 0–35% for an LLM planner. The gains depend on the LLM getting the intermediate form right, though. Small models can lose executability, and the pipeline collapses without in-context examples of the IR. The evidence is mostly small, single-domain studies.

### Cited Findings
- **Deterministic UML/OCL→code generator against a direct LLM.** CGBE (code-generation-by-example) generators synthesise deterministic UML/OCL→Kotlin/JavaScript transformations. Correctness was 97.5% syntactic and 97.5% semantic for Kotlin, and 100%/100% for JavaScript. A fine-tuned Llama2-7b reached 60.7%/53.5% (Kotlin) and 90%/80% (JavaScript). Direct DeepSeek API calls reached 79%/67% (Kotlin) and 73%/62.5% (JavaScript). The direct API approach produced "38 syntactically incorrect outputs from the 182 samples tested" — [Xue & Lano 2025, CEUR Vol-4122](https://ceur-ws.org/Vol-4122/paper13.pdf)
- The same paper calls CGBE "the only approach which can achieve reliable and repeatable 100% accuracy". It notes that the direct LLM is the simplest to apply: "only low user skills", with no generator construction needed — [Xue & Lano 2025](https://ceur-ws.org/Vol-4122/paper13.pdf)
- **Schema-constrained JSON IR with a deterministic mapper, against direct DSL query generation and an agentic approach.** The task was natural language to Joern CPGQL: 20 tasks × 3 repetitions at temperature 0. Result-match accuracy for direct (A1), IR (A2) and agentic (A3):
  - Qwen 72B: 43.3% / 58.3% / 25.0%
  - Llama 70B: 30.0% / 55.0% / A3 excluded
  - Qwen 7B: 31.7% / 35.0% / 15.0%
  - Llama 8B: 30.0% / 35.0% / 15.0%

  In A2, a hand-written mapper verified by 22 unit tests turns the JSON into CPGQL, and the LLM "never sees query syntax" — [Narasimhan 2026, arXiv 2604.21746](https://arxiv.org/html/2604.21746)
- **Caveat from the same paper.** With small models, the IR lowered execution success: Qwen 7B fell from 100% (A1) to 65.0% (A2) and Llama 8B from 100% to 53.3%. Small models struggle to fill the schema. The tasks the agentic approach solved were a strict subset of those A2 solved — [Narasimhan 2026](https://arxiv.org/html/2604.21746)
- **PDDL with a classical planner, against an LLM planning directly.** Success rates (%) across 7 domains, LLM-as-planner vs LLM+P:
  - Barman: 0 vs 20
  - Blocksworld: 20 vs 90
  - Floortile: 0 vs 0
  - Grippers: 25 vs 95
  - Storage: 0 vs 85
  - Termes: 0 vs 20
  - Tyreworld: 5 vs 10 (90 with the suboptimal LAMA alias)

  LLM+P **without** an in-context PDDL example scored 0% in every domain — [Liu et al. 2023, arXiv 2304.11477](https://arxiv.org/html/2304.11477v3)
- The LLM+P abstract says it "is able to provide optimal solutions for most problems" while LLMs alone "fail to provide even feasible plans for most problems" — [Liu et al. 2023](https://arxiv.org/abs/2304.11477)
- **DSL (AMPL model plus solver) against Python code, in industry.** Across 32 comparisons (4 variant pairs × 4 LLMs × 2 datasets), "the Python-based variants never outperform the AMPL-based ones" on relative error. AMPL was significantly better in 5 comparisons, with negligible to medium effect sizes. On executability, AMPL wins significantly when the natural-language description is structured first and refined with solver feedback; in other configurations Python can win. The authors conclude that "DSL model generation remains competitive, and in many cases even advantageous" with capable (reasoning) LLMs, despite Python's dominance in training data. The setting was a public dataset of 60 problems × 5 runs plus Kinaxis supply-chain cases — [Ayoughi et al., ICSE-SEIP 2026, arXiv 2601.00469](https://www.arxiv.org/pdf/2601.00469v2)
- **Grammar-first DSL generation.** Grammar prompting has the LLM "first predict a BNF grammar given a test input" and then generate under it. It is reported to make LLMs "perform competitively" on DSL tasks: SMCalFlow, Overnight, GeoQuery, PDDL planning, SMILES — [Wang et al. 2023, arXiv 2305.19234](https://arxiv.org/abs/2305.19234) (numbers not extracted)
- **Constrained decoding for modeling DSLs.** Grammar masking restricts LLM output to a MontiCore DSL grammar. A parser checks syntactic correctness, and the authors say masking "can dramatically improve the modeling capabilities of several LLMs" — [Netz, Reimer, Rumpe 2024, arXiv 2407.06146](https://arxiv.org/abs/2407.06146) (numbers not extracted). This is directly relevant to qed's BNF-constrained patches.
- **Counterpoint: an informal intermediate language works best for general code.** Across 11 models, "natural language consistently emerges as the most effective intermediate representation", with "no universally effective intermediate formal language". The authors find a "weak correlation between the correctness of intermediate solutions and final generation". Note that here the final code is still written by the LLM, not by a deterministic generator — [Deng et al. 2024, arXiv 2407.05411](https://arxiv.org/abs/2407.05411)
- **Translation via an intermediate spec.** A language-neutral intermediate specification is reported to raise micro-average accuracy from 67.7% to 78.5% over direct translation — arXiv 2602.16106 **[NOT OPENED: figure from a search summary only]**

### Inferences
- The pattern that holds up is "LLM fills a small, schema- or grammar-constrained structure; deterministic code does the syntax-heavy lowering". It matches the qed split of BNF patch, then Lean gate, then Rust generator.
- The failure mode moves from "wrong code" to "wrong or invalid model". This shows up in LLM+P's 0% without examples, small models' 53–65% executability on the JSON IR, and the "weak correlation" between intermediate and final correctness. qed therefore needs strong grammar constraints, few-shot or reference model examples, and validation with good diagnostics (the Lean gate). All three are supported by Netz et al. and by Narasimhan's mapper design.
- Most evidence comes from narrow DSLs (queries, planning, optimization, UML/OCL expressions). I found no controlled study of full multi-service applications generated from LLM-edited UML models against direct LLM coding of the same application.

### Gaps
- No large, multi-domain controlled benchmark of model+generator against direct code for whole applications.
- The quantitative tables of Grammar Prompting, Netz et al. and Deng et al. were not extracted (abstract pages only).
- "Planning-Coding Separation" (arXiv 2611.04320) was not opened.

---

## Q2. LLMs combined with template-based or model-to-text generators in MDE, and low-code platforms with LLMs

### Takeaway
Hybrid MDE pipelines, where templates or generators produce the structure and the LLM only fills or edits the model, beat LLM-only baselines on functional correctness. In the BMW case, the LLM edits a DSL and an existing generator produces Java and TypeScript, and expert reviewers rated the outputs highly. Evidence on maintainability is limited to expert Likert ratings and qualitative arguments.

### Cited Findings
- **iEcoreGen (EMF/JET templates plus LLM).** Templates generate the scaffolding: classes, getters/setters, factories and signatures. The LLM fills only the operation bodies, without modifying the rest of the class, and a compiler-error repair loop follows. pass@1 for iEcoreGen against the best LLM-only baseline (Base-R+CD+Fix):
  - DeepSeek-V3.2: 0.75 vs 0.58
  - Qwen3-Coder-480B: 0.71 vs 0.64
  - GPT-OSS-120B: 0.70 vs 0.54
  - Mistral-Small-24B: 0.50 vs 0.39
  - Llama-4-Maverick: 0.57 vs 0.54

  pass@3 reached 0.73–0.89 for iEcoreGen against 0.61–0.76 for the best baseline. compilation@k was comparable, slightly lower for the smaller models. This covers 20 tasks and 5 LLMs, with no token or variance measurements — [He et al. 2025, arXiv 2512.05498](https://arxiv.org/html/2512.05498)
- **BMW Financial Services, Xtext DSL with a custom Java/TypeScript generator.** Small LLMs edit multi-file DSL project snapshots; the generator emits the code. Fine-tuned DeepSeek-Coder-6.7B reached exact match 0.657, JSON validity 1.000 and structural fidelity 1.000. Raw Qwen2.5-Coder-7B reached EM 0.076. Generator toolchain acceptance on 20 sampled outputs was 1.00 for create and delete operations and 0.75 for add operations. Expert reviewers rated the outputs 4.50/5 overall. Effort-saving estimates were about 40% (up to 70–80%), but one reviewer said only 5–10% for large markets. The paper argues qualitatively that the DSL "captures the same domain intent with fewer tokens" but does not measure it. It also does not describe the generator as deterministic — [Chand et al., EASE 2026, arXiv 2604.24678](https://arxiv.org/html/2604.24678)
- **Xue & Lano** also argue that deterministic generators scale: they "apply the CSTL rules mechanically to their input, regardless of the input size and complexity, whereas LLM code generation tends to deteriorate with increasing input size". Direct LLM outputs were "not uniform in format and code style", for example a mix of bare expressions and full functions, and the model sometimes ignored formatting instructions — [Xue & Lano 2025](https://ceur-ws.org/Vol-4122/paper13.pdf)
- **MoProCo / SoSyM 2026.** A search snippet says the approach "generates far fewer output tokens" than black-box LLM prompting but consumes "24 to 46 times as many" input tokens, because codebase context is re-sent for each method-level call. It also notes that "fully reconciled models need no LLM runtime at all" — [Buchmann et al., SoSyM 2026](https://link.springer.com/article/10.1007/s10270-026-01442-1) **[NOT OPENED: Springer login redirect; verify before citing]**
- **Low-code.** A Stack Overflow mining study compares traditional low-code (visual languages, programming by demonstration) with LLM-based low-code. The two "significantly differ in scope, limitations and usage throughout the software development lifecycle, particularly during the implementation phase" — [Liu et al., arXiv 2402.01156](https://arxiv.org/html/2402.01156v3) **[NOT OPENED: search summary only]**

### Inferences
- iEcoreGen is the closest published analogue to qed's design: the generator owns the structure and the LLM owns only the bounded behaviour. It gains about 4–21 pp of pass@1 over LLM-only baselines. qed goes further by keeping behaviour in a bounded action language as well, so there is no LLM-written code at all. That step has no direct empirical evaluation that I found.
- The BMW study shows that small (7B), fine-tuned models can reliably edit a DSL that a generator consumes. This supports the claim that model-only edits lower model requirements, but the numbers come from a single setting.

### Gaps
- No study measured long-term maintainability (change cost over many revisions) for model+generator against LLM-written code.
- The MoProCo SoSyM numbers are unverified.

---

## Q3. LLM nondeterminism and consistency for code, and how deterministic generators mitigate it; long-context degradation for large codebases vs compact models

### Takeaway
LLM code generation is substantially nondeterministic, even at temperature 0. In the cited studies, deterministic compilation or generation removes run-to-run variance in the emitted artifact (100% reproducibility, against 95% for runtime LLM inference at temperature 0). Coding accuracy also degrades sharply on long contexts for many models, which favours editing a compact model over a large codebase. This last point is an inference: I found no study that tests model size against codebase size directly.

### Cited Findings
- **Nondeterminism of ChatGPT code generation.** Across 829 problems, the share of tasks with zero equal test outputs across repeated requests was 75.76% (CodeContests), 51.00% (APPS) and 47.56% (HumanEval). "Setting the temperature to 0 does not guarantee determinism in code generation", although it reduces nondeterminism relative to temperature 1 — [Ouyang et al., TOSEM, arXiv 2308.02828](https://arxiv.org/abs/2308.02828)
- **Compiled AI.** Here the LLM generates code once at "compile time" and then runs as static code. It reported "100% reproducibility and zero output entropy", against 95% reproducibility for runtime inference at temperature 0. On BFCL it reached 96% task completion (384/400); all 16 failures were caught at compile time, so deployed workflows ran with 100% reliability. Latency was 4.5 ms P50 against 2,004 ms for a direct LLM. On DocILE (n=5,680), KILE accuracy matched the direct LLM at 80.0%, and LIR was higher: 80.4% vs 74.5% — [Trooskens et al. 2026, arXiv 2604.05150](https://arxiv.org/html/2604.05150v1). Note: this paper's "deterministic" means freezing LLM-written code, not a model-to-text generator. The abstract and body also report different security figures.
- **Xue & Lano** cite inconsistency as the main reliability problem of LLM generation ("results are not always consistent and correct"). For MDE generation, "the transformed code is determined by the source model" — [Xue & Lano 2025](https://ceur-ws.org/Vol-4122/paper13.pdf)
- **Long-context degradation (LongCodeBench).** Claude 3.5 Sonnet on LongSWE-Bench fell from 29% at 32K to 3% at 256K. Gemini 2.5 Pro fell from 23% at 32K to 7% at 1M. Qwen2.5-14B on LongCodeQA fell from 70.2% (at 512K) to 40.0% (at 1M). The effect is not universal: GPT-4.1 rose from 72.6% to 80.0% on LongCodeQA. The authors say long context "remains a weakness for all models", and performance at short contexts does not predict performance at long ones — [Rando et al. 2025, arXiv 2505.07897](https://arxiv.org/html/2505.07897v3)
- "Lost in the Middle" (Liu et al., TACL 2024) is the usual citation for position-dependent context use — **[NOT OPENED]**, https://arxiv.org/abs/2307.03172

### Inferences
- A deterministic generator gives reproducibility by construction, so the only remaining nondeterminism is in the model patch, which is reviewable and diffable. This matches qed's "determinism" invariant. Most measured evidence of reproducibility (Compiled AI, CGBE) concerns the generation step, not end-to-end NL→artifact.
- Compact models put far less context in front of the LLM than a full generated codebase would. Given LongCodeBench, this should help reliability, but no study I found measures "model-in-context vs codebase-in-context" accuracy directly.

### Gaps
- No study measured the run-to-run variance of LLM-produced *models* (as opposed to code). Model patches may also be nondeterministic; the generator removes only downstream variance.
- Lost in the Middle and LoCoBench were not opened.

---

## Q4. Evidence on token and cost savings from compact representations

### Takeaway
Quantified evidence is thin and mixed. The compiled/deterministic approach saves orders of magnitude at *runtime* by amortising generation. A structured IR costs about the same per call as direct generation and far less than agentic loops. Claims that DSLs use fewer tokens than the equivalent code are mostly qualitative. One hybrid MDE tool reports fewer output tokens but 24–46× more input tokens (unverified).

### Cited Findings
- **Compiled AI.** A one-time 9,600 generation tokens and zero execution tokens, against 552 tokens per transaction for a direct LLM, 740 for LangChain and 805 for AutoGen. Break-even came after about 17 transactions, and the approach used 57× fewer tokens than a direct LLM at 1,000 transactions. The estimated monthly cost at 1M transactions was $555, against $22,000 for a direct LLM — [Trooskens et al. 2026](https://arxiv.org/html/2604.05150v1)
- **Less Is More.** Direct generation (A1) and the JSON IR (A2) each used under 2,000 tokens per task. The agentic approach (A3) used 3,081–42,790, with a median about 4× and a mean about 8× A2's, while being less accurate. A3 averaged 32.1 s per task against under 5 s for A1 and A2. "Token cost does not predict accuracy" — [Narasimhan 2026](https://arxiv.org/html/2604.21746)
- **BMW DSL case.** The claim that the DSL "captures the same domain intent with fewer tokens" (keeping output within context limits and shrinking the syntactic search space) is qualitative only, with no measured token counts. Average context/target size was about 196/199 LOC of DSL — [Chand et al. 2026](https://arxiv.org/html/2604.24678)
- **MoProCo.** Far fewer output tokens, but 24–46× more input tokens than black-box prompting — [SoSyM 2026](https://link.springer.com/article/10.1007/s10270-026-01442-1) **[NOT OPENED]**

### Inferences
- For qed, token savings come mainly from: (a) LLM output limited to small model patches rather than whole files; (b) no LLM involvement in regenerating artifacts, so each regeneration costs zero tokens, analogous to Compiled AI's amortisation; and (c) smaller context, if only the relevant model slice is sent. MoProCo warns that (c) is not automatic: re-sending large context per call can make input tokens dominate.
- Avoiding agentic, tool-heavy loops in favour of a single constrained structured output looked both cheaper and more accurate in the one study that compared them.

### Gaps
- I found no study that measures token counts of a UML/DSL model against the code generated from it. The compression ratio for qed `.tuml` against generated Rust and infrastructure code would need to be measured in-house.
- No published cost comparison of an iterative "LLM edits model + validator loop" against "LLM edits code + test loop" over a project's lifetime.
