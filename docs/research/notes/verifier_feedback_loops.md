# LLM + Verifier / Compiler / Formal-Checker Feedback Loops and Automated Repair (2020–2026)

Scope: open-access primary papers relevant to a qed-style loop (LLM proposes a model patch, then a Lean 4 checker returns structured diagnostics, then the LLM repairs until the patch passes), with the goal of minimizing round trips and tokens.

Provenance convention: every URL below was opened during this research (arXiv abstract, HTML, or PDF). "[abs only]" means only the abstract page was read, so the numbers come from the abstract. "[full text]" means the HTML or PDF body was read. Items that were seen only in search snippets and never opened are listed under Gaps as **NOT OPENED**.

### Annotated paper list (quick reference)

| # | Paper | Authors | Year / venue | Checker | Opened |
|---|---|---|---|---|---|
| 1 | Is Self-Repair a Silver Bullet for Code Generation? | Olausson, Inala, Wang, Gao, Solar-Lezama | 2023 / ICLR 2024 | unit tests | [full text] https://arxiv.org/html/2306.09896 |
| 2 | Teaching Large Language Models to Self-Debug | Chen, Lin, Schärli, Zhou | 2023 / arXiv (the abstract page lists no venue; it is widely cited as ICLR 2024, but that was not verified on the page) | execution, unit tests, SQL execution | [full text PDF] https://arxiv.org/abs/2304.05128 |
| 3 | Baldur: Whole-Proof Generation and Repair with LLMs | First, Rabe, Ringer, Brun | 2023 / arXiv (FSE 2023 per common citation, not verified on the page) | Isabelle/HOL | [abs only] https://arxiv.org/abs/2303.04910 |
| 4 | LeDex: Training LLMs to Better Self-Debug and Explain Code | Jiang et al. | 2024 / NeurIPS 2024 | tests | [abs only] https://arxiv.org/abs/2405.18649 |
| 5 | Clover: Closed-Loop Verifiable Code Generation | Sun, Sheng, Padon, Barrett | 2023 / arXiv | Dafny + consistency checks | [abs only] https://arxiv.org/abs/2310.17807 |
| 6 | Towards AI-Assisted Synthesis of Verified Dafny Methods | Misu, Lopes, Ma, Noble | 2024 / FSE 2024 (PACMSE) | Dafny | [abs only] https://arxiv.org/abs/2402.00247 |
| 7 | DafnyBench: A Benchmark for Formal Software Verification | Loughridge et al. | 2024 / arXiv | Dafny | [full text] https://arxiv.org/html/2406.08467 |
| 8 | AutoVerus: Automated Proof Generation for Rust Code | Yang et al. | 2024 / OOPSLA 2025 | Verus | [full text, first ~100k chars] https://arxiv.org/html/2409.13082 |
| 9 | Automated Proof Generation for Rust Code via Self-Evolution (SAFE) | Chen et al. | 2024 / arXiv | Verus | [abs only] https://arxiv.org/abs/2410.15756 |
| 10 | AlphaVerus: Bootstrapping Formally Verified Code Generation through Self-Improving Translation and Treefinement | Aggarwal, Parno, Welleck | 2024 / arXiv | Verus | [abs only] https://arxiv.org/abs/2412.06176 |
| 11 | Lean Copilot: LLMs as Copilots for Theorem Proving in Lean | Song, Yang, Anandkumar | 2024 / NeuS 2025 | Lean 4 | [abs only] https://arxiv.org/abs/2404.12534 |
| 12 | DeepSeek-Prover-V1.5: Harnessing Proof Assistant Feedback for RL and MCTS | Xin et al. | 2024 / arXiv | Lean 4 | [abs only] https://arxiv.org/abs/2408.08152 |
| 13 | Goedel-Prover-V2: Scaffolded Data Synthesis and Self-Correction | Lin et al. | 2025 / arXiv | Lean 4 | [abs only] https://arxiv.org/abs/2508.03613 |
| 14 | APOLLO: Automated LLM and Lean Collaboration for Advanced Formal Reasoning | Ospanov, Farnia, Yousefzadeh | 2025 / arXiv | Lean 4 | [abs only] https://arxiv.org/abs/2505.05758 |
| 15 | Solving Formal Math Problems by Decomposition and Iterative Reflection (Delta Prover) | Zhou et al. | 2025 / arXiv | Lean 4 | [abs only] https://arxiv.org/abs/2507.15225 |
| 16 | Learning to Repair Lean Proofs from Compiler Feedback (APRIL) | Wang et al. | 2026 / ICLR 2026 VerifAI workshop | Lean 4 | [abs only] https://arxiv.org/abs/2602.02990 |
| 17 | Fix, Not Just Resample: Bounded Compiler-Guided Repair in Lean 4 | Deng, Farber, Narasimha, Sivakumar, Xue | 2026 / arXiv | Lean 4 | [full text] https://arxiv.org/html/2610.26942 |
| 18 | Sage: Formalization with Semantic Correction | Hirtz et al. | 2026 / arXiv | Lean 4 + semantic rater | [full text, first ~100k chars] https://arxiv.org/html/2609.35790 |
| 19 | Proof Automation with Large Language Models (PALM) | Lu, Delaware, Zhang | 2024 / ASE 2024 | Coq | [abs only] https://arxiv.org/abs/2409.14274 |
| 20 | Fixing Rust Compilation Errors using LLMs (RustAssistant) | Deligiannis, Lal, Mehrotra, Rastogi | 2023 / arXiv | rustc | [abs only] https://arxiv.org/abs/2308.05177 |
| 21 | FeedbackEval: Evaluating LLMs in Feedback-Driven Code Repair | Dai et al. | 2025 / arXiv | compiler, tests, LLM | [abs only] https://arxiv.org/abs/2504.06939 |
| 22 | Type-Constrained Code Generation with Language Models | Mündler, He, Wang, Sen, Song, Vechev | 2025 / arXiv (PLDI 2025 per common citation, not verified on the page) | TypeScript type system, enforced during decoding | [abs only] https://arxiv.org/abs/2504.09246 |
| 23 | Self-Refine: Iterative Refinement with Self-Feedback | Madaan et al. | 2023 / arXiv (NeurIPS 2023 per common citation, not verified) | self-feedback only | [abs only] https://arxiv.org/abs/2303.17651 |
| 24 | Reflexion: Language Agents with Verbal Reinforcement Learning | Shinn et al. | 2023 / arXiv (NeurIPS 2023 per common citation, not verified) | tests + self-reflection | [abs only] https://arxiv.org/abs/2303.11366 |
| 25 | Large Language Models Cannot Self-Correct Reasoning Yet | Huang et al. | 2023 / ICLR 2024 | none (intrinsic) | [abs only] https://arxiv.org/abs/2310.01798 |

---

## Q1: Systems using Lean, Coq/Rocq, Isabelle, Dafny, Verus, F*, SMT, or compiler feedback for iterative LLM repair

### Takeaway
Checker-in-the-loop repair now works across every major proof assistant and verifier. The strongest systems do not just regenerate everything. They localize the failure, repair only the failing step or sub-lemma (often with error-type-specific prompts), and keep the best version so far. That cuts sample budgets by one to two orders of magnitude compared with independent resampling (APOLLO: 25,600 down to a few hundred; AutoVerus: 2 calls vs 59 for the same number of tasks solved).

### Cited Findings

**Lean 4**
- APOLLO uses Lean compiler errors to fix syntax, locate faulty steps, and isolate failing sub-lemmas. It hands the easy goals to automated solvers and sends only the remaining goals to an LLM with a low top-K budget. It then recombines the pieces and rechecks, up to a user-set attempt limit. Results: 84.9% on miniF2F among models under 8B parameters with a sampling budget below 100; Goedel-Prover-SFT reaches 65.6% while sample complexity drops "from 25,600 to a few hundred"; o3-mini and o4-mini go from about 3–7% to over 40%. — [APOLLO](https://arxiv.org/abs/2505.05758)
- Bounded compiler-guided repair inside tactic search. The repair model is a 4B model with greedy decoding that sees three things: the Lean proof state at the failing position, the failed tactic, and Lean's verbatim error. On LeanDojo (1,990 theorems), pass@1 at K=5 rises from 29.9% with no repair (R=0) to 33.5% at R=1 and 34.0% at R=3. That is up to 82 more theorems, or up to a 32% relative gain at K=1. On Lean Workbook validation, the rate goes from 21.4% (R=0) to 39.8% (R=1) to 42.9% (R=2), with zero regressions. — [Fix, Not Just Resample](https://arxiv.org/html/2610.26942)
- The APRIL dataset pairs 260,000 erroneous Lean proofs with compiler diagnostics, repair targets, and explanation targets. A fine-tuned 4B model beats the strongest open-source baseline at single-shot repair. The abstract gives no numeric figure. — [APRIL](https://arxiv.org/abs/2602.02990)
- In Goedel-Prover-V2, the 32B model scores 88.1% on MiniF2F at pass@32 in standard mode and 90.4% in verifier-guided "self-correction mode" (+2.3 points). The 8B model reaches 84.6%. — [Goedel-Prover-V2](https://arxiv.org/abs/2508.03613)
- DeepSeek-Prover-V1.5 moves beyond single-pass whole-proof generation by adding RL from proof assistant feedback (RLPAF) and RMaxTS, an MCTS variant with intrinsic-reward exploration. It scores 63.5% on miniF2F-test and 25.3% on ProofNet. — [DeepSeek-Prover-V1.5](https://arxiv.org/abs/2408.08152)
- Delta Prover combines decomposition with iterative reflection on Lean verifier errors. It reports 95.9% on miniF2F-test and claims better test-time scaling than Best-of-N. The abstract gives no iteration counts. — [Delta Prover](https://arxiv.org/abs/2507.15225)
- Sage targets autoformalization. Its corrector receives "structured diagnostics (location and error messages)" from Lean, paired with a semantic critique. The round budget is T=5 on Omni-MATH and T=10 on IMO-Unformalized. Ablation results (Omni-MATH, pass@1): compile rate goes from 62.0% with no loop to 95.7% with a syntax-only loop. Joint compile-and-semantic-fidelity goes from 29.7 (no loop) to 42.7 (syntax loop) to 50.3 (syntax plus semantic loop). At pass@4, the joint score goes from 50.7 to 61.7 to 73.3. The average number of repairs per item is 3.2 for Qwen3-32B and 1.1 for stronger ~27B backbones. — [Sage](https://arxiv.org/html/2609.35790)
- Lean Copilot needs on average 2.08 manually entered proof steps, versus 3.86 for aesop, and automates 74.2% of proof steps, versus 40.1% for aesop. — [Lean Copilot](https://arxiv.org/abs/2404.12534)

**Isabelle / Coq**
- Baldur generates whole proofs for Isabelle/HOL. Adding the prior failed proof and its error message as context "further improves automated proof generation." Baldur proves 8.7% more theorems than Thor, and together they reach 65.7% of 6,336 theorems. The abstract does not separate out the size of the repair effect. — [Baldur](https://arxiv.org/abs/2303.04910)
- PALM (Coq) studied 520 GPT-3.5 proof errors. The LLM usually got the high-level proof structure right but the low-level details wrong. PALM therefore generates with the LLM and then repairs with targeted symbolic methods. It proves 76.6% to 180.4% more theorems than state-of-the-art baselines on more than 10,000 theorems, including 1,270 new ones. — [PALM](https://arxiv.org/abs/2409.14274)

**Dafny**
- DafnyBench (750+ programs): the best model (Claude 3 Opus) reaches 67.8% at n=10 attempts with verifier-error feedback, versus 59.8% for GPT-4 Turbo, 44.0% for GPT-3.5, and 26.9% for Dafny alone. The feedback is the raw verifier message, e.g. "(20,11): Error: index out of range." The authors say models struggle to use this feedback well. — [DafnyBench](https://arxiv.org/html/2406.08467)
- Verified Dafny synthesis on 178 MBPP problems: GPT-4 produced verified, human-checked methods for 58% of problems, with chain-of-thought plus retrieval prompting working best. A contextless prompt solved 19% and a signature-plus-tests prompt about 10%. — [Misu et al.](https://arxiv.org/abs/2402.00247)
- Clover adds consistency checks between code, annotations, and docstrings on top of Dafny. It accepts up to 87% of correct programs, has zero false positives on adversarial incorrect programs, and found 6 wrong programs in MBPP-DFY-50. — [Clover](https://arxiv.org/abs/2310.17807)

**Verus (Rust)**
- AutoVerus routes each verification error to an error-type-specific repair agent. It covers 8 error types (pre/post-condition, loop invariant before or at end of loop, assertion, arithmetic overflow, index bounds, type mismatch), plus an assertion agent and a generic default agent. It solves more than 90% of 150 tasks, and more than half finish in under 30 seconds or 3 LLM calls. — [AutoVerus](https://arxiv.org/html/2409.13082)
- SAFE fine-tunes self-debugging on the incorrect proofs it synthesizes, so the model learns to repair from verifier feedback. It reaches 52.52% on an expert benchmark, versus 14.39% for GPT-4o. — [SAFE](https://arxiv.org/abs/2410.15756)
- AlphaVerus introduces "Treefinement," a tree search over program refinements driven by verifier feedback. It also filters misaligned specs and programs to prevent reward hacking. The abstract gives no numbers. — [AlphaVerus](https://arxiv.org/abs/2412.06176)

**Compiler / tests**
- RustAssistant fixes about 74% of real-world Rust compilation errors at peak, using LLM iteration. — [RustAssistant](https://arxiv.org/abs/2308.05177)
- With supervised fine-tuning, LeDex improves self-debugging pass@1 by up to 15.92% and pass@10 by 9.30% across four benchmarks; RL adds up to 3.54% and 2.55% more. — [LeDex](https://arxiv.org/abs/2405.18649)
- Reflexion reaches 91% pass@1 on HumanEval, versus 80% for GPT-4. — [Reflexion](https://arxiv.org/abs/2303.11366)
- Self-Refine reports about 20% absolute average improvement over one-step generation across 7 tasks, using self-feedback only. — [Self-Refine](https://arxiv.org/abs/2303.17651)
- LLMs struggle to self-correct reasoning without external feedback, and performance sometimes degrades. — [Huang et al.](https://arxiv.org/abs/2310.01798)

### Inferences
- In a qed-style loop, the Lean gate plays the role of the "external feedback" that Huang et al. show to be necessary. Loops that use only self-critique (Self-Refine style) should not be trusted for correctness.
- The best-performing designs share three traits: (a) localize the failure to an element or step, (b) repair locally rather than regenerating everything, and (c) run deterministic or symbolic fixers before the LLM. Examples are APOLLO's automated solvers, PALM's symbolic repair, and AutoVerus's `loop_isolation(false)` trick, which solved 5 tasks with zero LLM calls. For qed, this suggests a deterministic "auto-fix" pass in Rust/Lean before any LLM round trip, for trivially repairable diagnostics such as dangling references or missing defaults.

### Gaps
- F* and SMT/Z3-specific repair loops were not covered: no paper was opened.
- Absolute iteration counts for Baldur, Delta Prover, Goedel-V2, and RustAssistant were not available from the pages opened.

---

## Q2: How many iterations help? (diminishing returns)

### Takeaway
The evidence is consistent: most of the benefit comes in the first one to three repair rounds. Later rounds add little and can cost more than drawing fresh samples. Cap the loop at around 3 rounds, then escalate by restarting from a fresh sample, switching to a stronger model, or asking a human.

### Cited Findings
- In Lean 4 bounded repair, the first repair attempt captures 84–96% of the total gain at R=3. At K=8, the first repair yields about 0.46 theorems per added second, versus 0.02–0.03 for the second and third attempts. Runtime overhead at K=8 grows from 200.5 s (R=0) to 367.3 s (R=1) to 485.7 s (R=3), i.e. 2.4×. — [Fix, Not Just Resample](https://arxiv.org/html/2610.26942)
- In DafnyBench, the best models succeed on the first attempt about 54% of the time. Later attempts show "rapidly diminishing returns," plateauing at about 65% around n≈5. — [DafnyBench](https://arxiv.org/html/2406.08467)
- In Self-Debugging, the maximum was 10 turns, but "the successful debugging processes mostly end within 3 turns." — [Self-Debugging (PDF)](https://arxiv.org/abs/2304.05128)
- In FeedbackEval, iterative feedback helps, but the marginal benefit shrinks after two or three iterations. — [FeedbackEval](https://arxiv.org/abs/2504.06939)
- In AutoVerus, tasks solved in the debugging phase averaged 3.5 iterations (median 2), and only 2 needed more than 8 (the cap was 10). Escalation policy: raise the candidate count from 3 to 5 after a failed fix; switch to a stronger assertion agent after 3 failures; delete the offending invariant or assert after 5 failures. — [AutoVerus](https://arxiv.org/html/2409.13082)
- In Olausson et al., for a fixed budget, the number of initial samples matters more than the number of repairs. One repair per feedback was the best overall setting. Example (GPT-4 on APPS): 10 initial samples with 1 repair each gives 1.05× the pass@20 baseline, while 2 initial samples with 10 repairs each gives 0.97× the pass@22 baseline. Gains are marginal or absent at small budgets. — [Olausson et al.](https://arxiv.org/html/2306.09896)
- In Sage, stronger backbones needed only about 1.1 repairs per item on average, versus 3.2 for Qwen3-32B. — [Sage](https://arxiv.org/html/2609.35790)

### Inferences
- A reasonable default policy for qed is: at most 2–3 repair rounds on the same patch lineage, then restart from a fresh patch proposal while keeping the diagnostics as context. Olausson's result that breadth beats depth supports restarting rather than continuing to deepen.
- Stronger models need fewer rounds (Sage), so token savings from fewer rounds can offset a higher per-token price. This should be measured in qed rather than assumed.

### Gaps
- No opened paper gives a per-round token-cost curve for Lean specifically. The Lean bounded-repair paper reports seconds, not tokens.
- The per-round curve for Self-Refine was not available from the abstract.

---

## Q3: Does richer or structured feedback reduce iterations? Are there studies comparing feedback formats?

### Takeaway
Yes, with caveats. Feedback that carries location, the actual result, and context (unit-test outcomes, proof state, error-type-specific instructions) consistently beats a bare pass/fail signal. Bare compiler text is one of the weaker signals. Who writes the feedback matters a lot: human or stronger-model feedback roughly doubles repair success. For cascading errors, systems fix one prioritized error at a time while still collecting all of them.

### Cited Findings
- **Feedback format ablation (Self-Debugging, Table 2):** On MBPP with GPT-4, accuracy goes from a 72.8 baseline to 78.8 with simple pass/fail feedback, 80.6 with unit-test feedback, 80.4 with UT plus explanation, and 80.2 with UT plus trace. On TransCoder with GPT-4: 77.3, 80.9, 88.8, 90.4, 89.5 in the same order. On TransCoder with Codex: 80.4, 89.3, 91.6, 92.5, 87.9 (trace hurt there). On Spider, with no tests, simple feedback gives no notable gain (Codex 81.3 → 81.3), while self-explanation gives 84.1. Without execution, models "tend to be overconfident in their own initial predictions." — [Self-Debugging (PDF)](https://arxiv.org/abs/2304.05128)
- **FeedbackEval feedback-type comparison (repair success rate):** mixed feedback 63.6%, LLM-expert 62.9%, test 57.9%, minimal 53.1%, compiler 49.2%, LLM-skilled 48.8%. Compiler feedback alone gives only a "moderate" benefit. — [FeedbackEval](https://arxiv.org/abs/2504.06939)
- **Feedback quality (Olausson et al.):** On HumanEval, Code Llama's repair success rate is 9.1% with its own feedback, 20.1% with GPT-3.5 feedback, and 39.3% with GPT-4 feedback. On APPS, GPT-3.5 goes from 4.7% to 11.5% with GPT-4 feedback. With human feedback, GPT-4's repair pass rate goes from 33.3% to 52.6% (1.58×), and the gap grows with problem difficulty (competition level: 3.67% vs 14.67%). GPT-4's feedback was obviously inaccurate in 32 of 80 cases, versus 7 of 80 for humans. — [Olausson et al.](https://arxiv.org/html/2306.09896)
- **Error-typed, structured routing (AutoVerus):** Each iteration collects all errors but repairs one, by priority: type errors, then index or arithmetic errors, then invariant-before-loop errors, then report order. Each agent's prompt contains the program, the error snippet and details, and an expert fix instruction for that error type. Success rates by error type range from 42.5% (arithmetic overflow) to 91.8% (invariant failing at loop end), 57.4% overall across 657 uses. A repair is accepted only if the verification score improves, or if the count of the targeted error type drops without losing verified functions. The best-so-far program is always kept. — [AutoVerus](https://arxiv.org/html/2409.13082)
- **What gets fixed (Lean):** With the proof state, the failed tactic, and the verbatim error as input, repair fixes shallow tactic failures (no progress/simp 14.6%, apply/exact 13.2%, rfl 11.0%) far more often than structural ones (type mismatch 1.8%, syntax 2.0%, unsolved/timeout 0.8%). The overall fix rate is 6.2% per rejected tactic. — [Fix, Not Just Resample](https://arxiv.org/html/2610.26942)
- **Raw verifier messages are hard to use:** DafnyBench feeds the raw "(line,col): Error: ..." message back to the model and observes that models struggle to use it. — [DafnyBench](https://arxiv.org/html/2406.08467)
- **Semantic plus syntactic feedback (Sage):** A syntax-only loop raises compile rate to 95.7%, but adding semantic (fidelity) feedback raises the joint correctness score from 42.7 to 50.3 (pass@1). Passing the compiler is not the same as being correct. — [Sage](https://arxiv.org/html/2609.35790)
- **Location plus localized repair (APOLLO):** compiler errors are used to isolate failing sub-lemmas, which are then repaired individually. — [APOLLO](https://arxiv.org/abs/2505.05758)
- **Low-level vs high-level errors (PALM):** LLM-generated Coq proofs usually have the right high-level structure but wrong low-level details. — [PALM](https://arxiv.org/abs/2409.14274)

### Inferences
- For qed's Lean diagnostics, the evidence supports a structured record per violation: element ID or path, rule ID or category, expected vs actual, and a short rule-specific fix hint, as in AutoVerus's expert instructions. This should beat passing raw Lean output (DafnyBench, FeedbackEval's compiler result).
- On "all errors vs first error": AutoVerus collects all errors but fixes one by priority, and Sage routes location-tagged diagnostics. Search snippets (not verified in the opened text) said Sage passes the first 5 errors but prioritizes the first, to avoid cascades. A practical design is to return all diagnostics, deduplicated, with root causes first and suspected cascades marked, and to ask for a fix of the top-priority group. No opened study directly compares "all errors at once" with "first error only" in an ablation.
- Rule-category routing in Lean (one rule ID per invariant) maps naturally onto AutoVerus's error-type agents, and allows per-rule success tracking.
- Keeping the best-so-far patch and accepting only monotone improvements (AutoVerus) prevents oscillation. The Lean repair paper reports zero regressions with this kind of bounded design.

### Gaps
- No opened paper runs a controlled ablation of "all errors at once" vs "first error only," or of "expected vs actual" fields vs plain messages, while measuring iterations or tokens.
- Sage's appendix section on "Syntactic Error De-cascading" was not in the portion of the text that was read, so the first-k=5 detail is from a search snippet only.

---

## Q4: Generate-then-verify vs verify-guided (constrained) decoding, and cost in tokens and calls

### Takeaway
Constraining decoding with a grammar or type system eliminates a large share of failures before the checker ever runs, roughly halving compile errors. Generate-then-verify with localized repair is still needed for semantic and verification errors. On cost, targeted, localized repair beats blind resampling by large factors in calls, but each repair step can be more expensive than a fresh sample.

### Cited Findings
- Type-constrained decoding "reduces compilation errors by more than half" compared with unconstrained generation, and improves functional correctness in synthesis, translation, and repair on HumanEval and MBPP across model families, including open models above 30B. — [Mündler et al.](https://arxiv.org/abs/2504.09246)
- AutoVerus vs a resampling baseline (GPT-4o, combined prompt): to reach 67 of 150 tasks, AutoVerus needs about 22 seconds and 2 LLM calls per task, versus about 458 seconds and 59 calls for the baseline. At 30 seconds per task, AutoVerus proves 81 tasks versus fewer than 40. It averages 8.8 calls per solved task (half need 2 or fewer, a few need more than 40) and about $37 for the whole benchmark. — [AutoVerus](https://arxiv.org/html/2409.13082)
- APOLLO cuts sample complexity from 25,600 to a few hundred for Goedel-Prover-SFT. — [APOLLO](https://arxiv.org/abs/2505.05758)
- Self-Debugging can match or beat baselines that generate more than 10× as many candidate programs. — [Self-Debugging](https://arxiv.org/abs/2304.05128)
- Once repair cost is counted, self-repair gains are "often modest, vary significantly ... and are sometimes not present at all." Gains are marginal at small budgets. — [Olausson et al.](https://arxiv.org/abs/2306.09896)
- In Lean tactic search, the repair model (4B) is heavier than the generator (byt5-small), so each repair costs more than a sample. Repair still helps most when sampling is constrained. — [Fix, Not Just Resample](https://arxiv.org/html/2610.26942)
- DeepSeek-Prover-V1.5 moves from whole-proof single-pass generation to feedback-guided tree search (RMaxTS) with proof-assistant-feedback RL. — [DeepSeek-Prover-V1.5](https://arxiv.org/abs/2408.08152)

### Inferences
- For qed, the BNF-constrained patch decoding layer is the analogue of type-constrained decoding. It should eliminate the "syntax/parse" error class entirely, the class that Lean repair fixes worst (2.0%), so that Lean round trips are spent on semantic invariants. Extending constraints to name resolution (only existing element IDs can be referenced), which is analogous to type constraints, should remove another large class of cheap errors before checking.
- The cost model favors (1) constrained decoding, then (2) deterministic auto-fixes, then (3) one localized LLM repair with structured diagnostics, then (4) a fresh sample or a stronger model. Deep repair chains on a single lineage are the worst value.

### Gaps
- No opened paper compares grammar- or type-constrained decoding against generate-then-verify directly on Lean output.
- Token-level cost figures (as opposed to calls, seconds, or dollars) were not found in the opened texts.
- **NOT OPENED** (seen only in search results; do not cite without opening): Synchromesh (constrained decoding); "Not the Silver Bullet: LLM-enhanced Programming Error Messages are Ineffective in Practice" (arXiv 2409.18661, a human study on error-message enhancement); "Auto-repair without test cases" (arXiv 2510.13575, industrial C/C++ compiler-error repair, 63% pass rate according to the snippet); OProver (arXiv 2605.17283); "Compiler-Guided Adaptive Proof Search" (arXiv 2608.18084); Kimina-Prover; DeepSeek-Prover-V2; Laurel (Dafny assertions); Rango/Cobblestone (Coq).
