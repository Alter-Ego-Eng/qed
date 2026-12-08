# Deterministic automatic repair before and alongside LLMs

Scope: compiler and linter fix-its, error-correcting parsers and syntax repair, rule- and
template-based program repair, hybrid "fix first, then LLM" pipelines and their cost, spelling
correction of identifiers, and de-duplicating cascading errors. Iterative LLM–verifier loops
themselves are in `verifier_feedback_loops.md`.

Provenance: **[full text]**, **[abs]**, **[page]** and **[NOT OPENED]** as in the other notes;
**[full text, local copy]** means read from the user's git-ignored copy under `downloads/` (see
`../library.md`), on 2026-12-08. Items 24 onward were added from the local copies.
Read on 2026-12-08.

## A. Fix-its in production toolchains (design rules)

1. **Clang Internals Manual: fix-it hints.** https://clang.llvm.org/docs/InternalsManual.html [page]
   - Fix-its are for cases "where the fix is obvious". They "should only be used when it's very
     likely they match the user's intent". For errors, Clang **"must recover from errors as if the
     fix-it had been applied"**, so later diagnostics assume the fix. A fix-it on a warning must
     not change the meaning of the code. Uncertain fixes go on a *note* and are not auto-applied.
     `-Xclang -fixit` applies them.

2. **rustc `Applicability`** (used by rustfix and `cargo fix`).
   https://doc.rust-lang.org/stable/nightly-rustc/rustc_errors/enum.Applicability.html [page]
   - `MachineApplicable`: "definitely what the user intended, or maintains the exact meaning … should be
     automatically applied". `MaybeIncorrect`: valid code but uncertain intent. `HasPlaceholders`:
     not valid until the user fills it in. `Unspecified`. Tools auto-apply only `MachineApplicable`.

3. **rustc `find_best_match_for_name`.**
   https://doc.rust-lang.org/stable/nightly-rustc/rustc_span/edit_distance/fn.find_best_match_for_name.html
   [page]
   - "Did you mean" candidates within an edit-distance limit that "defaults to one-third of the
     given word", compared case-insensitively.

4. **Python 3.10 "What's New": better error messages.** https://docs.python.org/3/whatsnew/3.10.html
   [page]
   - `NameError` and `AttributeError` print "Did you mean: …?" from similar names in scope.
     `SyntaxError` points at the *unclosed bracket* instead of EOF, and gives specific messages
     such as "expected ':'".

5. **ESLint custom rules: fixes versus suggestions.** https://eslint.org/docs/latest/extend/custom-rules
   [page]
   - An autofix must not change runtime behaviour. Uncertain changes are *suggestions*, applied
     one at a time. Fixes run in multiple passes, "up to 10 times, or until no more fixable
     problems are found".

## B. Syntax repair and error-correcting parsing

6. **A Minimum Distance Error-Correcting Parser for Context-Free Languages.** Aho, Peterson. SIAM
   J. Comput. 1(4), 1972, doi:10.1137/0201022. [full text, local copy]
   - Three error kinds: replacing, inserting or deleting one symbol. The algorithm (an
     Earley-style parser over a grammar extended with error productions) parses **any** input to
     completion with the **fewest possible errors**, in O(n³) time on a random-access machine.
     The authors themselves judged it "probably excessive for most compiler applications" and
     proposed it as the yardstick for other recovery methods. For qed's short patches (tens to
     hundreds of tokens) n³ is not prohibitive. Its complexity and later bounds are confirmed in Kociumaka and
     Saha, **Language Edit Distance & Scored Parsing** (https://arxiv.org/abs/1411.7315 [abs]) and
     Rajasekaran and Nicolae (https://arxiv.org/abs/1406.3405 [abs]).

24. **A Practical Method for LR and LL Syntactic Error Diagnosis and Recovery.** Burke, Fisher
    (IBM Watson). ACM TOPLAS 9(2), 1987. [full text, local copy]
    - Three phases. **Simple recovery**: try every single-token repair (insert, delete, substitute,
      merge two tokens, or a misspelling of a keyword) at the error token and at the few tokens
      before it, which are kept by **parse action deferral** so a late-detected error can still be
      repaired where it was made. Each candidate is accepted only if the parse then **advances a
      fixed number of tokens** (MIN_ADVANCE) beyond the error. **Scope recovery**: insert closing
      sequences for open nested constructs. **Secondary recovery**: discard text around the error.
    - Fixed preference order among successful candidates: merge, misspelling, insertion,
      deletion, substitution (insertion is usually better than deletion). No overhead on correct
      input; the method "seldom issues spurious error messages". Tuned on erroneous Pascal and
      Ada programs; no numeric evaluation in the paper.
    - For qed: this is directly implementable in the hand-written, non-backtracking LL parser:
      a bounded set of single-token repairs, validated by "parses k tokens further", with a
      fixed tie-break order, which keeps the result deterministic.

7. **Seq2Parse: Neurosymbolic Parse Error Repair.** Sakkas, Endres, Guo, Weimer, Jhala. OOPSLA
   2022, doi:10.1145/3563330. https://gsakkas.github.io/assets/seq2parse_ooplsa_2022.pdf
   [full text, abstract and intro]
   - Symbolic error-correcting parsers "are overwhelmed by the many error-correction rules". A
     neural classifier picks the few relevant rules, and the EC parser then synthesises the
     repair. On 1.1M Python programs it **parsed 94% within 2.1 s and matched the exact user fix
     in 1 of 3 cases**. Humans rated its repairs nearly as good as human ones.

8. **Syntax Repair as Language Intersection.** Considine. 2025. https://arxiv.org/abs/2507.11873
   [abs]
   - Bounded syntax repair is the intersection of the CFG with a Levenshtein automaton (a
     Bar-Hillel construction). This gives *all and only* the repairs within edit radius k, which
     can be enumerated incrementally and then ranked. As a grammar-constrained search space, it
     substantially improved repair accuracy on Python.

9. **Neurosymbolic Repair for Low-Code Formula Languages (LaMirage).** Bavishi, Joshi, Cambronero,
   Fariha, Gulwani, Le et al. 2022. https://arxiv.org/abs/2207.11765 [abs]
   - "Last-mile repair": from a grammar plus domain constraints, generate a repair engine.
     Symbolic search *generates* candidates and a neural model *localises and ranks* them. It
     beat neural-only and symbolic-only baselines on 400 Excel and PowerFx formulas.

10. **Repair Is Nearly Generation: Multilingual Program Repair with LLMs (RING).** Joshi,
    Cambronero, Gulwani, Le, Radicek, Verbruggen. AAAI 2023. https://arxiv.org/abs/2208.11640 [abs]
    - LLM repair as localise, transform, rank across 6 languages. It beat language-specific
      engines in 3 of them. The point of contrast: RING needs no per-language engineering, while
      symbolic repair needs it but is cheap at run time.

## C. Template- and rule-based program repair

11. **Automatic Patch Generation Learned from Human-Written Patches (PAR).** Kim, Nam, Song, Kim.
    ICSE 2013. https://www.cse.ust.hk/~hunkim/papers/kim-icse2013.pdf [full text, local copy]
    - The authors inspected more than 60,000 human-written patches (Eclipse JDT) and wrote **10
      fix templates** (for example Null Pointer Checker, Parameter Replacer, Method Replacer,
      Expression Replacer, Expression Adder, Range Checker, Collection Size Checker, Class Cast
      Checker). Each template has three steps: **AST analysis** (collect candidate elements),
      **context check** (the template applies only if, say, the fault location holds an object
      reference) and **program editing** (a fixed edit script). Writing them was a one-time cost,
      and templates from Eclipse fixed bugs in other programs.
    - It fixed 27 of 119 bugs against GenProg's 16. A user study with 89 students and 164
      developers rated PAR patches as more acceptable.
      For a critique of the evaluation and of "acceptability", see Monperrus 2014,
      https://arxiv.org/abs/1408.2103 [abs].

12. **TBar: Revisiting Template-based Automated Program Repair.** Liu, Koyuncu, Kim, Bissyandé.
    ISSTA 2019. https://arxiv.org/abs/1903.08409 [abs]
    - A catalogue of fix patterns, applied systematically. On Defects4J it **correctly fixed 74
      bugs (101 plausible) with perfect fault localisation, and 43 in a realistic pipeline**, the
      best of any technique at the time. Fault localisation, not the templates, is the
      bottleneck.

13. **Getafix: Learning to Fix Bugs Automatically.** Bader, Scott, Pradel, Chandra (Facebook).
    2019 (OOPSLA 2019 per common citation, not verified on the page). https://arxiv.org/abs/1902.06111 [abs]
    - Hierarchical clustering of past fixes into general-to-specific patterns, ranked by context.
      The top suggestion equals the human fix **12–91% of the time depending on the bug class**,
      and the top 5 contain fixes for 526 of 1,268 bugs. It is deployed at Facebook and is fast
      enough to run alongside static analysis.

14. **DeepDelta: Learning to Repair Compilation Errors.** Mesbah, Rice, Johnston, Glorioso,
    Aftandilian (Google). ESEC/FSE 2019. https://people.ece.ubc.ca/amesbah/resources/papers/deepdelta-fse19.pdf
    [full text, first sections]
    - About 20% of 4.8M builds failed. **51% of all compiler diagnostics were `cant.resolve`
      (unknown symbol)**, which accounted for 47% of the active time spent fixing builds;
      `cant.apply.symbol` added 8% of diagnostics and 11% of the cost. "The repairs for any
      particular error class typically follow a pattern and are highly mechanical." It
      generated the correct fix for 50% of unseen errors in these two classes, with the correct
      fix in the top 3 86% of the time.

15. **Graph-based, Self-Supervised Program Repair from Diagnostic Feedback (DrRepair).** Yasunaga,
    Liang. ICML 2020. https://arxiv.org/abs/2005.10636 [abs]
    - Links symbols in the diagnostic to symbols in the code (a program–feedback graph). 68.2% full
      repair on DeepFix.

16. **MACER: A Modular Framework for Accelerated Compilation Error Repair.** Chhatbar, Ahmed, Kar.
    AIED 2020. https://arxiv.org/abs/2005.14015 [abs]
    - Splits repair into *identifying the repair class* (cheap classifiers) and *applying the
      repair* (templates), instead of black-box seq2seq. It is much faster to train and to run.

## D. Hybrid pipelines and the cost of LLM repair

17. **Keep the Conversation Going: Fixing 162 out of 337 bugs for $0.42 each using ChatGPT
    (ChatRepair).** Xia, Zhang. ISSTA 2024. https://arxiv.org/abs/2304.00385 [abs]
    - Conversational repair with test-failure feedback cost **$0.42 per fixed bug** on Defects4J.

18. **Hybrid Automated Program Repair by Combining LLMs and Program Analysis (GiantRepair).** Li,
    Jiang, Sun, Zhang. 2024. https://arxiv.org/abs/2406.00992 [abs]
    - LLM patches become *skeletons*, which program analysis instantiates. This fixed 27.8% (v1.2)
      and 23.4% (v2.0) more Defects4J bugs than the raw LLM patches.

19. **Frustrated with Code Quality Issues? LLMs can Help! (CORE).** Wadhwa et al. (Microsoft).
    2023. https://arxiv.org/abs/2309.12938 [abs]
    - A proposer LLM and a ranker LLM, with the static checker as gate. 76.8% of Java files fixed,
      against 78.3% for a specialised repair tool (Sorald), "with significantly much less
      engineering effort". The ranker cut false positives by 25.8%. The trade-off is engineering
      effort for rules versus per-call cost for the LLM.

20. **CodeCureAgent.** Joos, Bouzenia, Pradel. 2025. https://arxiv.org/abs/2509.11787 [abs]
    - An agent for SonarQube warnings: 96.8% plausible and 86.3% correct (manual check) on 1,000
      warnings, at **about $0.029 and 4 minutes per warning**, outperforming the baselines by
      29–34 points.

21. **Auto-repair without test cases: How LLMs fix compilation errors in large industrial embedded
    code.** Fu, Eldh, Wiklund, Ermedahl, Haller, Artho. DSD 2025. https://arxiv.org/abs/2510.13575
    [abs]
    - In industrial embedded CI with more than 40,000 commits, LLMs resolved **up to 63% of
      compilation errors**, 83% of the successful fixes were judged reasonable, and most took
      under 8 minutes against hours by hand.

## E. Error messages and cascades

22. **Compiler Error Messages Considered Unhelpful: The Landscape of Text-Based Programming
    Error Message Research.** Becker et al. ITiCSE Working Group Reports 2019,
    doi:10.1145/3344429.3372508. [full text, local copy]
    - A survey of more than 300 references (bibliography published). It consolidates the
      design guidelines from 1976 to 2018 into ten: increase readability, reduce cognitive load,
      provide context, use a positive tone, show examples, show solutions or hints, allow dynamic
      interaction, provide scaffolding, use logical argumentation, report errors at the right
      time. Barik's (2018) guidelines add "distinguish fixes from explanations" and "present
      causes to symptoms as a coherent narrative". Cognitive-load work gives three rules: put
      the information next to the offending code, do not repeat information, use several
      modalities.

23. **Cascading errors.** Primary data now exist; see items 25 and 26. Clang's rule (item 1),
    that recovery proceeds *as if the fix-it had been applied*, remains the standard engineering
    answer: suppress follow-on errors by assuming the obvious fix.

25. **Fix the First, Ignore the Rest: Dealing with Multiple Compiler Error Messages.** Becker,
    Murray, Tao, Song, McCartney, Sanders. SIGCSE 2018. [full text, local copy]
    - Over **21,511,098 javac error messages** (Blackbox, BlueJ users): only **28.5% were first
      messages**; the average failed compile produced **3.50 messages, 2.50 of them subsequent**.
      The ranking of the most frequent errors differs markedly when only first messages are
      counted (for example "missing return statement" is 5.6 times likelier as a first message).
    - Taxonomy: subsequent messages are **cascading** (spurious, caused by an earlier error, "no
      additional useful information") or **genuine**; genuine ones are "someday first" or
      **buried** (fixed or abandoned before reaching the top). The paper cannot separate them
      automatically. Survey of 73 students: 64% found multiple messages confusing; only 22% fix
      the first message first.

26. **A Detector for Non-Literal Java Errors.** Dy, Rodrigo. Koli Calling 2010. [full text, local
    copy] With **Helping the Compiler Help You**, Dy, Ateneo MSc defence slides 2011/2012 (the
    local file is a 46-slide LibreOffice presentation, not the thesis).
    - Non-literal errors: the message does not name the real mistake. Top novice errors in their
      logs: unknown variable 18.9%, ';' expected 11.7%, bracket expected 9.6%, unknown method
      9.4%, incompatible types 7.7%. The detector, trained on one school year and tested on
      another, identified the real error with accuracy 86% for "cannot find symbol", 87% for
      incompatible types, 100% (of 80) for bracket-expected, but 44% for some bracket and ';'
      cases. The slides list "errors tend to cascade" and "filter out cascading errors" as open
      problems.

27. **Programmers' Build Errors: A Case Study (at Google).** Seo, Sadowski, Elbaum, Aftandilian,
    Bowdidge. ICSE 2014. [full text, local copy]
    - 26.6 million builds over nine months. Median build failure ratio per developer: **38.4% for
      C++, 28.5% for Java**. For Java the top five error kinds are about 80% of errors, and
      `cant.resolve` (unknown symbol) alone is **43.25%**; most error kinds are dependency
      related. The authors estimate about 3/4 of `cant.resolve` errors are typos. Cost per error
      kind = frequency × median resolution time.
    - This is the source of the unknown-symbol dominance that DeepDelta (14) built on.

28. **Debugging Without Error Messages: How LLM Prompting Strategy Affects Programming Error
    Explanation Effectiveness.** Salmon, Hammer, Santos, Becker. arXiv 2501.05706, 2025.
    [full text, local copy]
    - GPT-3.5 given only the faulty source, without the compiler message: 70.8% of explanations
      useful and 45.0% explained and fixed the error perfectly at baseline; one-shot and
      fine-tuning did not change effectiveness significantly (p = 0.53) but fine-tuning removed
      extraneous text (100% on topic). In 25% of the sampled cases the error was a misspelt
      identifier.
    - For qed: the message is not the only signal; a precise, structured location plus the
      source suffices for an LLM, so qed's diagnostics can be terse.

## Gaps

- **No paper was found that measures the LLM calls or tokens saved by running deterministic fixes
  first.** Pipelines that do this exist (search hits included a Datalog generator with "best
  effort repair, then fallback" and ChatUniTest's rule-then-LLM repair), but they were not opened
  and report no savings. This is a gap qed can fill (see the paper notes).
- No evaluation of "did you mean" suggestions (edit distance) on fix rate was found. The evidence
  is indirect: unknown symbols are about half of all compiler errors at Google (14, 27), and a
  quarter of novice errors in item 28 were misspelt names.
- Cascades are measured only for javac and novices (25): 2.5 subsequent messages per failed
  compile, but no split between cascading and genuine ones. Nobody measured how many messages an
  LLM agent needs; qed can (report first-per-root-cause versus all).

## Implications for qed

1. **Adopt rustc's applicability levels for gate and parser fixes.** Every qed diagnostic that has
   a fix should carry `machine-applicable` (auto-apply without asking the LLM), `maybe-incorrect`
   (offer it to the LLM or human as a candidate), or `has-placeholders`. Only machine-applicable
   fixes are applied by `qed change` before the next LLM round, and the CHANGELOG and session
   record which ones were applied. This follows clang (1), rustc (2) and ESLint (5), and it keeps
   determinism.
2. **Unknown names first.** Unknown-symbol errors are 51% of compiler diagnostics and 47% of fix
   time at Google (14). qed's LSP already has an edit-distance "nearest name of the right kind"
   quick fix. Make it *kind-aware and scoped* (states of this machine, attributes of this class)
   and use rustc's threshold (a third of the length, case-insensitive, item 3). Seo et al. (27)
   estimate that about 3/4 of unknown-symbol errors are typos, so this one fix covers a large
   share. Mark it
   machine-applicable only when there is exactly one candidate within the threshold. Otherwise
   list all candidates in the diagnostic so the LLM chooses without another round.
3. **Syntax repair by the grammar, before the LLM.** qed's grammar is small, deterministic and LL.
   Bounded repair (edit radius 1–2 over tokens, Considine-style intersection, item 8, or plain
   Aho–Peterson for short patches, item 6) can enumerate *all* repairs. The practical design is
   Burke–Fisher (24): try single-token repairs at and just before the error token, accept one
   only if the parse then advances k tokens, break ties by a fixed order (merge, misspelling,
   insertion, deletion, substitution); then close open scopes; only then discard text. If there is exactly one, apply it.
   If there are several, return them as candidates. Seq2Parse (7) shows that pruning the
   correction rules matters. In qed the keyword set is small, so exhaustive search within radius
   1 is likely cheap enough. This should be measured.
4. **Template repairs for gate rules.** Many Lean gate failures map to mechanical fixes: add the
   missing final state, add a missing transition target, add an `else` branch, widen a bounded
   size, add a missing association end. Encode them as fix templates per rule (PAR, TBar,
   Getafix, MACER: classify, then apply), each with PAR's three steps (11): collect candidates,
   check the context that makes the template valid, apply a fixed edit script. PAR needed only 10
   templates mined from 60,000 patches; qed's gate rules are a closed list, so the templates can
   be written once per rule. Where the rule localises the error exactly, qed avoids TBar's
   bottleneck, which was fault localisation (12).
5. **One root cause, one diagnostic.** Following Clang (1), after a machine-applicable fix is
   assumed, re-run the check and suppress diagnostics that disappear. Group the rest by root
   element ("3 errors caused by unknown state `Shiped`"). This shortens the LLM's input (see
   `llm_tool_efficiency.md`) without hiding independent errors. Becker et al. (25) found only
   28.5% of javac messages were first messages; but "first only" would also bury genuine
   errors, so group by root cause rather than truncating. Follow Barik (22): keep the fix
   separate from the explanation.
6. **Measure the savings, since nobody has.** In the benchmark (see
   `benchmarks_sota_frameworks.md`), run each task with and without the deterministic pre-fixer
   and report LLM rounds, input and output tokens, and the share of errors fixed without an LLM
   call. The reference costs per LLM fix are $0.03 per static warning (20) and $0.42 per bug (17).
   This is a paper-worthy result; add it to `docs/paper/notes.md`.
7. **Symbolic generation with LLM ranking where ambiguity remains.** LaMirage (9) and GiantRepair
   (18) show the best split: symbolic search yields *valid* candidates and a model ranks or
   instantiates them. For qed, the LLM's job in a repair round can be reduced to choosing among
   enumerated, gate-checked candidates, which needs a far smaller output than writing a patch.
