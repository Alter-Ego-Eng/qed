# Making LLM–tool interaction cheap

Scope: edit formats and their measured effect, agent-computer interface (ACI) design, compact tool
output and diagnostics, context selection and pruning, token-use measurements of agents, prompt
caching, and language or syntax design for token efficiency. Grammar-constrained decoding and
verifier loops are in `grammar_constrained_decoding.md` and `verifier_feedback_loops.md`, and are
not repeated here.

Provenance: **[full text]**, **[abs]**, **[page]** (documentation or blog) and **[NOT OPENED]** as
in the other notes. Read on 2026-12-08.

## A. Edit formats

1. **Aider: Unified diffs make GPT-4 Turbo 3X less lazy.** Gauthier (aider.chat), about late
   2023, no date on the page. https://aider.chat/docs/unified-diffs.html [page]
   - On 89 Python refactoring tasks, GPT-4 Turbo scored **20% with SEARCH/REPLACE and 61% with
     unified diff**, and lazy placeholder comments fell from 12 tasks to 4.
   - Design rules: use a format the model has seen often (git diff); avoid escaping, JSON
     wrapping and line numbers; edit whole functions or blocks ("high level"); and apply
     leniently. Removing the high-level prompting raised edit errors by 30–50%, and disabling
     flexible patching raised them 9x.

2. **Aider edit formats and polyglot leaderboard.** https://aider.chat/docs/more/edit-formats.html,
   https://aider.chat/docs/leaderboards/ [page]
   - Formats: `whole` ("simplest but slow and costly"), `diff` (SEARCH/REPLACE blocks),
     `diff-fenced`, `udiff`, and an architect/editor split (a strong model plans in prose and an
     editor model emits the edit).
   - The leaderboard runs 225 Exercism exercises in 6 languages and reports **% correct, % of
     replies in a well-formed edit format, and total dollar cost**. Examples: gpt-5 (high) 88.0%,
     91.6% well-formed, $29.08; o3-pro (high) 84.9%, 97.8%, $146.32; DeepSeek-V3.2-Exp 74.2%,
     97.3%, $1.30. Cost spans two orders of magnitude for similar accuracy.

3. **Diff-XYZ: A Benchmark for Evaluating Diff Understanding.** Glukhov, Conti, Bogomolov,
   Golubev, Bezzubov (JetBrains). 2025. https://arxiv.org/abs/2510.12487 [abs]
   - On 1,000 real CommitPackFT edits (apply, anti-apply and generate diff), **search-replace is
     best for larger models**, structured udiff variants are close behind, and small open models
     gain little from any format.

4. **To Diff or Not to Diff? Structure-Aware and Adaptive Output Formats for Efficient LLM-based
   Code Editing.** Cheng et al. Findings of ACL 2026. https://arxiv.org/abs/2604.27296 [abs]
   - Line diffs are "unnatural" for LLMs because of fragile offsets and fragmented hunks. Block or
     function-level rewrites (BlockDiff, FuncDiff), plus a learned choice between diff and full
     code (AdaEdit), **matched full-code accuracy with over 30% less latency and cost** on long
     files.

5. **Look Before You Leap: Pre-Action Verification for LLM Agents.** Althoubi. 2026.
   https://arxiv.org/abs/2609.11957 [abs]
   - In 640 edits over 224 files, **content-anchored formats (search/replace, diff) fail loudly,
     while location-anchored formats fail silently**: line numbers corrupted 99.1% of files after
     a one-line shift, and function-name anchors hit the wrong function 12.7% of the time. An
     anchor-and-verify applier had 1 silent misapplication in 8,320 trials.
   - A static verifier for shell commands caught 95.8% of invalid ones at a 10% false-positive
     rate.

6. **Diffs vs. Whole Files** (Flutter/Dart). Andrejev. 2026. https://arxiv.org/abs/2609.05779
   [abs]
   - For small trained models (100M and 0.5B), whole-file generation beat iterative
     search/replace on every metric. Diffs won only on short, localised edits ("task locality").

7. **Cascaded Code Editing: Large–Small Model Collaboration.** Wang et al. FSE 2026.
   https://arxiv.org/abs/2604.19201 [abs]
   - A large model writes an edit *sketch* and a small model applies it, so the large model emits
     fewer tokens. This is the same split as Aider's architect/editor mode.

## B. Agent-computer interface and loop design

8. **SWE-agent: Agent-Computer Interfaces Enable Automated Software Engineering.** Yang, Jimenez,
   Wettig, Lieret, Yao, Narasimhan, Press. 2024 (NeurIPS 2024 per common citation, not verified on the page). https://arxiv.org/abs/2405.15793
   [full text, first half]
   - ACI ablation on SWE-bench Lite with GPT-4 Turbo (default 18.0% resolved):
     - edit **without the linter guard: 15.0%**; no edit command: 10.3%;
     - iterative search: 12.0%; no search: 15.7% (a summarised search is best);
     - file viewer of 30 lines: 14.3%; **whole file: 12.7%** (100 lines is best);
     - full history instead of only the last 5 observations: 15.0%.
   - Cost was about $1.59–1.67 per instance.
   - Principles: simple actions, compact and efficient actions, feedback that is informative but
     concise, and guardrails against error propagation.

9. **Agentless: Demystifying LLM-based Software Engineering Agents.** Xia, Deng, Dunn, Zhang.
   2024. https://arxiv.org/abs/2407.01489 [abs]
   - A fixed localise, repair, validate pipeline without agent autonomy: **32.0% on SWE-bench
     Lite at $0.70 per issue**, the best of the open-source agents at the time.

10. **Executable Code Actions Elicit Better LLM Agents (CodeAct).** Wang et al. ICML 2024.
    https://arxiv.org/abs/2402.01030 [abs]
    - Over 17 LLMs, actions written as executable code had up to 20% higher success than JSON or
      text tool calls. The action format itself is a design variable.

## C. Where the tokens go

11. **How Do AI Agents Spend Your Money?** Bai, Huang, Wang, Sun, Mihalcea, Brynjolfsson et al.
    2026. https://arxiv.org/abs/2604.22750 [abs]
    - On SWE-bench Verified with 8 models (OpenHands), agentic tasks use **about 1000x more tokens
      than code chat**, and **input tokens dominate cost**. Runs on the same task vary up to
      **30x**. Accuracy peaks at intermediate cost. Models predict their own token use poorly
      (r ≤ 0.39) and underestimate it.

12. **Tokenomics: Quantifying Where Tokens Are Used in Agentic Software Engineering.** Salim,
    Latendresse, Khatoonabadi, Shihab. 2026. https://arxiv.org/abs/2601.14470 [abs]
    - In ChatDev with a GPT-5 reasoning model, **code review and refinement took 59.4% of tokens**,
      and input was 53.9% of them. The cost lies in refinement and verification, not first
      generation.

13. **SWE-Pruner: Self-Adaptive Context Pruning for Coding Agents.** Wang et al. 2026.
    https://arxiv.org/abs/2601.16746 [abs]
    - A goal-conditioned 0.6B "skimmer" that keeps only the relevant lines cut tokens by **23–54%
      on SWE-bench Verified while raising success rates**. A search snippet (not the abstract)
      says read operations take about 76% of Claude Sonnet 4.5's tokens [unverified].

14. **Does Code Cleanliness Affect Coding Agents?** Trivedi, Schmitt. 2026.
    https://arxiv.org/abs/2605.20049 [abs]
    - Over 660 Claude Code trials, cleanliness did not change the pass rate, but cleaner code
      needed **7–8% fewer tokens and 34% fewer file revisits**.

15. **RepoCoder.** Zhang et al. EMNLP 2023. https://arxiv.org/abs/2303.12570 [abs]
    - Iterative retrieve-then-generate beats in-file completion by over 10%. Retrieved context
      helps, but it is a heuristic. qed's typed model graph allows exact slices instead.

## D. Prompt caching

16. **Don't Break the Cache: An Evaluation of Prompt Caching for Long-Horizon Agentic Tasks.**
    Lumer et al. 2026. https://arxiv.org/abs/2601.06007 [abs]
    - Over 500 agent sessions with 10K-token system prompts on three providers: caching **cut API
      cost by 41–80% and time to first token by 13–31%**. Put dynamic content at the end, avoid
      dynamic function definitions, and exclude dynamic tool results. Naive full-context caching
      can *increase* latency.

17. **Anthropic prompt caching documentation.** https://platform.claude.com/docs/en/build-with-claude/prompt-caching
    [page, read 2026-12-08]
    - Cache writes cost 1.25x base input (5-minute TTL) or 2x (1 hour). Reads cost 0.1x (0.05x on
      Opus/Sonnet 5.5, 0.025x on some models). The prefix order is tools → system → messages, and
      **changing a tool definition invalidates everything**. There are up to 4 breakpoints, and a
      minimum of 512–4,096 tokens depending on the model.

## E. Language and syntax design for token efficiency

18. **The Hidden Cost of Readability: How Code Formatting Silently Consumes Your LLM Budget.**
    Pan, Sun, Zhang, Lo, Du. ICSE 2026. https://arxiv.org/abs/2508.13666 [abs]
    - Across 10 LLMs and 4 languages, removing formatting **cut input tokens by 24.5% on average
      with no loss** on fill-in-the-middle tasks. A reversible formatter restores readability for
      humans.

19. **AI Coders Are Among Us: Rethinking Programming Language Grammar Towards Efficient Code
    Generation (SimPy).** Sun, Du, Yang, Li, Lo. ISSTA 2024. https://arxiv.org/abs/2404.16333
    [abs]
    - An "AI-oriented grammar" for Python with the same AST cut token use by 13.5% and 10.4%
      for CodeLlama and GPT-4, and the models "maintain or even improve" task performance with SimPy.

20. **The Best Programming Language for Tokenmaxxing.** Wu, Anderson, Guha. 2026.
    https://arxiv.org/abs/2607.22807 [abs]
    - Across 5 models, controlling for difficulty, token cost varies sharply by language
      (Python, Java, Rust, OCaml) and consistently across models. Agents in unfamiliar languages
      produce many non-compiling attempts and prototype in Python first.

21. **Tokka-Bench.** Gubler. 2026. https://arxiv.org/abs/2610.08794 [abs]
    - Across 7 BPE tokenizers and 20 programming languages, programming-language efficiency has
      *converged* among recent tokenizers. So surface syntax matters more than tokenizer choice.

22. **How Does Naming Affect LLMs on Code Analysis Tasks?** Wang et al. JSEA 2024.
    https://arxiv.org/abs/2307.12488 [abs]
    - Nonsense or misleading names significantly degrade LLM code analysis, so descriptive names
      carry semantics. Do not compress identifiers to save tokens.

## F. Diagnostics formatting

23. **Type-Error Ablation and AI Coding Agents.** Krishnamurthi, Flatt. 2026.
    https://arxiv.org/abs/2606.01522 [abs]
    - In a controlled ablation (Shplait), **more detailed type errors (unification context)
      generally improved agent repair** over a proximate location, a minimal message, or test
      failures only. Type errors helped more than test failures alone. Error messages may need to
      be calibrated differently for agents than for humans.

24. **FeedbackEval.** Dai et al. 2025. https://arxiv.org/abs/2504.06939 [abs] (also cited in
    `verifier_feedback_loops.md`)
    - Mixed feedback repaired best (63.6%), raw compiler feedback least well (49.2%), and gains
      flattened after 2–3 iterations.

25. **Not the Silver Bullet: LLM-enhanced Programming Error Messages are Ineffective in
    Practice.** Santos, Becker. UKICER 2024. https://arxiv.org/abs/2409.18661 [abs]
    - For 106 novice *humans*, GPT-4 explanations beat stock compiler messages in only 1 of 6
      tasks, and expert handwritten messages were best. Human-facing messages should be authored,
      not generated.

## Gaps

- No study ablates "all diagnostics at once" against "first error" for an LLM. This is still open
  (see `verifier_feedback_loops.md`).
- No measured token cost for a CNL or keyword-heavy DSL against a terse syntax was found. Item 19
  is the closest, but in the opposite direction (terser for AI).
- No public benchmark compares edit formats for *model* patches, as opposed to code.

## Implications for qed

1. **The patch grammar is already a content-anchored, high-level edit format, so keep it that
   way.** The evidence favours edits anchored on content or names over line numbers (5: line
   numbers corrupt 99% of files after a shift), and block or function-level rewrites over line
   hunks (1, 4). qed patches address qualified names, which is the safest kind of anchor. They
   should fail *loudly* when the anchor does not resolve, as they already do, and should never
   fall back to positional application. Also verify that the target is of the expected kind,
   since 12.7% of function-name edits in item 5 hit the wrong function.
2. **Offer a whole-element replacement verb.** Small models and wide edits do better with whole
   units (6, 4). A "replace the class X with …" form is cheap for short elements and avoids
   chains of small operations.
3. **Gate every patch before it reaches the model, as the linter guard did.** In SWE-agent, the
   linter guard was worth 3 points (18.0 vs 15.0), and showing the whole file cost 5.3 points (8).
   qed's MCP `apply` should reject unparseable or unresolved patches immediately, with a compact
   message, and should return *element slices* (the target plus typed neighbours), never the
   whole model.
4. **Input tokens dominate, so design for the prefix cache.** Agent cost is mostly input (11,
   12), and caching saves 41–80% (16). Keep the qed MCP tool list and system instructions
   byte-stable across a session (a tool definition change invalidates everything, 17). Put the
   model slice after the stable prefix, and append diagnostics at the end. Do not regenerate tool
   descriptions per call. `qed agent-files` output should be deterministic, which it already is.
5. **Report tokens, not only rounds.** Variance is up to 30x per task (11), so qed benchmarks
   must repeat runs and report the distribution (see `benchmarks_sota_frameworks.md`).
6. **Detailed diagnostics for the agent, short ones for humans.** Agents benefit from fuller type
   or unification context (23), while humans skim. qed's diagnostics should carry structured
   fields (element ID, rule, expected, actual, candidate fixes) in the JSON or MCP channel, with a
   one-line human rendering. Keep one diagnostic per root cause (see `deterministic_repair.md`).
7. **CNL readability versus token cost.** Formatting tokens can be stripped for the LLM without
   loss (18), and terse grammars save 10–14% (19). But naming carries meaning (22). The `.tuml`
   surface should stay readable. If cost matters, an MCP "compact view" (same IR, no indentation
   or blank lines, abbreviated keywords) is a reversible, deterministic projection, like item 18's
   bidirectional formatter. Measure it before adopting it.
8. **Fixed pipelines before agent autonomy.** Agentless (9) reached state-of-the-art cost and
   accuracy with a fixed localise, repair, validate pipeline. `qed change` is such a pipeline,
   so keep the LLM's choices to "which patch", not "which tool next".
