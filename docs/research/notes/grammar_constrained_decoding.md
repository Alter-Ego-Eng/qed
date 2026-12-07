# Grammar-constrained / BNF-constrained LLM decoding and DSL generation (2020–2026)

Status of sources: every URL below was opened during this research (arXiv abstract pages, arXiv HTML full text, or the PDF). Where only the abstract was readable, the note says so. Things NOT opened are listed under Gaps. Venue names come from the arXiv comment fields or the paper's own PDF footer unless marked "(search snippet only)".

## Q1. Which methods exist and what do they measure (syntax error rate, accuracy, latency, token overhead)?

### Takeaway
There are three families. (a) Grammar-in-prompt or in-context methods for API models: Grammar Prompting. (b) Token-mask engines for open-weights models: Outlines (regex/FSM index), llama.cpp GBNF, Guidance/llguidance, SynCode, XGrammar, DOMINO, Park et al. 2025. (c) Incremental-parser rejection and backtracking methods: PICARD, IterGen. On syntax, mask engines get close to 0 syntax errors (SynCode: 0 JSON errors, -96% Python/Go errors). Accuracy gains on DSL tasks are modest (around 1–3 points from the constraint alone), and the larger gains come from showing the model the grammar (Grammar Prompting). Modern engines add near-zero latency and can speed things up (DOMINO 1.7–2.7x throughput, XGrammar up to 100x faster than earlier engines). How well an engine handles tokenization at grammar boundaries matters a lot for accuracy.

### Cited Findings
**Annotated list of primary papers (all opened):**

1. **PICARD: Parsing Incrementally for Constrained Auto-Regressive Decoding from Language Models.** Scholak, Schucher, Bahdanau. EMNLP 2021. https://arxiv.org/abs/2109.05093 (abstract only). An incremental parser rejects invalid tokens during beam search. It turns fine-tuned T5 models with "passable performance" into state-of-the-art on Spider and CoSQL text-to-SQL. The abstract gives no numbers. — [arXiv](https://arxiv.org/abs/2109.05093)
2. **Synchromesh: Reliable code generation from pre-trained language models.** Poesia, Polozov, Le, Tiwari, Soares, Meek, Gulwani. 2022, arXiv (venue not stated on the page; widely known as ICLR 2022, unverified here). Constrained Semantic Decoding (CSD) enforces syntax, scope, typing and contextual rules on GPT-3 and Codex for SQL, Vega-Lite and SMCalFlow. It reports "substantial complementary gains" in accuracy and fewer run-time errors when combined with Target Similarity Tuning. The abstract gives no numbers. — [arXiv](https://arxiv.org/abs/2201.11227)
3. **Grammar Prompting for Domain-Specific Language Generation with Large Language Models.** Wang, Wang, Wang, Cao, Saurous, Kim. NeurIPS 2023 (from the PDF footer). Each few-shot exemplar is paired with a minimal specialized BNF subset of the DSL grammar. The LLM first predicts the grammar G' and then generates a program constrained to G'. Constrained decoding for API-only models is Earley-based and check-and-repair: the model generates freely, the longest valid prefix is found with an Earley parser, the model is asked to continue from valid next terminals, and the loop repeats. — [PDF](https://arxiv.org/pdf/2305.19234)
   - Table 1 (Codex), program and execution accuracy:
     - GeoQuery exec: standard 81.5; standard + full-grammar constrained decoding 81.8; grammar prompting unconstrained 87.5; grammar prompting + grammar and program constraint 88.9.
     - SMCalFlow program accuracy: 46.4, 49.2, 50.8, 52.4 in the same order.
     - Overnight-Blocks exec: 54.7, 54.7, 57.4, 60.9.
     - With an oracle grammar: 95.7 to 96.8 (GeoQuery), 80.0 to 83.6 (SMCalFlow). Predicting the right grammar subset is therefore the bottleneck. — [PDF](https://arxiv.org/pdf/2305.19234)
   - Across base models (Table 3, 100-example subsets), grammar prompting beats standard prompting in most settings: GPT-4 GeoQuery 85 to 98, Codex 83 to 95. The exceptions are SMCalFlow with GPT-3.5 and GeoQuery with PaLM 2-L. — [PDF](https://arxiv.org/pdf/2305.19234)
   - Costs and limits stated by the authors:
     - Constrained decoding required "roughly three times more API calls" than unconstrained decoding.
     - No improvement for DSLs that are frequent in pretraining (regex, SQL).
     - Constraints lowered diversity in molecule generation and sometimes hurt PDDL planning.
     - "Grammar prompting still meaningfully improves upon standard prompting even with simple unconstrained decoding." — [PDF](https://arxiv.org/pdf/2305.19234)
4. **Grammar-Constrained Decoding for Structured NLP Tasks without Finetuning.** Geng, Josifoski, Peyrard, West. EMNLP 2023. It introduces input-dependent grammars. Grammar-constrained LMs "substantially outperform unconstrained LMs or even beat task-specific finetuned models" on information extraction, entity disambiguation and constituency parsing. Abstract only, no numbers read. — [arXiv](https://arxiv.org/abs/2305.13971)
5. **Efficient Guided Generation for Large Language Models (Outlines).** Willard, Louf. 2023, arXiv. It recasts generation as FSM transitions and precomputes an index over the vocabulary for regexes and CFGs. The abstract claims "little overhead" and gives no figures. — [arXiv](https://arxiv.org/abs/2307.09702)
6. **Guiding Language Models of Code with Global Context using Monitors (Monitor-Guided Decoding).** Agrawal, Kanade, Goyal, Lahiri, Rajamani. NeurIPS 2023. See Q3. — [arXiv](https://arxiv.org/abs/2306.10763)
7. **SynCode: LLM Generation with Grammar Augmentation.** Ugare, Suresh, Kang, Misailovic, Singh. arXiv 2024 (v4). Search snippets say TMLR 2025; not confirmed on the opened page. — [arXiv HTML](https://arxiv.org/html/2403.01632)
   - Method: an offline DFA "mask store" per (grammar, tokenizer) pair, built in under 10 minutes, plus an LR(1) parser. Generating the LR parser for the Python grammar takes up to 2 minutes.
   - Python and Go: syntax errors reduced by 96.07%.
   - JSON: 0 syntax errors, against 98 (Llama-2-7B-chat) and 59 (Gemma2-2B) with standard generation. Baselines on Llama-2-7B: llama.cpp 23, guidance 13, Outlines 16, GCD 2.
   - JSON validity: Gemma2-2B rose from 41% to 99–100%.
   - Generation time was comparable to unconstrained, sometimes faster: Spider SQL 5.9 s vs 9.9 s.
   - Spider accuracy improved by 2–4 points (Llama-3.2-3B: 28.6% to 34.9%).
8. **Guiding LLMs The Right Way: Fast, Non-Invasive Constrained Generation (DOMINO).** Beurer-Kellner, Fischer, Vechev. 2024 (search context says ICML 2024; the opened page names no venue). See Q2 for the accuracy numbers. — [arXiv HTML](https://arxiv.org/html/2403.06988)
   - Throughput relative to unconstrained: 1.77x on GSM8K with Mistral, 2.66–2.71x on CoNLL.
   - llama.cpp grammars ran at 0.74–0.86x.
   - Free-form JSON overhead was only 4.21%.
   - Precomputation took 1–5 s per grammar, about 20 s for C.
9. **Grammar-Aligned Decoding (ASAp).** Park, Wang, Berg-Kirkpatrick, Polikarpova, D'Antoni. NeurIPS 2024. See Q2. — [arXiv](https://arxiv.org/abs/2405.21047)
10. **IterGen: Iterative Semantic-aware Structured LLM Generation with Backtracking.** Ugare, Gumaste, Suresh, Singh, Misailovic. ICLR 2025. A grammar-guided library that can move forward and backward by grammar symbols. It is applied to SQL and Vega-Lite accuracy and to reducing privacy leakage. The abstract gives no numbers. — [arXiv](https://arxiv.org/abs/2410.07295)
11. **XGrammar: Flexible and Efficient Structured Generation Engine for LLMs.** Dong, Ruan, Cai, Lai, Xu, Zhao, Chen. MLSys 2025. It reports up to 100x speedup over existing solutions and "near-zero overhead" in end-to-end serving. — [arXiv](https://arxiv.org/abs/2411.15100)
12. **JSONSchemaBench: A Rigorous Benchmark of Structured Outputs for Language Models.** Geng, Cooper, Moskal, Jenkins, Berman, Ranchin, West, Horvitz, Nori. 2025, arXiv. See Q4 for coverage and compliance. — [arXiv HTML](https://arxiv.org/html/2501.10868)
    - Efficiency on GlaiveAI with Llama-3.1-8B (TTFT = time to first token; TPOT = time per output token):

      | Engine | TTFT | TPOT | Grammar compile |
      |---|---|---|---|
      | Guidance | 0.24 s | 6.37 ms | ~0 s |
      | llama.cpp | 0.20 s | 29.98 ms | 0.05 s |
      | Outlines | 3.65 s | 30.33 ms | 3.48 s |
      | Unconstrained LM | 0.10 s | 15.40 ms | n/a |

    - Constrained decoding can be about 50% faster than unconstrained thanks to Guidance's fast-forwarding, where forced tokens are emitted without a model call.
13. **Flexible and Efficient Grammar-Constrained Decoding.** Park, Zhou, D'Antoni. 2025, arXiv. Search snippet says ICML 2025.
    - 17.71x faster offline preprocessing than existing approaches, which "require tens of minutes to preprocess common grammars."
    - The search snippet adds that prior tools had either more than 1 s per token of online masking or more than 30 minutes of preprocessing, while this method needs about 5–32 ms per token.
    - — [arXiv](https://arxiv.org/abs/2502.05111)
14. **CRANE: Reasoning with constrained LLM generation.** Banerjee, Suresh, Ugare, Misailovic, Singh. ICML 2025. See Q2. — [arXiv HTML](https://arxiv.org/html/2502.09061)
15. **Type-Constrained Code Generation with Language Models.** Mündler, He, Wang, Sen, Song, Vechev. 2025. DOI 10.1145/3729274 (a PACMPL DOI, consistent with PLDI 2025, not confirmed on the page). See Q3. — [arXiv](https://arxiv.org/abs/2504.09246)
16. **Let Me Speak Freely? A Study on the Impact of Format Restrictions on Performance of LLMs.** Tam, Wu, Tsai, Lin, Lee, Chen. 2024, arXiv. See Q2 and Q4. — [arXiv HTML](https://arxiv.org/html/2408.02442)
17. **Attention Meets Reachability.** Alpay, Senturk. arXiv 2603.05540, 2026. Seen in search results only, not opened; listed only as a lead. It claims that how the grammar is written (concatenative vs right-recursive) changes the per-token decoding cost even for the same language.

### Inferences
- For qed's EBNF patch DSL, most of the measured syntax benefit comes from the constraint itself. Most of the semantic benefit comes from putting the relevant grammar subset in the prompt (Grammar Prompting): about +6 points exec on GeoQuery, against +0.3 points for the constraint alone.
- Engine choice matters more than "constrained vs not". Naive boundary masking (llama.cpp GBNF, older Guidance) costs accuracy and throughput. Engines with token-alignment handling (DOMINO, llguidance/Guidance with token healing, XGrammar, SynCode) do not.
- Token cost: forced tokens can be skipped with fast-forwarding, so a verbose, keyword-heavy DSL is cheap under constrained decoding on self-hosted models. It is not cheap on hosted APIs, where output tokens are billed. A terse grammar with few redundant keywords is therefore preferable for hosted models.

### Gaps
- Llama.cpp GBNF, Guidance and llguidance have no dedicated peer-reviewed papers. They were assessed only as baselines inside other papers. Their docs and repos were not opened.
- No numeric results were read for PICARD, Synchromesh, Geng et al. 2023, IterGen or MGD, because only the abstracts were opened.
- The "Lost in Space" token-optimization paper the requester may have in mind was not found. No study was found that measures token cost of DSL surface syntax directly.

## Q2. Evidence that constraining decoding can hurt semantic quality (distribution distortion), and mitigations

### Takeaway
Yes, there are three distinct mechanisms. (1) Tokenization misalignment at grammar-terminal boundaries forces high-perplexity tokens. DOMINO shows GSM8K falling from 41.5% to 30.8%; this is fixed by subword-aware masking. (2) Even with perfect masking, greedy per-token masking distorts the conditional distribution. ASAp gives a provable fix at sampling cost. (3) Constraining away the reasoning space hurts reasoning, both in theory (TC⁰ expressivity) and empirically (JSON-mode collapses). The fix is to allow unconstrained "thinking" and constrain only the answer (CRANE), or to put reasoning fields first.

### Cited Findings
- **Token misalignment (DOMINO):**
  - Naive constraining drops Mistral-7B GSM8K from 41.5% to 30.8%; DOMINO gets 41.8%. — [Beurer-Kellner et al.](https://arxiv.org/html/2403.06988)
  - Llama-2-13B GSM8K: guidance 15.2%, llama.cpp 23.7%, unconstrained and DOMINO both 26.2%. — [Beurer-Kellner et al.](https://arxiv.org/html/2403.06988)
  - CoNLL with Mistral: guidance 9.8%, llama.cpp 11.7%, DOMINO 21% (equal to unconstrained). — [Beurer-Kellner et al.](https://arxiv.org/html/2403.06988)
  - Cause: "bridge tokens" span grammar terminals (for example whitespace plus a quote). Template-forced outputs had perplexity of 24.5–26.75, against 4.17 unconstrained. — [Beurer-Kellner et al.](https://arxiv.org/html/2403.06988)
  - Restricting lookahead (k=0 or 1) gives catastrophic accuracy, 0.0–0.31. — [Beurer-Kellner et al.](https://arxiv.org/html/2403.06988)
- **Distribution distortion (Grammar-Aligned Decoding):**
  - GCD "can distort the LLM's distribution", producing grammatical outputs whose likelihoods are not proportional to the LLM's conditional distribution, which lowers quality. — [Park et al. 2024](https://arxiv.org/abs/2405.21047)
  - ASAp uses prior samples to overapproximate the expected future grammaticality of prefixes. It provably converges to the LLM distribution conditioned on the grammar, and gave higher-likelihood outputs on code generation and structured NLP. — [Park et al. 2024](https://arxiv.org/abs/2405.21047)
- **Reasoning expressivity (CRANE):**
  - A very restrictive output grammar limits a constant-layer, log-precision transformer to TC⁰. Augmenting the grammar to R·G (free reasoning then a constrained answer) preserves expressivity. — [Banerjee et al.](https://arxiv.org/html/2502.09061)
  - CRANE switches into constrained mode between `<<` and `>>` delimiters.
  - GSM-Symbolic with Qwen2.5-Math-7B: CRANE 38%, unconstrained CoT 29%, constrained 29%. QwQ-32B: 46 / 43 / 38. — [Banerjee et al.](https://arxiv.org/html/2502.09061)
  - FOLIO with Llama-3.1-8B: CRANE 46.3%, constrained 39.4%, unconstrained 32.0%. — [Banerjee et al.](https://arxiv.org/html/2502.09061)
- **Format restriction (Let Me Speak Freely):**
  - GPT-3.5-Turbo Last Letter: free-form 56.7%, JSON via instructions 25.2%, JSON-mode 1.78%. — [Tam et al.](https://arxiv.org/html/2408.02442)
  - Part of the cause is key order: 100% of GPT-3.5 JSON-mode responses put "answer" before "reason". — [Tam et al.](https://arxiv.org/html/2408.02442)
  - Classification tasks can benefit from constraints. — [Tam et al.](https://arxiv.org/html/2408.02442)
- **Contrasting evidence:** under the JSONSchemaBench protocol, every constrained engine matched or beat LM-only on reasoning tasks. — [Geng et al. 2025](https://arxiv.org/html/2501.10868)
  - LM-only vs Guidance: GSM8K 80.1% vs 83.8%; Last Letters 50.7% vs 54.0%; Shuffle Objects 52.6% vs 55.9%.
  - XGrammar GSM8K was 83.7%.
  - The authors credit token healing in part.
  - This suggests that the large drops in Tam et al. are largely about engine and prompt design, not inherent to constraining.
- **Diversity:** Grammar Prompting found constraints lowered sample diversity in molecule generation, and constraints that prune objects sometimes hurt PDDL planning. — [Wang et al.](https://arxiv.org/pdf/2305.19234)

### Inferences
- Design mitigations for qed:
  - Use an engine with subword-aware masking or token healing (llguidance, XGrammar, SynCode, DOMINO-style), not naive boundary masking.
  - Allow a free-text rationale region (CRANE's R·G pattern) before the constrained patch, or a comment production in the grammar.
  - Order fields so that reasoning precedes commitments.
  - Prefer grammars whose terminals tokenize naturally, using common keywords and conventional whitespace.
  - Where diversity matters, consider sample-then-validate (ASAp or rejection) instead of greedy masking.

### Gaps
- No ASAp numbers were read (abstract only). Its sampling overhead is not quantified here.
- No study was found that measures distortion specifically on a low-resource custom DSL that is absent from pretraining.

## Q3. Vocabulary-aware or context-sensitive constraints (in-scope identifiers, types) vs pure CFG

### Takeaway
Context-sensitive constraints add measurable value beyond CFGs.
- Type-constrained decoding more than halves compilation errors and raises functional correctness.
- Monitor-guided decoding with static analysis lets a 1.1B model beat text-davinci-003 on compilation rate and identifier match.
- Grammar Prompting's program-specific grammar (which narrows allowed functions and identifiers) adds further gains over full-CFG constraints, and an oracle grammar reaches about 96%.

### Cited Findings
- **Type-constrained decoding:** prefix automata plus type-inhabitation search, for TypeScript per the paper.
  - It "reduces compilation errors by more than half and significantly increases functional correctness" on HumanEval and MBPP, for synthesis, translation and repair.
  - It was tested across model families, including open models over 30B.
  - Only the abstract was read; the HTML full text returned 404.
  - — [Mündler et al. 2025](https://arxiv.org/abs/2504.09246)
- **Monitor-guided decoding:**
  - A static-analysis monitor restricts identifiers to type-consistent dereferences.
  - It consistently improves compilation rate and ground-truth agreement on PragmaticCode (Java).
  - SantaCoder-1.1B with MGD beats text-davinci-003 on compilation rate and next-identifier match.
  - — [Agrawal et al. NeurIPS 2023](https://arxiv.org/abs/2306.10763)
- **Synchromesh CSD:** enforces syntax, scope, typing and contextual logic, with gains in accuracy and fewer run-time errors across SQL, Vega-Lite and SMCalFlow. — [Poesia et al.](https://arxiv.org/abs/2201.11227)
- **Grammar Prompting:**
  - SMCalFlow program accuracy:
    - Constraining to the full DSL grammar: 49.2%.
    - Grammar prompting with a specialized grammar G' plus program constraint: 52.4%.
    - Oracle G': 83.6%.
  - Without constraints, LLMs "were often able to guess functions that did not exist but were nonetheless sensible". This is exactly the hallucinated-identifier failure that vocabulary constraints remove.
  - — [Wang et al.](https://arxiv.org/pdf/2305.19234)
- **Input-dependent grammars:** grammar productions built per input (for example, the allowed entity set). These beat unconstrained LMs and sometimes fine-tuned models. — [Geng et al. 2023](https://arxiv.org/abs/2305.13971)
- **IterGen:** backtracking at the grammar-symbol level for semantic checks that a CFG cannot express (SQL and Vega-Lite accuracy, privacy leakage). — [Ugare et al.](https://arxiv.org/abs/2410.07295)

### Inferences
- For qed, the patch grammar should be specialized per request: inject the model's current element IDs, class names and state names as terminal alternatives (an input-dependent grammar). This prevents dangling references, which is the most common class of semantic error.
- Deeper invariants (types, state-machine soundness) are better left to the Lean gate plus a repair loop, or to IterGen-style backtracking, than to the token mask.

### Gaps
- Exact type-constrained numbers were not read (HTML 404). The 2025 TypeScript paper's per-task percentages and runtime overhead are unknown here.
- No paper was found that applies identifier-scope constraints to UML or model-patch DSLs specifically.

## Q4. Usable with hosted API models? Grammar-in-prompt vs enforced decoding

### Takeaway
Token-level grammar enforcement needs logit access, so open-weights models.
- Hosted APIs offer narrower options:
  - JSON-schema structured outputs (OpenAI, Gemini), which support only a conservative subset of JSON Schema.
  - Since GPT-5, OpenAI also offers Lark/regex CFG-constrained custom tools via LLGuidance.
  - For other API models, use Grammar-Prompting-style check-and-repair with an external parser, at about 3x API calls.
- Comparative evidence: prompt-only compliance is lowest. Schema-enforced decoding on hosted APIs gives near-100% compliance but low schema coverage. Grammar in the prompt improves semantics even without enforcement.

### Cited Findings
- **JSONSchemaBench coverage and compliance:**
  - Hosted APIs have the lowest coverage but the highest compliance.
    - OpenAI declared coverage: 0.30 on GitHub-Easy, 0.09 on GitHub-Hard, 0.06 on JSONSchemaStore.
    - OpenAI compliance: 0.97–1.00.
    - Gemini coverage on GitHub-Easy: 0.08.
    - OpenAI theoretical coverage is 0.00 on GitHub-Hard and JSONSchemaStore.
  - Open-source engines (with Llama-3.2-1B):
    - Guidance: 0.86 empirical coverage on GitHub-Easy.
    - Outlines on GitHub-Hard: 0.03 empirical coverage, 0.06 compliance.
  - LM-only (prompting, no enforcement) compliance: 0.65 on GitHub-Easy, 0.13 on GitHub-Hard. Llama-3.1 was fine-tuned for schema following, which favours the baseline.
  - — [Geng et al. 2025](https://arxiv.org/html/2501.10868)
- **GSM8K with GPT-4o-mini:** free-form 94.57; format instructions in the prompt 87.17; JSON-mode 86.95; JSON-schema Structured Outputs API 91.71. Enforced schema decoding beat instruction-only formatting on the same hosted model. — [Tam et al.](https://arxiv.org/html/2408.02442)
- **API-only constrained decoding (Grammar Prompting):**
  - Logit masking would need one API call per token, so they use generate, Earley-parse the longest valid prefix, then correct and continue.
  - It costs "roughly three times more API calls", and the authors note `logit_bias` as a possible mechanism.
  - Grammar in the prompt improved accuracy even with unconstrained decoding. On Codex GeoQuery: 81.5 standard, 81.8 with full-grammar constraint, 87.5 with grammar prompting unconstrained.
  - — [Wang et al. NeurIPS 2023](https://arxiv.org/pdf/2305.19234)
- **OpenAI GPT-5 custom tools with CFG constraints:**
  - Lark and Regex syntaxes, with constrained sampling by LLGuidance.
  - Unsupported: lookarounds, lazy quantifiers, terminal priorities, templates, `%declare`, `%import` (except common).
  - Complex grammars may be rejected.
  - Advice: bound terminals, avoid a global `%ignore`, put free text in one bounded terminal.
  - Caveat: a grammar-valid output can still be "semantically wrong, overly long, or repetitive".
  - — [OpenAI Cookbook](https://developers.openai.com/cookbook/examples/gpt-5/gpt-5_new_params_and_tools)
  - A community thread questions whether outputs always conform (for example, truncation gives an incomplete status). This is unverified. — [OpenAI forum](https://community.openai.com/t/gpt-5-custom-lark-tool-outputs-are-not-guaranteed-to-conform-to-the-cfg/1337673?page=2) (search result, not opened)

### Inferences
- For qed with a hosted model, the practical options are:
  - (a) If the provider supports CFG (OpenAI Lark), express the patch EBNF as a Lark grammar within the supported subset.
  - (b) Encode patches as JSON-schema structured outputs (a JSON AST of patch operations) within the conservative schema subset. Avoid deep recursion and complex combinators, which hosted APIs do not cover.
  - (c) Otherwise, use grammar-in-prompt plus local parse, then repair with structured diagnostics.
- Option (c) aligns with qed's Lean-diagnostic loop. Grammar Prompting's evidence suggests that including a request-specific grammar subset in the prompt is the highest-value step whatever the enforcement method.
- Keep a self-hosted open-weights path (XGrammar or llguidance with vLLM or SGLang) if full EBNF enforcement and fast-forwarding (token savings) matter.

### Gaps
- The Anthropic and Gemini structured-output docs were not opened. Whether Claude supports CFG or JSON-schema constrained decoding was not verified in this research.
- No peer-reviewed head-to-head was found of "full EBNF in prompt + parse/repair loop" vs "enforced CFG decoding" on the same hosted model for a custom DSL. JSONSchemaBench and Tam et al. cover JSON only.
- The OpenAI CFG feature has no published compliance or accuracy measurements; the forum claims are unverified.
