# Model differencing and how to show it

Scope: how to compute model and code differences (structural and semantic diff, rename and move
detection, lifting low-level changes to edit operations), and how to present them for review
(merged coloured diagram, side by side, animation, prose, ordering, overview then detail, terminal
diagrams). This complements `llm_mde_and_cnl.md`, which does not cover differencing.

Provenance: **[full text]** means the PDF or HTML body was read; **[abs]** means only the abstract
(arXiv API or landing page) was read; **[page]** means a documentation page; **[NOT OPENED]**
means seen only in search results; **[full text, local copy]** means read from the user's
git-ignored copy under `downloads/` (see `../library.md`). Searched and read on 2026-12-08;
local copies read the same day. Items 20 onward were added from the local copies.

## A. Computing differences

1. **Fine-grained and Accurate Source Code Differencing (GumTree).** Falleri, Morandat, Blanc,
   Martinez, Monperrus. ASE 2014. https://www.labri.fr/perso/xblanc/data/papers/ASE14.pdf
   [full text]
   - AST diff with a greedy top-down phase (matching identical subtrees by hash) followed by a
     bottom-up phase (container matching by Dice similarity, then recovery). Its edit script has
     insert, delete, update and **move**.
   - Three raters agreed that GumTree "does a good job" on 122/144 file pairs (84.7%), and a
     majority agreed on 137/144 (95.1%). They judged it better than `diff` on 28/144 and as good
     on 45/144. Median run time is 18–30x a text diff but only slightly above parsing; the mean
     was 20 ms (Jenkins) and 74 ms (jQuery). RTED, an optimal tree edit distance, was 298–2,654x
     slower than a text diff.
   - For qed: the two-phase "identical subtrees first, then containers" matching is cheap, and
     moves become first-class.

2. **A Novel Refactoring and Semantic Aware AST Differencing Tool and a Benchmark** (RefactoringMiner
   AST diff). Alikhanifard, Tsantalis. TOSEM (accepted 2024). https://arxiv.org/abs/2403.05939
   [abs]
   - Lists five limits of AST diff tools such as GumTree: no multi-mappings, matching
     semantically incompatible nodes, ignoring language clues, no refactoring awareness, no
     commit-level diff. The tool fixes them using RefactoringMiner's refactoring detection.
     It comes with a benchmark of 800 bug-fix and 188 refactoring commits, and reports
     "considerably higher precision and recall", especially on refactorings.

3. **RefDiff: Detecting Refactorings in Version Histories.** Silva, Valente. MSR 2017.
   https://arxiv.org/abs/1704.01544 [abs]
   - Detects 13 refactoring types by static analysis plus similarity. On an oracle of 448
     refactorings: 100% precision, 88% recall.

4. **RefModel: Detecting Refactorings using Foundation Models.** Simões, Gheyi, Melo, Oliveira,
   Ribeiro, Assunção. SBES 2025. https://arxiv.org/abs/2507.11346 [abs]
   - On 44 real refactorings, Claude 3.5 Sonnet and Gemini 2.5 Pro together found 97%, more than
     RefactoringMiner, RefDiff and ReExtractor+. The LLMs also explain the refactorings in prose.
     This is evidence that an LLM can help *name* a change, but rule-based tools remain the
     deterministic baseline.

5. **BDiff: Block-aware and Accurate Text-based Code Differencing.** Lu et al. 2025.
   https://arxiv.org/abs/2510.21094 [abs]
   - A text diff with block move and block copy (Kuhn–Munkres matching), compared with LLM
     baselines. Shows that move and copy detection is possible even without parsing.

6. **A Rule-Based Approach to the Semantic Lifting of Model Differences** (SiDiff / SiLift).
   Kehrer, Kelter, Taentzer. ASE 2011.
   https://www.uni-marburg.de/de/fb12/arbeitsgruppen/swt/publikationen/dateien/2011/kkt11.pdf
   [full text]
   - Low-level EMF differences are "often incomprehensible". Henshin rules, generated from the
     edit-operation definitions, group them into user-level edit operations with parameters.
   - Average compression was **6.2 to 18.0 low-level changes per edit operation**, with a maximum
     of 91, from deleting one UML class with its associations and attributes. Recognition was
     100% correct for UML with persistent IDs and above 95% for Simulink, which has no IDs.
   - For qed: a `.tuml` patch *is* the edit operation. If the reviewer sees the patch
     operations rather than a re-derived IR diff, qed gets this lifting for free.

7. **EMF Compare Developer Guide.** Eclipse Foundation. https://eclipse.dev/emfcompare/documentation/latest/developer/developer-guide.html
   [page]
   - Six phases: resolve, match, diff, equivalences, requirements, conflicts, plus refinement of
     low-level differences into higher-level ones. Matching is by XMI ID or functional ID when
     present, and by a similarity distance otherwise. *Requirements* record merge order (adding a
     class requires its package). *Equivalences* tie, for example, both ends of an opposite
     reference.
   - For qed: qualified-name IDs make matching ID-based (exact). Renames must then be explicit
     patch operations, or they will show up as remove plus add.

8. **CDDiff: Semantic Differencing for Class Diagrams.** Maoz, Ringert, Rumpe. ECOOP 2011.
   https://arxiv.org/abs/1409.2355 [abs]. Also **A Manifesto for Semantic Model Differencing**
   (ME 2010, https://arxiv.org/abs/1409.2485 [abs]) and **Summarizing Semantic Model
   Differences** (ME 2011, https://arxiv.org/abs/1409.2307 [abs]).
   - Semantic diff returns *diff witnesses*: instances (object models, or activity traces for
     ADDiff) that are valid in one version and not in the other, computed by reduction to Alloy.
     If two models differ in syntax but have no witnesses, they are semantically equivalent.
     Because witnesses are numerous, they summarise them to one representative per equivalence
     class.
   - For qed: the Lean gate could, for state machines, produce a witness: "event sequence X is
     accepted before and rejected after." This is a concrete, reviewer-meaningful semantic diff.

20. **Change Distilling: Tree Differencing for Fine-Grained Source Code Change Extraction.**
    Fluri, Würsch, Pinzger, Gall. IEEE TSE 33(11), 2007. [full text, local copy]
    - Classifies AST edit operations into **35 change types, each with a significance level**
      (low, medium, high, crucial) taken from the authors' earlier taxonomy (Fluri & Gall, ICPC
      2006, still missing, see `wanted.md`). Significance encodes how far a change may affect
      other code: a changed method signature ranks above a changed comment.
    - On 1,064 manually classified changes, its edit scripts were 45% shorter than Chawathe et
      al.'s, with a mean absolute percentage error of 34% against 79%.
    - For qed: a fixed table of change types with significance is the cheap, deterministic way to
      rank a model diff; qed can define one per patch verb and element kind.

21. **An Introduction to Model Versioning.** Brosch, Kappel, Langer, Seidl, Wieland, Wimmer.
    SFM 2012, LNCS 7320, pp. 336–398. [full text, local copy]
    - Operation-based versioning (recording the edit operations) is more precise than
      state-based differencing: it keeps composite operations and refactorings, and the order of
      changes. State-based differencing must reconstruct them heuristically.
    - Conflicts are classified as update-update, delete-update and delete-use; matching by
      unique IDs is sound, while similarity matching is heuristic.
    - For qed: qed is operation-based by construction (patches), so `qed diff` should present the
      recorded operations and only fall back to state-based comparison for hand edits.

## B. Presenting differences

9. **Making Sense to Modelers: Presenting UML Class Model Differences in Prose.** Störrle.
   MODELSWARD 2013. https://www.scitepress.org/Papers/2013/43209/43209.pdf [full text]
   - Controlled experiment comparing EMF Compare's tree view with two prose presentations of
     high-level changes (25 students invited, 17 returned the questionnaire). With EMF Compare,
     subjects made **2–3x as many errors** and took about 50% more time. Errors versus the
     prose formats: p = 0.009 (d = 2.0) and p = 0.016 (d = 0.76). EMF Compare also gave the
     highest difficulty and the lowest confidence.
   - Change vocabulary came from a survey of how modelers describe changes themselves: "rename",
     "move", "re-associate", "deleted C and parts (cascading)".
   - Caveat: small sample, students, class models only.

10. **The Effect of Animation, Dual View, Difference Layers and Relative Re-Layout in
    Hierarchical Diagram Differencing.** Zaman, Kalra, Stuerzlinger. Graphics Interface 2011.
    https://vvise.iat.sfu.ca/user/data/papers/versiondiff4diagrams.pdf [full text]
    - Two studies with 16 participants. "Naïve dual-view visualization is undesirable."
      Participants liked dual view *with* a difference layer best. With partly moved nodes, both
      difference highlighting and animation helped, and the combination was preferred. One
      condition was significantly slower (mean 65.5 s).
    - The related work summarises earlier studies: difference maps produced fewer errors and were
      preferred on all tasks, and small multiples beat animation in speed.

11. **Visualizing request-flow comparison to aid performance diagnosis in distributed systems.**
    Sambasivan, Shafer, Mazurek, Ganger. CMU-PDL-12-102, 2012 (later IEEE TVCG 2013).
    https://www.pdl.cmu.edu/PDL-FTP/ProblemDiagnosis/CMU-PDL-12-102.pdf [full text]
    - Between-subjects study with 20 participants (7 experts) on graph comparison. **Diff
      (overlay) and side by side performed comparably; animation performed worst** and drew the
      most negative comments. Non-experts preferred side by side, and the choice depended on
      expertise and task.

12. **RAID: Tool Support for Refactoring-Aware Code Reviews.** Brito, Valente. ICPC 2021.
    https://arxiv.org/abs/2103.11453 [abs]
    - A field study with 8 professional developers over 3 months. Annotating refactorings in the
      diff cut the median lines to review **from 14.5 to 2 for moves, and from 113 to 55 for
      extractions**. Not a controlled experiment.

13. **First Come First Served: The Impact of File Position on Code Review.** Fregnan, Braz,
    D'Ambros, Çalikli, Bacchelli. ESEC/FSE 2022. https://arxiv.org/abs/2208.04259 [abs]
    - In 219,476 PRs, files shown earlier got more comments. In a controlled experiment with
      106 participants, one defect type was found with **64% lower odds** when its file came
      last instead of first.
    - Follow-ups: in IntelliJ IDEA, ordering by code diff placed problematic files better than
      alphabetical order (Bagirov et al. 2023, https://arxiv.org/abs/2306.06956 [abs]). A survey
      of 1,355 developers found that only 10.2% think alphabetical order is optimal, and 66% want
      dependency-aware grouping (Rahman, Codabux, Roy, ICSE 2026,
      https://arxiv.org/abs/2609.04207 [abs]). In 330,343 PRs, the latent-bug rate rose from 56.7%
      at position 1 to 61.5% at position 30, and each extra file lowered the odds of any review
      comment by about 8.7% (https://arxiv.org/abs/2609.22610 [abs]).

14. **Associating Working Memory Capacity and Code Change Ordering with Code Review Performance.**
    Baum, Schneider, Bacchelli. EMSE 24(4), 2019. Author copy:
    https://tobiasbaum.github.io/rp/memoryCodeOrderAndReview.pdf [full text, local copy]
    - 50 participants (46 professionals), median session 84 minutes. Working-memory capacity
      correlated with finding **delocalised** defects (Kendall τ = 0.24, p = 0.0186) but hardly
      with all defects (τ = 0.05). Small changes were reviewed significantly more effectively
      (large effect). An order that follows the call or dependency structure was hypothesised to
      help, but **the ordering result was inconclusive**.
    - For qed: delocalised defects (a change whose meaning depends on another element) are where
      reviewers fail; the review should put dependent changes next to each other.

15. **Expectations, Outcomes, and Challenges of Modern Code Review.** Bacchelli, Bird. ICSE 2013.
    https://www.microsoft.com/en-us/research/publication/expectations-outcomes-and-challenges-of-modern-code-review/
    [abs]
    - Finding defects is the stated goal, but understanding the change is the key challenge, and
      tools support it poorly. The main outcomes are knowledge transfer and awareness.

16. **The Eyes Have It: A Task by Data Type Taxonomy for Information Visualizations.**
    Shneiderman. IEEE Symp. Visual Languages 1996. https://www.cs.umd.edu/~ben/papers/Shneiderman1996eyes.pdf
    [full text, mantra section]
    - "Overview first, zoom and filter, then details on demand", plus relate, history and extract.
      This is the canonical statement of progressive disclosure for review UIs.

22. **Differences between Versions of UML Diagrams.** Ohst, Welle, Kelter. ESEC/FSE 2003,
    Helsinki. [full text, local copy]
    - The earliest design of a **merged coloured diagram** for UML: one unified document, like
      two overlaid transparencies. A 2-way comparison needs 3 colours (common, only-before,
      only-after). A 3-way comparison needs 5, which the authors judged "too colourful", so
      they show only 2-way differences.
    - A moved element is drawn in a brighter hue at its new place; a reordered list entry (an
      attribute or operation) shows its index in the other version; differences inside a node
      (a changed attribute) are drawn inside the node rather than marking the whole node.
    - Layout: start from the version with more nodes, keep its positions and place the other
      version's extra nodes around it, with manual adjustment. Highlighting can be filtered by
      element type and by editing session. **No user evaluation.**

23. **Animation, Small Multiples, and the Effect of Mental Map Preservation in Dynamic
    Graphs.** Archambault, Purchase, Pinaud. IEEE TVCG 17(4), 539 ff., 2011. [full text, local
    copy]
    - 28 participants. **Small multiples were significantly faster than animation** for most
      tasks (for example about 29 s against 31–33 s); animation was more accurate only for
      questions about what appeared in the same time step.
    - **Mental-map preservation had little influence on errors or time.** It mattered less than
      expected; the choice of presentation mattered more.

24. **Layout Adjustment and the Mental Map.** Misue, Eades, Lai, Sugiyama. Journal of Visual
    Languages and Computing 6, 183–210, 1995. [full text, local copy, OCR of a scan; first six
    pages read]
    - Defines the mental map by three models: **orthogonal ordering** (if u was left of or above
      v before, it stays so), **proximity** (the nearest-neighbour graph is unchanged) and
      **topology** (nodes inside a region stay inside). Re-running a layout-creation algorithm
      after a change "may totally rearrange the layout and destroy the user's mental map";
      layout adjustment must be a separate step from layout creation.
    - For qed: these are checkable properties. A before/after pair rendered by qed can be tested
      for orthogonal-ordering preservation of the unchanged elements.

25. **Diagram merging and diffing in the context of online IDEs** (diploma thesis). Dulcă,
    Avram. TU Wien, 25 February 2022 (supervised by Kappel, with Langer). [full text, local
    copy]
    - A web diagram diff/merge tool on EMF Compare with side-by-side diagrams and coloured
      changes. Evaluated only with the System Usability Scale: 8 respondents, mean 81.87.
      Useful as a design reference, not as evidence.

## C. Laying diagrams out, including in a terminal

17. **A Technique for Drawing Directed Graphs** (Graphviz dot). Gansner, Koutsofios, North, Vo.
    IEEE TSE 1993. https://www.graphviz.org/documentation/TSE93.pdf [full text, intro]
    - Four passes: rank assignment by network simplex, crossing reduction, coordinates, splines.
      The aesthetic rules are: expose hierarchy (edges in one direction), avoid crossings and
      bends, keep edges short, favour symmetry. This is the base of most layered (Sugiyama-style)
      layouts, including Mermaid's dagre.

18. **Graph::Easy** (Perl, v0.76, 2016). https://metacpan.org/pod/Graph::Easy [page]
    - A grid-based Manhattan layouter with output to ASCII, Unicode box-art, HTML, SVG and
      Graphviz. Its documented limits: groups do not nest fully, there is no path optimisation,
      and scoring is not implemented.

19. **mermaid-ascii** (Go). https://github.com/AlexanderGrooff/mermaid-ascii [page]
    - Renders Mermaid flowcharts (LR/TD), sequence diagrams and ER diagrams as Unicode or
      `--ascii`. Class and state diagrams are still to do, and `--max-width` never wraps. Rust
      crates with similar aims (`mermaid-text`, `graphs-tui`) appeared in search results
      [NOT OPENED].

## Gaps

- No controlled study was found that directly compares a *coloured merged diagram* with *side by
  side* for UML/SysML diffs. The closest are items 10, 11 and 23 (general graphs). Ohst et al.
  2003 (22) designed the merged coloured UML diagram but did not evaluate it.
- No study measures LLM-written versus rule-written change summaries for *models*. Störrle (9)
  shows that rule-generated prose beats tree views.
- No usability evidence was found for ASCII or terminal diagram diffs.

## Implications for qed

1. **Show the patch, not a recomputed diff, as the primary review artifact.** Semantic lifting
   compresses low-level model changes 6–18x on average, and up to 91x (item 6). qed's patch
   operations are already the lifted edit operations. `qed diff` should show them first, in CNL
   prose ("rename X to Y", "move state S into machine M", "delete class C and its 3
   associations"). Störrle (9) measured 2–3x fewer errors with prose than with an EMF Compare
   tree.
2. **Make renames and moves explicit operations.** With qualified-name IDs, matching is exact, but
   a rename then looks like remove plus add. Either keep `rename`/`move` as patch verbs, or add a
   GumTree-style similarity pass for unmatched pairs (item 1: about 20–70 ms per file) and label
   the result "probable rename". RAID (12) shows that refactoring-aware diffs cut lines to review
   7x for moves.
3. **Diagrams: keep before and after, but add a difference layer.** qed's review already
   colours added, changed and removed elements on before and after class diagrams. The evidence
   (items 10, 11) is that plain dual view is poor, dual view *with* highlighting is preferred,
   overlay and side by side are comparable, and **animation should be avoided**. Keep the layout
   stable across versions (same ranks and order for unchanged elements) so the mental map holds.
   Add a merged "after with ghosts of removed" view as an option for experts, since non-experts
   prefer side by side. Ohst (22) gives concrete rules for that view: 3 colours only (never
   attempt 3-way colouring), a brighter hue for moved elements, changes drawn inside the node
   (the changed attribute, not the whole class), and the layout anchored on the larger version.
   Archambault (23) found mental-map preservation matters less than feared, so layout stability
   is worth doing cheaply (keep unchanged elements in the same order in the Mermaid source, which
   tends to keep Misue's orthogonal ordering, 24) but is not worth a custom layouter.
4. **Order the review by risk and dependency, not alphabetically.** File position changes defect
   detection (13: 64% lower odds when last), and latent-bug rates rise with position. qed knows
   the dependency graph, so it should order changed elements by impact (see `impact_and_risk.md`),
   group them by bounded context, and state the counts up front ("5 elements changed: 4 added, 1
   removed", which already exists). Rank by a fixed significance table per change type (Fluri,
   20) and keep each change next to the changes it depends on, since delocalised defects are the
   ones reviewers miss (Baum, 14; ordering alone was inconclusive there).
5. **Progressive disclosure.** A one-line summary, then one prose line per lifted change, then the
   CNL diff, then diagrams, then generated-code deltas (folded). This follows Shneiderman (16) and
   Bacchelli and Bird's finding (15) that understanding the change is the bottleneck.
6. **Semantic witnesses for state machines.** Following CDDiff/ADDiff (8), the Lean or Rust side
   can enumerate one shortest event trace accepted before and rejected after (or the reverse),
   summarised per equivalence class. This makes a behaviour change concrete for a non-developer
   reviewer, and it is deterministic.
7. **Terminal and agent output.** For CLI and MCP, a layered ASCII rendering is feasible (Graph::Easy,
   mermaid-ascii), but no tool handles UML class or state diagrams well and none has been
   evaluated. Prefer the prose change list plus a compact adjacency listing ("Order --1..*-->
   OrderLine [added]") over ASCII art. An in-house layered renderer would follow the dot
   aesthetics (17), but this is low priority.
