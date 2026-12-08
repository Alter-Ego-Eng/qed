# Change impact analysis and risk presentation for review

Scope: impact analysis on models, risk scoring of changes (just-in-time defect prediction and
diff risk scores), explaining changes to reviewers (generated PR descriptions, rationale capture),
and visual risk idioms (traffic lights, risk matrices) with evidence on whether they help.

Provenance: **[full text]** means the body was read; **[abs]** means the abstract only;
**[NOT OPENED]** means seen in search results only; **[full text, local copy]** means read from
the user's git-ignored copy under `downloads/` (see `../library.md`). Read on 2026-12-08; items 17
onward were added from the local copies.

## A. Impact analysis on models

1. **Automated impact analysis of UML models.** Briand, Labiche, O'Sullivan, Sówka. JSS 79,
   339–352, 2006. [full text, local copy]
   - Pipeline: (1) check model consistency first (impact analysis on an inconsistent model is
     meaningless); (2) classify the differences between versions with a **change taxonomy of 97
     change categories** over class, sequence and statechart diagrams; (3) apply **one impact rule
     per category, written in OCL**, to find impacted elements; (4) rank impacted elements by
     **distance** from the changed element, so reviewers can stop early.
   - Case studies: an ATM system, where 11 logical changes produced 43 element-level changes and
     29 impacted elements, only 7 of them beyond distance 1 (the code changes later made were
     mostly at distance 1); the impacted set grew linearly, not exponentially. A cruise-control
     system: 84 element changes, 40 of them with impacts.
   - For qed: this is the design to copy, but on qed's own metamodel: a closed table of change
     categories (one per patch verb and element kind) with one deterministic impact rule each.

2. **A Model-Based Approach to Impact Analysis Using Model Differencing.** Müller, Rumpe. SQM 2014
   (ECEASST 65). https://arxiv.org/abs/1406.6834 [abs]
   - Impact rules are written in a DSL and map class-diagram changes (found by model
     differencing) to consequences for other artifacts and to needed activities such as data
     migration. The output is a **checklist** of development steps for the change.
   - This is the closest precedent for qed: change type plus rule gives the consequence in
     generated artifacts.

3. **Rule-based Impact Analysis for Heterogeneous Software Artifacts.** Lehnert, Farooq, Riebisch.
   CSMR 2013.
   https://www.inf.uni-hamburg.de/en/inst/ab/swk/research/publications/pdf/2013-lehnert_impact-analysis_csmr2013.pdf
   [full text, local copy]
   - Propagates impact across UML, Java and JUnit through one meta-model: 130 rules extract
     dependencies (precision 0.84, recall 0.85), and 180 impact rules propagate a change
     according to **the change type and the dependency type**.
   - Key result: this **type-based propagation** reached precision and recall above 80%, with
     false positives in only 4 of 48 impact sets. Plain **distance-based propagation** (everything
     within k hops) had precision under 20%; 44 of 48 sets had over 40% false positives, and sets
     were up to 2,100% too large.
   - The change taxonomy behind it is Lehnert, "A Taxonomy for Software Change Impact Analysis",
     IWPSE-EVOL 2011 (local copy read), and the survey of 150 approaches is Lehnert, "A Review
     of Software Change Impact Analysis", TU Ilmenau report 2011 (local copy read). (An earlier
     version of this note wrongly cited "ECBS 2012".)

## B. Risk scoring of changes

4. **A Large-Scale Empirical Study of Just-in-Time Quality Assurance.** Kamei, Shihab, Adams,
   Hassan, Mockus, Sinha, Ubayashi. IEEE TSE 39(6), 2013.
   https://sailresearch.github.io/sail-website/data/pdfs/TSE_ALarge-ScaleEmpiricalStudyOfJust-in-TimeQualityAssurance.pdf
   [full text, abstract and intro]
   - Change-level ("just in time") prediction over 6 open-source and 5 commercial projects:
     **68% accuracy and 64% recall**. With **20% of review effort, 35% of defect-inducing changes**
     are found.
   - The 14 features fall into five groups: diffusion (subsystems, directories, files touched,
     entropy), size (lines added, deleted, total), purpose (is it a fix), history (developers,
     age, unique changes) and experience. Diffusion and size are the ones qed can compute exactly
     from a patch.

5. **JITLine: A Simpler, Better, Faster, Finer-grained JIT Defect Prediction.** Pornprasit,
   Tantithamthavorn. MSR 2021. https://arxiv.org/abs/2103.07068 [abs]
   - On 37,524 commits, a simple model with explanations was 26–38% better on F-measure than deep
     models and 70–100x faster, and it ranks risky *lines* within a commit.
   - The same group's explainer, PyExplainer (ASE 2021), was later shown to fail to give
     consistent explanations in 86% of cases (EvaluateXAI, Awal and Roy, JSS 2024,
     https://arxiv.org/abs/2407.13902 [abs]). Post-hoc explanations of learned risk models are
     fragile.

6. **Moving Faster and Reducing Risk: Using LLMs in Release Deployment.** Abreu, Murali, Rigby,
   Maddila, Sun, Ge et al. (Meta). 2024. https://arxiv.org/abs/2410.06351 [abs]
   - The Diff Risk Score (DRS) predicts the chance that a diff causes a SEV. Gating zones are
     coloured green, weekend, yellow and red. A logistic regression baseline caught **18.7%,
     27.9% and 84.6% of SEVs while gating the riskiest 5%, 10% and 50%** of diffs. Fine-tuned
     LLMs caught up to 1.52x more SEVs than the regression.
   - Follow-up: **A Preliminary Study on Explaining Risk of Code Changes using LLM-Based
     Prediction Models** (Liu, Jabre, Abreu et al., 2026, https://arxiv.org/abs/2607.02782 [abs]).
     Highlighting the top-2 hunks by attention covered the expert-labelled outage lines **53.85%
     of the time while showing 26.28% of changed lines**.
   - Open-source version: **DRS-OSS** (Sayedsalehi, Rigby, Mockus 2025,
     https://arxiv.org/abs/2511.21964 [abs]), a Llama 3.1 8B classifier with ROC-AUC 0.895 on
     ApacheJIT.

## C. Explaining changes to reviewers

7. **Automatic Generation of Pull Request Descriptions.** Liu, Xia, Treude, Lo, Li. ASE 2019.
   https://arxiv.org/abs/1909.06987 [abs]
   - **34% of 333K PRs had an empty description.** A pointer-generator model trained on commit
     messages and code comments beat the baselines on ROUGE.

8. **Generative AI for Pull Request Descriptions: Adoption, Impact, and Developer Interventions.**
   Xiao, Hata, Treude, Matsumoto. FSE 2024. https://arxiv.org/abs/2402.08967 [abs]
   - In 18,256 PRs with Copilot-generated descriptions, those PRs **needed less review time and
     were more likely to be merged**. Developers often added to the generated text. The study is
     observational (selection effects are possible).

9. **Analyzing Message-Code Inconsistency in AI Coding Agent-Authored Pull Requests.** Gong,
   Pinna, Bian, Zhang. MSR 2026 Mining Challenge. https://arxiv.org/abs/2601.04886 [abs]
   - Across 23,247 agent PRs, 1.7% had high message-code inconsistency, and 45.4% of those were
     "descriptions claim unimplemented changes". High-inconsistency PRs had **51.7% lower
     acceptance (28.3% vs 80.0%) and took 3.5x longer to merge**.
   - Related: different agents' description styles go with different reviewer engagement and
     merge rates (Watanabe et al. 2026, https://arxiv.org/abs/2602.17084 [abs]).

10. **Deep Learning-based Code Reviews: A Paradigm Shift or a Double-Edged Sword?** Tufano,
    Martin-Lopez, Tayeb, Dabić, Haiduc, Bavota. 2024. https://arxiv.org/abs/2411.11401 [abs]
    - Controlled experiment, 29 experts, over 50 hours of recorded reviews. Reviewers accepted
      most LLM-found issues but **anchored on the locations the LLM pointed to** instead of
      searching elsewhere. An automated review did not raise reviewer confidence.

11. **Rethinking Code Review Workflows with LLM Assistance.** Aðalsteinsson et al. (WirelessCar).
    2025. https://arxiv.org/abs/2505.16339 [abs]
    - In a field experiment, AI-led reviews were generally preferred, depending on how familiar
      the reviewer was with the code and how severe the PR was. Summaries of complex PRs were
      the opportunity named most, and false positives and trust were the main concerns.

12. **Recovering Fine-Grained Code Change Rationale from Multiple Software Artifacts (ARGUS).**
    Sun, Saha, De Silva, Mastropaolo, Chaparro. 2026. https://arxiv.org/abs/2604.10345 [abs]
    - Rationale is fragmented: commits and PRs hold the GOAL, while NEED and ALTERNATIVE sit in
      issues and PRs. LLM extraction reached 51.4% precision and 93.2% recall. 12 developers
      found the summaries useful for review.

13. **Using LLMs in Generating Design Rationale for Software Architecture Decisions.** Zhou, Li,
    Liang et al. TOSEM 2025. https://arxiv.org/abs/2504.20781 [abs]
    - LLM-generated rationale had **precision 0.27–0.28 and recall 0.63–0.72** against experts,
      and 1.6–3.2% of arguments were potentially misleading. LLMs add plausible extra arguments,
      but not reliably the *actual* reasons. Also DRMiner (https://arxiv.org/abs/2405.19623 [abs]):
      65% F1 at mining rationale from Jira issue logs.

## D. Visual risk idioms

14. **Do colored cells in risk matrices affect decision-making and risk perception?** Proto,
    Recchia, Dryhurst, Freeman. Risk Analysis 2023 (doi:10.1111/risa.14091).
    https://discovery.ucl.ac.uk/id/eprint/10164990/1/Do%20colored%20cells%20in%20risk%20matrices%20affect%20decision%20making%20and%20risk%20perception.pdf
    [full text, abstract]
    - Two randomised controlled studies. Colour creates a **boundary-crossing effect**: people
      over-value reductions that cross a colour boundary, which leads to suboptimal choices. The
      effect is stronger in high-numeracy people. The authors recommend avoiding colour in risk
      matrices when the aim is unbiased communication.

15. **Problems with Risk Matrices Using Ordinal Scales.** Krisper. 2021.
    https://arxiv.org/abs/2103.05440 [abs]
    - Lists 24 problems, including range compression, risk inversion, semi-quantitative
      arithmetic on ordinal scales and ignored uncertainty, and recommends quantitative risk
      assessment instead. It builds on Cox 2008 (item 17).

16. **The Impact of Color-Coded Uncertainty on Understanding and Decision-Making.** Gulacsik.
    MSc thesis, University of Washington, 2019.
    https://digital.lib.washington.edu/researchworks/items/ef94fe0d-47a0-490b-9bf1-8ab0e319a810
    [NOT OPENED; search snippet; still missing, see `wanted.md`]
    - In a weather-forecast decision task, numeric probabilities gave better decisions,
      understanding and trust than colour coding. Not peer reviewed.

17. **What's Wrong with Risk Matrices?** Cox. Risk Analysis 28(2), 2008,
    doi:10.1111/j.1539-6924.2008.01030.x. [full text, local copy]
    - Typical matrices compare **under 10% of randomly chosen hazard pairs unambiguously**; range
      compression puts very different risks in one cell; a matrix can rate a smaller risk higher,
      and with negatively correlated frequency and severity it is "worse than useless" (worse
      than random). Categories are unfit for allocating resources, and the inputs and outputs
      rest on ambiguous subjective judgements.
    - Gives three axioms a matrix must satisfy (weak consistency, betweenness, consistent
      colouring), which need at least 3 colours and constrain where the boundaries can be.

18. **Predicting Risk of Software Changes.** Mockus, Weiss. Bell Labs Technical Journal 5(2),
    2000. [full text, local copy]
    - Predicts the probability that a change causes a field failure from the change's own
      properties: size (lines added, deleted, unchanged), **diffusion** (subsystems, modules,
      files touched), interval, developer experience (overall, recent, in the subsystem) and
      type (fix or not). On 5ESS switch software, diffusion and experience were the essential
      predictors. Deployed as a web tool that developers consulted before release.
    - The origin of the just-in-time features in item 4.

19. **FMEA: From Theory to Execution**, 2nd ed. Stamatis. ASQ Quality Press, 2003. [full text,
    local copy; RPN chapters]
    - Risk priority number RPN = severity × occurrence × detection (maximum 1000 on 1–10 scales).
      Stamatis: "By themselves the RPNs have no value or meaning. They are used only to rank."
      Ties go to severity first, then detection; some automotive practice ranks by severity and
      criticality before RPN and rejects a fixed threshold. Severity 7 or more, or RPN 100 or more,
      is flagged as high risk; actions are repeated until the RPN is low.
    - For qed: the same ordinal-arithmetic problem Cox describes (17); severity alone, as a
      category, is the defensible part.

20. **A Rule-Based Change Impact Analysis Approach in Software Architecture for Requirements
    Changes.** Goknil, Kurtev, van den Berg. Preprint 2016 (PDF dated August 2016).
    [full text, local copy]
    - Uses formal semantics of requirements relations (refines, requires, contains, ...) and of
      change types to propagate requirement changes to AADL architecture elements; the semantics
      **eliminate some false-positive impacts** that plain trace links produce. Industrial example,
      no precision numbers.

21. Further rule-based impact analysis papers read (local copies), all small: Tajmoradi et al.
    2021 (evaluating CIA tools on a real case study), Kama and Basri, J. Software 9(8) 2014
    (partially developed artifacts), Wang, Zhang, Fu, ICCIA 2017 (rule-based CIA), Déhoulé,
    Badri, Badri 2017 (aspect-oriented programs). None changes the conclusion of items 1 and 3.

## Gaps

- No study was found that measures whether **traffic lights or risk matrices help code or model
  reviewers**. The evidence above comes from risk communication in general, and it is cautionary.
- No open study of FMEA-style tables in code review was found. FMEA's own textbook (19) says
  the RPN is only a ranking device.
- Impact analysis on *generated* artifacts (model change, then which files and services change)
  is described as rules and checklists (2, 3), but no user evaluation was found.

## Implications for qed

1. **Impact by typed rules, not by distance.** Follow Briand (1) and Lehnert (3): a closed
   taxonomy of change kinds over qed's metamodel, each with a rule that names which dependency
   kinds propagate it. Distance-based "everything within 2 hops" had under 20% precision (3).
   Show impacted elements ranked by distance only as a secondary order (1: most real impact was
   at distance 1).
2. **qed can compute impact exactly, not predict it.** Generation is deterministic, so qed can
   regenerate before and after and list the exact artifacts, files, services, tables, Verilog
   modules and Lean obligations that change. This is the "checklist" of Müller and Rumpe (2),
   but computed rather than written by hand. Present it as "this patch changes 3 generated
   files in 2 cartridges; adds 1 SQL migration; adds 1 Lean proof obligation."
3. **Use risk features qed can measure, report them as numbers, and do not train a model at
   first.** Kamei's diffusion and size features (4) map directly onto qed: elements touched,
   bounded contexts touched, state machines touched, invariants or rules removed or weakened,
   generated lines changed, deployment profiles affected, and whether the change crosses PIM and
   PSM. Diffusion is the feature that has held since Mockus and Weiss (18). Learned DRS models (6) need a history of incidents that qed users will not have. Their
   explanations are fragile (5), and simple features already rank well (4: 35% of defects at 20%
   effort).
4. **Name categorical hazards, not colours.** "Removes a rule", "weakens a guard", "changes a
   persisted type (needs migration)", "removes a state with incoming transitions", "touches a
   safety-tagged element". Show them as text flags with counts. Avoid a coloured risk matrix and
   avoid a single traffic light. Colour biases decisions (14), ordinal matrices mis-rank (15), and
   numbers beat colour codes in comprehension (16). Cox (17) shows matrices mis-rank most pairs,
   and the FMEA RPN (19) multiplies ordinal scores; do not compute an RPN or a single "risk
   score" from ordinal categories. If colour is used, make it redundant with a word, and do not
   hide differences inside one band.
5. **Point attention, but keep the reviewer looking.** Reviewers anchor on what the tool flags
   (10). Highlight the riskiest elements first (DRS attention covered 54% of outage lines with 26%
   of lines, item 6), but always show the full list of changed elements, sorted by risk, so
   nothing is hidden.
6. **Descriptions must be generated from the patch, never free-written.** Inconsistent
   descriptions cut acceptance from 80% to 28% (9). qed should generate the change summary
   deterministically from the patch operations, which makes it consistent by construction. Any
   LLM-written "why" text should be labelled as the rationale and stored next to the patch (the
   `--request` text plus the session), not mixed with the "what".
7. **Rationale capture: record it, do not reconstruct it.** LLM-reconstructed rationale has low
   precision (13: about 0.28). qed already has the user request and the session. Store
   request → patch → gate result in the session record, as an ADR-like rationale.
