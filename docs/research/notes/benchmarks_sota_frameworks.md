# Benchmarks for comparing qed with agentic and spec-driven frameworks

Scope: SWE-bench and its variants and their cost metrics, spec-driven development (SDD) tools
(GitHub Spec Kit, Kiro, BMAD, Tessl, OpenSpec) and any evaluations of them, benchmarks for
model or DSL generation, fault-injection and mutation benchmarks, and how to report iterations,
tokens and cost fairly. Complements `docs/benchmarks/plan.md`.

Provenance: **[full text]**, **[abs]**, **[page]** and **[NOT OPENED]** as in the other notes;
**[full text, local copy]** means read from the user's git-ignored copy under `downloads/` (see
`../library.md`), on 2026-12-08. Items 24 onward were added from the local copies.
Read on 2026-12-08.

## A. SWE-bench family and its problems

1. **SWE-bench: Can Language Models Resolve Real-World GitHub Issues?** Jimenez, Yang, Wettig,
   Yao, Pei, Press, Narasimhan. ICLR 2024. https://arxiv.org/abs/2310.06770 [abs]
   - 2,294 issue/PR pairs from 12 Python repositories, scored by FAIL_TO_PASS and PASS_TO_PASS
     tests. At launch the best model (Claude 2) solved 1.96%.

2. **Introducing SWE-bench Verified.** OpenAI, 2024-08-13 (updated 2025-02-24).
   https://openai.com/index/introducing-swe-bench-verified/ [page]
   - 93 developers screened 1,699 samples with three annotators each. **68.3% were removed** as
     underspecified, having unfair tests, or other issues, leaving 500 tasks. GPT-4o went from
     16% to 33.2% (with Agentless).

3. **SWE-Bench+: Enhanced Coding Benchmark for LLMs.** Aleithan, Xue, Mohajer, Nnorom, Uddin, Wang.
   2024. https://arxiv.org/abs/2410.06992 [abs]
   - Of SWE-Agent+GPT-4's "resolved" patches, **32.67% had the solution leaked** in the issue and
     **31.08% passed only because the tests were weak**. After filtering, the resolution rate fell
     from 12.47% to 3.97%. Over 94% of issues predate the models' knowledge cutoffs. The same
     problems affect Lite and Verified.

4. **SWE-Bench Pro.** Deng, Da, Pan, He, Ide, Garg et al. (Scale AI). 2025.
   https://arxiv.org/abs/2509.16941 [abs]
   - 1,865 long-horizon tasks from 41 repositories, split into public, held-out and
     commercial/proprietary sets for contamination resistance. Human-verified.

5. **Agentless.** Xia, Deng, Dunn, Zhang. 2024. https://arxiv.org/abs/2407.01489 [abs]
   - Also built **SWE-bench Lite-S** by removing issues with the exact patch in the description or
     with insufficient information. It reports cost per issue ($0.70) next to accuracy.

6. **SWE-smith: Scaling Data for Software Engineering Agents.** Yang, Lieret, Jimenez, Wettig et al.
   2025. https://arxiv.org/abs/2504.21798 [abs]
   - *Synthesises* task instances by breaking existing tests in any Python repository (fault
     injection): 50k instances from 128 repositories. A fine-tuned 32B model reached 40.2% on
     Verified. This is the template for a qed fault-injection benchmark.

## B. Reporting cost, iterations and reliability

7. **AI Agents That Matter.** Kapoor, Stroebl, Siegel, Nadgir, Narayanan. 2024 (TMLR 2025 per the
   Princeton record). https://arxiv.org/abs/2407.01502 [abs]
   - Accuracy-only benchmarking makes agents "needlessly complex and costly" and leads to
     "mistaken conclusions about the sources of accuracy gains". It calls for **joint cost and
     accuracy (Pareto) reporting**, held-out sets, and standardised evaluation. Simple baselines
     were Pareto-better than state-of-the-art agents on HumanEval (per the project page).

8. **Holistic Agent Leaderboard (HAL).** Kapoor, Stroebl, Kirgis et al. ICLR 2026.
   https://arxiv.org/abs/2510.11977 [abs]
   - 21,730 rollouts, 9 models and 9 benchmarks, for about **$40,000**. Higher reasoning effort
     *reduced* accuracy in most runs. Log inspection found agents searching for the benchmark on
     HuggingFace instead of solving tasks. The 2.5B tokens of logs are shared.

9. **Cost-of-Pass: An Economic Framework for Evaluating Language Models.** Erol, El, Suzgun,
   Yuksekgonul, Zou. 2025. https://arxiv.org/abs/2504.13359 [abs]
   - **Cost-of-pass = expected money spent per correct solution** (cost per attempt divided by
     success rate). The frontier cost-of-pass is compared with the cost of a human expert. Majority
     voting and self-refinement "rarely justify the costs".
   - Applied to agents in **Efficient Agents** (Wang et al. 2025, https://arxiv.org/abs/2508.02694
     [abs]): 96.7% of OWL's performance at $0.228 instead of $0.398, a 28.4% better cost-of-pass.

10. **Evaluating Large Language Models Trained on Code (Codex, pass@k).** Chen et al. 2021.
    https://arxiv.org/abs/2107.03374 [abs]
    - The unbiased pass@k estimator. Repeated sampling solved 70.2% of HumanEval at k = 100,
      against 28.8% at k = 1. pass@k rewards *trying more* and hides cost.

11. **τ-bench.** Yao, Shinn, Razavi, Narasimhan. 2024. https://arxiv.org/abs/2406.12045 [abs]
    - Introduces **pass^k**: the probability that *all* k trials succeed, which measures
      reliability. GPT-4o was below 50% on pass^1 and below 25% on pass^8 (retail).

12. **How Do AI Agents Spend Your Money?** Bai et al. 2026. https://arxiv.org/abs/2604.22750 [abs]
    - Runs on the same task vary **up to 30x in tokens**, input tokens dominate, and more tokens do
      not buy accuracy. Single-run cost figures are therefore misleading.

## C. Spec-driven development tools and their evaluations

13. **Understanding Spec-Driven Development: Kiro, spec-kit, and Tessl.** Böckeler (Thoughtworks),
    martinfowler.com, 2025-10-15. https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html
    [page; full text, local copy]
    - Three levels: *spec-first*, *spec-anchored* and *spec-as-source*. All three tools are
      spec-first. Only Tessl aims at spec-anchored or spec-as-source ("GENERATED FROM SPEC - DO NOT
      EDIT", one spec per file).
    - Kiro turned a small bug into 4 user stories with 16 acceptance criteria. Spec Kit produced
      repetitive markdown that was "tedious to review", and its agent ignored spec notes and
      duplicated classes.
    - Spec-as-source risks "the downsides of both MDD and LLMs: inflexibility and
      non-determinism". Tessl's specs sit at a low abstraction level, one spec per code file
      (`@generate`, `@test` tags); even so, code generated several times from the same spec
      differed, and she had to make the spec "more and more specific to increase the
      repeatability". She also notes that MDD's parseable structure "had upsides that we're
      losing".

14. **Tool pages.** GitHub Spec Kit (https://github.com/github/spec-kit [page]: constitution,
    specify, plan, tasks, implement, converge; no effectiveness claims, about 154k stars). Kiro
    (https://kiro.dev/docs/specs/ [page]: requirements.md, design.md, tasks.md, with dependency
    "waves"; effectiveness claims are unquantified). BMAD Method
    (https://github.com/bmad-code-org/BMAD-METHOD [page]: agent personas, "Fast Lane" versus "Full
    Depth"; no benchmarks). Tessl: see item 24.

15. **Specification Artifacts in Open-Source Pull Request Workflows Do Not Reduce Defects.** Hill.
    ESEM 2026 (LIPIcs). https://drops.dagstuhl.de/storage/00lipics/lipics-vol394-esem2026/LIPIcs.ESEM.2026.84/LIPIcs.ESEM.2026.84.pdf
    [full text, local copy]
    - 88,052 PRs in 119 repositories, with SZZ defect tracing, propensity matching,
      within-author comparison and twelve robustness checks. **None of the five vendor-derived
      hypotheses held.** Defect introduction was −0.6 pp (p = 0.133). Rework showed no
      protective effect (+1.2 pp within-author, p = 0.001; +0.5 pp matched, p = 0.146; rework =
      a follow-up PR on the same code within 30 days, 13.4% of PRs). Spec quality predicted
      neither defects (p = 0.164) nor rework. "Developers spec their hardest work." One subgroup
      ran the other way: in repositories with no detected AI use, specs went with less rework
      (−3.3 pp, p = 0.014).
    - Caveat: these are tracking-issue "spec artifacts", *not* SDD tool output, which no repository
      in the sample committed. "No vendor has published empirical evidence."

16. **Spec-Driven Development as Prescribed and as Practiced.** Agarwal, Singhal, Macvean,
    Vasilescu, Breaux. 2026. https://arxiv.org/abs/2608.25202 [abs]
    - Interviews with 21 practitioners and SpecMine, a corpus of 470,795 spec files from 73,030
      repositories. SDD gives more reliable agent behaviour but **higher planning and review
      costs**. Specs drift. Spec–code checks happen only when a change is complete.

17. **The EPIC Framework for Spec-Driven Development.** Claudino et al. 2026.
    https://arxiv.org/abs/2610.07534 [abs]
    - Scored 114 SDD repositories against ISO/IEC/IEEE 29148. The top third by spec quality spent
      **11.8% of commits on bug fixes against 20.4%** for the bottom third (observational).

18. **Spec-Driven Development Benchmark 2026.** Francis (Uvik Software, a vendor), 2026-10-15.
    https://uvik.net/?p=7598 [page]
    - 50 brownfield Python tickets, one model (claude-sonnet-5), 45-minute time boxes, blind
      review. Merged: OpenSpec 84%, Kiro 82%, BMAD 82%, Spec Kit 80%, no spec 72%. Cost per merged
      ticket: Kiro $2.35, no spec $2.43, OpenSpec $2.71, Spec Kit $3.33, BMAD $4.23. Review defects
      per merged ticket: 0.46 with specs against 0.86 without. Spec phases took 28–44% of tokens.
    - The authors' own noise band is ±10 pp, so the arms are *not* separable. It is useful as a
      protocol template, not as evidence.

19. **Other SDD papers** [abs]: a practitioner guide that defines spec-first, spec-anchored and
    spec-as-source (Piskala 2026, https://arxiv.org/abs/2602.00180); a multivocal review with a
    four-month Spec Kit pilot (Farrag 2026, https://arxiv.org/abs/2605.01160); and **A Gated
    Spec-Driven Workflow: An Audit-Trail Study** (Abdo, Brom 2026, https://arxiv.org/abs/2611.05094).
    In the last one, almost every control was an instruction executed by the model it constrains,
    and the orchestrator that "runs and judges its own checks" was the weak point. It recorded
    undeclared changes in 11 of 247 checks and stopped work in only 4.

## D. Benchmarks for model and DSL generation

20. **DSL-Bench.** Zhou, Ye, Gao, Wei, Zheng. 2026. https://arxiv.org/abs/2611.05168 [abs]
    - 18 DSLs, each with a syntax checker and a semantic oracle, and 7 LLMs. Mean **syntax pass was
      31.4% against 11.6% semantic pass**. **77% of the variance comes from the DSL and 7.9% from
      the model.** "Knowledge demand" correlates most strongly with failure (r = −0.51).

21. **From Text to DSL: Evaluating Grammar-Based Model Generation Using Open LLMs.** Baber, Hili,
    Schwab, Challier, Satrin. 2026 (SOMET). https://arxiv.org/abs/2605.15865 [abs]
    - 39 open LLMs (0.5–32B) with few-shot prompts, measured on syntactic validity, semantic
      completeness and inter-model reference consistency. Small models (gemma3:12b,
      mistral:7b-instruct) came close to large ones.

22. **ModelSet: a dataset for machine learning in model-driven engineering.** Hernández López,
    Cánovas Izquierdo, Sánchez Cuadrado. SoSyM 21(3), 2022. https://models-lab.github.io/blog/2021/modelset
    [page]
    - More than 5,000 Ecore and 5,000 UML models with over 28,000 domain labels. A source of
      realistic domain models to translate into `.tuml` seeds.
    - Already covered elsewhere: SysMBench (`multi_domain_engineering.md`) and the domain-modeling
      benchmark (arXiv 2608.15255, `llm_mde_and_cnl.md`).

## E. Fault injection and mutation

23. **Are Mutants a Valid Substitute for Real Faults in Software Testing?** Just, Jalali,
    Inozemtseva, Ernst, Holmes, Fraser. FSE 2014.
    https://homes.cs.washington.edu/~rjust/publ/mutants_real_faults_fse_2014.pdf [full text;
    local copy also held]
    - 357 real faults (Defects4J), 230,000 mutants. Mutant detection correlates significantly with
      real-fault detection independently of coverage. **73% of real faults are coupled to common
      mutants, and 27% are not**. 17% are coupled to no mutant at all, mostly algorithmic changes
      or code deletion. Conditional-operator, relational-operator and statement-deletion mutants
      couple best.

24. **Tessl: what it actually is (late 2025 to 2026).** Tessl documentation, `llms.txt` and
    `llms-full.txt` snapshot (2026, changelog to April 2026) [full text, local copy]; Davenport,
    "Tessl Review (2026): The Spec-as-Source Bet", CodeMySpec blog, 2026-06-03 [full text, local
    copy; a competitor's blog]; Sethi, "Spec Kit vs Kiro vs Tessl", Enact blog, 2026 [full text,
    local copy; a competitor's blog]; Maple, "Navigating AI Native Development", Tessl slides,
    2025 [full text, local copy; no data].
    - **Two products.** The *Spec Registry* (open beta 2025-09-16: versioned "spec" packages
      describing how to use external libraries, "10,000+" per Tessl) became, on 2026-01-29, a
      **registry of agent skills** ("Skills are the new code"): versioned, security-scanned
      (Snyk) bundles of instructions installed with `tessl install`. The *Tessl Framework*, the
      spec-as-source engine, was in closed beta from 2025-09-16 and, per the 2026-06 review, still
      not generally available; the observed output language was JavaScript.
    - **Framework mechanics** (changelog): specs are markdown files with `@generate`,
      `@describe`, `@test` and `@use` annotations; `tessl build` generates code and tests and
      has "a post-generation fix loop"; **generated code carries a self-hash**, `tessl status`
      checks whether each spec's code and tests are in sync, and `tessl stamp` re-records
      spec/code hashes "after intentional edits", i.e. hand edits to generated code are tolerated
      and re-blessed. There is no formal checking of the spec itself.
    - **The 2026 docs are about context engineering, not specs**: skills, "factories" that turn
      issues into PRs, agentic code review, and **evals** that always run a no-context baseline
      against a with-context arm and report score, cost per solution, turns, tokens and agent
      time per scenario. Their worked example: a skill scored 47 points above the no-skill
      baseline, and a deliberately gutted skill scored 39.3 against the baseline's 39.4 (used to
      check that scenarios detect the loss).
    - No published effectiveness data for the Framework was found in any of these sources.

## Gaps

- No published head-to-head of SDD frameworks with a credible design (controls, repeated runs,
  more than one model). Item 18 is underpowered, and item 15 does not test the tools themselves.
- No benchmark evaluates **model-level change requests** (edit an existing model to satisfy a new
  requirement) with hidden acceptance checks. DSL-Bench and Text to DSL are generation from
  scratch.
- No standard metric for *review burden* (lines, artifacts or minutes a human must read per
  accepted change). Spec tools are criticised precisely on this point (13, 16).

## Implications for qed

1. **Benchmark design (`bench/suite.toml`).** Take tasks as change requests on existing models
   (brownfield, as in 18), with **hidden acceptance checks** on generated behaviour (already
   planned). Include a SWE-smith-style **fault-injection track** (6): mutate a correct `.tuml`
   (remove a transition, flip a guard, drop a rule) with mutation operators and ask for the
   repair. Given the 73% coupling of item 23, also include some real, multi-location changes from
   the sessions.
2. **Baselines.** Run (a) qed, (b) the same LLM editing the generated code directly with tests
   (an Agentless-style fixed pipeline, item 5), and (c) at least one SDD tool (Spec Kit or
   OpenSpec) writing code from a spec. Use the same model, the same time and token budget, and
   the same hidden checks. Also run "no spec", because item 18's control was cheapest per ticket
   for small tasks. Adopt Tessl's eval discipline (24): every arm paired with a no-context
   baseline, and a deliberately degraded control ("gutted" model or instructions) to show that
   the tasks can detect a loss.
3. **Report the Pareto front, not a single score.** For each arm report: success rate; **pass^k**
   for reliability (k = 3–5; qed's determinism after the patch should show here, item 11);
   cost-of-pass in tokens and dollars (9); LLM rounds to acceptance; input, output and cached
   tokens separately (12, and prompt caching in `llm_tool_efficiency.md`); wall time; and **review
   burden** (lines of model diff against lines of code diff a human must read). Repeat each task
   at least 3 times, given the 30x variance (12). Publish logs, as HAL does (8).
4. **Guard against leakage and weak tests.** SWE-bench+ (3) found that 63% of "resolved" patches
   were leaked or under-tested. Write the qed task descriptions without solution hints, keep a
   held-out task set (7), and use behaviour checks with both positive and negative traces (state
   sequences that must be accepted and rejected), not one happy path.
5. **Position against SDD honestly.** The strongest available evidence says that spec artifacts
   alone do not reduce defects (15) and that SDD adds planning and review cost (16). qed's claim
   is different: the spec (model) is *checked* by the Lean gate, and code is *derived* from it
   deterministically. Item 13's warning about "MDD inflexibility plus LLM non-determinism" does
   not apply to qed's generation step. Tessl, the only SDD tool aiming at spec-as-source, has
   (as of 2026) kept its generator in closed beta, generates with an LLM (non-deterministic,
   1:1 spec-to-file), detects drift by hashes and lets users re-bless edited output (`tessl
   stamp`), and has repositioned toward skills and evals (24). qed's distinguishing points are
   therefore: a checked model, deterministic generation, and refusal (not re-blessing) of edits
   to generated files. qed must show that the gate removes the "orchestrator
   judges its own checks" weakness of instruction-based gates (19). Record this framing in
   `docs/paper/notes.md`.
6. **Measure the DSL effect.** DSL-Bench (20) attributes 77% of variance to the language. The
   paper can test whether `.tuml` (low "knowledge demand", because CNL plus the in-context
   grammar) lands at the easy end, by running the same LLMs on `.tuml` tasks and on equivalent
   tasks in, for example, SysML v2 textual notation or plain code.
