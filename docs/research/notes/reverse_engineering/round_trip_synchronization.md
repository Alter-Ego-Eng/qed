# Round-trip engineering and model-code synchronization (annotated bibliography for qed)

Verification legend used for every source:
- **[OPENED]** the landing page or abstract page was fetched and read during this research.
- **[SEARCH-VERIFIED]** bibliographic data and abstract confirmed from the publisher/author/repository landing page as returned by web search (page summary seen, page not fetched in full; full text not read).
- **[NOT OPENED]** cited from background knowledge only; bibliographic data must be checked before use.
- OA = full text openly available (author copy, arXiv, repository, or open journal).

Research date: 2026-12-08. Tool-call budget limited the number of full-text reads; no full paper was read end to end, so all claims below are abstract-level unless stated.

## Round-trip engineering foundations (definitions, FSMLs, protected regions, generation gap, Umple, industrial tools)

### Takeaway
The founding literature agrees that full round-trip engineering (RTE) is only achievable when the code-to-model direction is defined for a restricted, well-understood fragment of the code, and that generators are generally partial and non-injective, so "lifting" must choose among several model changes. The practical industrial answers (protected regions, generation gap, Rhapsody/EA sync) either avoid lifting altogether or lift only structure (signatures, attributes), never behaviour bodies, and are known to be fragile.

### Cited Findings
- **Sendall, S. and Küster, J. "Taming Model Round-Trip Engineering." 2004. Workshop on Best Practices for Model-Driven Software Development, OOPSLA 2004, Vancouver.** OA (IBM Zurich PDF link `http://www.zurich.ibm.com/pdf/csc/position-paper-mdsd04/_sendall.pdf` listed in record; link not checked). [SEARCH-VERIFIED] Abstract: complete RTE "is only realized to a limited degree in tools", is "a very difficult problem to solve in general"; the paper clarifies issues and lists desirable high-level qualities of RTE approaches. — [Paderborn RIS record](https://ris.uni-paderborn.de/record/8393)
  - *qed:* frames the scope decision: qed should define exactly which code edits are liftable rather than promise general RTE.
- **Hettel, T., Lawley, M. and Raymond, K. "Model Synchronisation: Definitions for Round-Trip Engineering." 2008. ICMT 2008, LNCS 5063, pp. 31-45. DOI 10.1007/978-3-540-69927-9_3.** OA (QUT ePrints). [SEARCH-VERIFIED] Gives a formal definition of RTE and of the semantics of target changes for *partial and non-injective* transformations. — [QUT ePrints](https://eprints.qut.edu.au/15331); [Springer](https://link.springer.com/chapter/10.1007/978-3-540-69927-9_3)
  - *qed:* qed's generators are non-injective (many model texts print the same code, and much code is unreachable from any model); Hettel et al. give the vocabulary to state which code edits have a model pre-image and to reject the rest with a diagnostic.
- **Antkiewicz, M. and Czarnecki, K. "Framework-Specific Modeling Languages with Round-Trip Engineering." 2006. MoDELS 2006, LNCS 4199, pp. 692-706. DOI 10.1007/11880240_48.** OA (Waterloo GSD PDF). [SEARCH-VERIFIED] FSML models are connected to application code "through a forward and a reverse mapping enabling round-trip engineering"; proposes a "lightweight and iterative approach to round-trip engineering"; Eclipse workbench-parts case study. — [GSD Waterloo page](https://gsd.uwaterloo.ca/publications/view/75.html); [PDF](https://gsd.uwaterloo.ca/sites/default/files/models06.pdf)
  - *qed:* closest precedent for qed's bootstrap ("model from existing project"): define per-cartridge reverse mappings (code queries) for each metamodel feature, and reconcile model and code feature by feature rather than by whole-file diff.
- **Vlissides, J. "Generation Gap" pattern, in *Pattern Hatching: Design Patterns Applied*, Addison-Wesley, 1998, pp. 85-101.** Paywalled book. [SEARCH-VERIFIED via secondary sources only] Handwritten modifications go in a subclass of the generated class. The often-cited 1996 *C++ Report* column could not be confirmed. — [Wikipedia: Generation gap](https://en.wikipedia.org/wiki/Generation_gap_(pattern)); [Fowler, DSL catalog: Generation Gap](https://www.martinfowler.com/dslCatalog/generationGap.html)
  - *qed:* a "no lifting needed" escape hatch for Rust/service targets, but not for C/SystemVerilog/no_std where inheritance is absent; and it lets unverified code bypass the Lean gate, which contradicts qed's trust model. If used, the extension point must itself be a model-declared, typed hook.
- **Greifenberg, T., Hölldobler, K., Kolassa, C., Look, M., Mir Seyed Nazari, P., Müller, K., Navarro Perez, A., Plotnikov, D., Reiss, D., Roth, A., Rumpe, B., Schindler, M., Wortmann, A. "A Comparison of Mechanisms for Integrating Handwritten and Generated Code for Object-Oriented Programming Languages." 2015. MODELSWARD 2015, pp. 74-85. arXiv:1509.04498.** OA. [OPENED (abstract page)] Overview of integration mechanisms with comparison criteria; using a mechanism "without considering their effects can cause issues" in projects with many model and code artifacts. — [arXiv](https://arxiv.org/abs/1509.04498)
  - *qed:* use their criteria list when choosing between "forbid edits + lift" and "declared extension points"; the paper is the systematic catalogue of protected regions / generation gap / delegation alternatives.
- **"Towards Round-Trip Engineering of Code Fragments Embedded in Models." 2022. MODELS 2022 Companion (ACM DOI 10.1145/3550356.3561578).** OA (White Rose eprint). [SEARCH-VERIFIED; ACM page returned 403; authors not confirmed] Contrasts protected regions (handwritten content preserved) with "sync regions" that propagate edits of code fragments back into the model. — [ACM DL](https://dl.acm.org/doi/10.1145/3550356.3561578); [White Rose PDF](https://eprints.whiterose.ac.uk/211860/1/Towards_round-trip_engineering_of_code_fragments_embedded_in_models.pdf)
  - *qed:* qed's typed action language (guards, effects) is exactly "code fragments embedded in models"; sync-region-style markers in generated C/Rust around each guard/effect would give a cheap, exact source map for lifting expression-level edits.
- **Umple (Lethbridge, Forward, Badreddin et al.).**
  - Badreddin, O., Lethbridge, T.C., Forward, A. "A Novel Approach to Versioning and Merging Model and Code Uniformly." 2014. MODELSWARD 2014. OA. [SEARCH-VERIFIED] Treats model and code uniformly as text so models can be versioned and merged with existing text tools. — [SciTePress](https://www.scitepress.org/Papers/2014/46998/)
  - Lethbridge, T.C. et al. "Merging Modeling and Programming Using Umple." 2016. ISoLA 2016, LNCS 9953, pp. 187-197. DOI 10.1007/978-3-319-47169-3_14. OA preprint. [SEARCH-VERIFIED] — [Preprint PDF](https://www.site.uottawa.ca/~tcl/papers/Preprint-Isola2016-Lethbridge-MergingModelingAndProgrammingUsingUmple.pdf); [Umple publications list](https://github.com/umple/umple/wiki/Publications)
  - *qed:* Umple avoids RTE by making the model textual and letting code live *inside* the model file; qed already has the textual half. The lesson is that the cheapest "lift" is to never let code leave the model: offer a model-level slot for what developers actually want to hand-write, so edits to generated files become rare.
- **IBM Rhapsody (code-centric / roundtripping).** [SEARCH-VERIFIED via IBM support notes] Code-centric mode keeps code "in close synchronicity" with the model; IBM APARs document fragility: a changed operation signature is roundtripped as delete + create (APAR PM89424), Java API RoundTrip can miss changes, force-roundtrip can rewrite unchanged files, roundtrip may move code into an operation's Description field. — [IBM APAR PM89424](https://www.ibm.com/support/pages/apar/PM89424); [IBM support note](https://www.ibm.com/support/pages/node/527607)
  - *qed:* identity loss on rename is the classic RTE failure; qed's qualified-name IDs need an explicit rename/move patch operation and a rename detector in the lifter, otherwise lifting produces delete+add that loses state-machine references.
- **Sparx Enterprise Architect (code synchronization).** [SEARCH-VERIFIED] Package synchronization chooses forward or reverse direction; reverse engineering brings the model up to date with code changed outside the tool; synchronization does not touch method bodies; options either protect or discard model information missing from the code. — [EA user guide: Synchronize package](https://sparxsystems.com/enterprise_architect_user_guide/16.0/synchronizepackagetree.htm); [EA: Synchronizing code](https://sparxsystems.com/enterprise_architect_user_guide/13.5/model_domains/synchronisingcode.html)
  - *qed:* industrial tools only lift *structure*; lifting *behaviour* (guards, effects, ranges, rules) from code is where qed would be novel, and is only feasible because qed's action language is small and typed.
- **MagicDraw / Cameo code engineering** documentation exists ([No Magic docs](https://docs.nomagic.com/x/dxwmC)) [SEARCH-VERIFIED, not read]. **Eclipse Papyrus** code synchronization: no source found in this pass.

### Inferences
- Every tool and paper that succeeds limits the reverse direction to a declared fragment. For qed this fragment is naturally "code that some model could have generated under the current cartridge" (i.e., lifting by *re-parsing generated idioms*, not general reverse engineering).
- Because qed generators are deterministic and pure, a cheap and exact drift detector is: regenerate from the committed model and byte-compare (qed already has `gen --check`). The hard part is only the lifting, not the detection.

### Gaps
- Could not confirm a 1996 *C++ Report* publication of Generation Gap.
- Authors of the 2022 "code fragments embedded in models" paper were not confirmed (ACM blocked fetch).
- No primary source found for Papyrus code-synchronization behaviour.

## Bidirectional transformations (lenses, putback, TGGs, least change, benchmarks)

### Takeaway
BX theory gives qed precise correctness laws for "generate" (get) and "lift" (put): well-behavedness (GetPut, PutGet) and, more usefully, delta-based (edit) lenses that operate on changes rather than states. Putback-based BX argues the *lifter* should be the hand-written, primary artefact, with generation derived; TGGs show how to do this incrementally for graph-shaped models; the least-change literature warns that "minimal" lifts are not uniquely defined, so qed must choose and expose a policy.

### Cited Findings
- **Foster, J.N., Greenwald, M.B., Moore, J.T., Pierce, B.C., Schmitt, A. "Combinators for Bidirectional Tree Transformations: A Linguistic Approach to the View-Update Problem." POPL 2005; journal version ACM TOPLAS 29(3), 2007.** OA (HAL, Penn). [SEARCH-VERIFIED] A lens maps a concrete tree to an abstract view (get) and a modified view plus the original concrete tree back to an updated concrete tree (put); well-typed lenses are total and well-behaved; tension between expressiveness and robustness resolved by domain-specific design. — [HAL inria-00484971](https://hal.archives-ouvertes.fr/inria-00484971); [TOPLAS final PDF](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf)
  - *qed:* view the *code* as the "view" of the model (get = generation). PutGet ("lift then regenerate reproduces the edited code") is the acceptance test qed should run on every lifted patch; if it fails, the edit is not representable and must be reported, not approximated.
- **Hofmann, M., Pierce, B.C., Wagner, D. "Symmetric Lenses" (POPL 2011) and "Edit Lenses" (POPL 2012, DOI 10.1145/2103656.2103715).** [SEARCH-VERIFIED for existence of the Edit Lenses abstract; authorship confirmed only from a reference list] Edit lenses "work with descriptions of changes to structures, rather than with the structures themselves." — [ACM DOI](https://dx.doi.org/10.1145/2103656.2103715)
  - *qed:* qed already has an edit language (BNF patches). An edit lens = a function from code diffs to model patches, which is exactly the requested feature; this is the right formal target.
- **Diskin, Z., Xiong, Y., Czarnecki, K. "From State- to Delta-Based Bidirectional Model Transformations." ICMT 2010, LNCS 6142; extended "the Asymmetric Case", JOT 10, 2011; "the Symmetric Case" (with Ehrig, Hermann, Orejas), MODELS 2011.** OA (GSD Waterloo). [SEARCH-VERIFIED] Delta lenses: model spaces as categories with models as objects and composable deltas as arrows; asymmetric case = one model is a view of the other. — [ICMT 2010 PDF](https://gsd.uwaterloo.ca/sites/default/files/ICMT10_0.pdf); [JOT asymmetric case page](https://gsd.uwaterloo.ca/publications/view/354.html)
  - *qed:* state-based lifting (diff the whole file, reverse engineer whole model) loses identity; delta-based lifting keeps element IDs and composes with qed's patch sequence. Supports making the lifter consume `git diff` hunks plus a source map.
- **Ko, H.-S., Zan, T., Hu, Z. "BiGUL: A Formally Verified Core Language for Putback-Based Bidirectional Programming." PEPM 2016, pp. 61-72. DOI 10.1145/2847538.2847544.** Paywalled at ACM; OA lecture notes exist. [SEARCH-VERIFIED] Programmer writes only the putback; get is derived; BiGUL embedded in Haskell, verified in Agda (verification tool per background knowledge, NOT OPENED). Follow-up: Ko and Hu, "An Axiomatic Basis for Bidirectional Programming", POPL 2018 (Hoare-style logic for putback). — [bibtex record](https://bibtex.github.io/PEPM-2016-KoZH.html); [Hu BX school notes](https://zhenjiang888.github.io/pub/bxschool16.pdf); [POPL 2018 page](https://popl18.sigplan.org/details/POPL-2018-papers/78/An-Axiomatic-Basis-for-Bidirectional-Programming)
  - *qed:* putback-first is attractive because the put direction is where policy lives (which model change to pick). A verified putback in Lean, with get derived or checked, aligns with qed's "Lean gate" philosophy.
- **Schürr, A. "Specification of Graph Translators with Triple Graph Grammars." WG '94, LNCS 903, pp. 151-163, 1995. DOI 10.1007/3-540-59071-4_45.** Paywalled (RWTH preprint AIB-12-1994 may exist). [SEARCH-VERIFIED] Introduces TGGs because "almost all data consistency observing or preserving integration tools are hand-crafted". — [TU Darmstadt record](https://tubiblio.ulb.tu-darmstadt.de/id/eprint/73859)
- **Giese, H. and Wagner, R. "From Model Transformation to Incremental Bidirectional Model Synchronization." SoSyM 8(1):21-43, 2009. DOI 10.1007/s10270-008-0089-9** (conference version: "Incremental Model Synchronization with Triple Graph Grammars", MODELS 2006). [SEARCH-VERIFIED] TGG-based incremental synchronization; most approaches "focus only on classical one-way batch-oriented transformations"; incremental processing gives average-case speedup for larger models. — [Springer PDF link](https://link.springer.com/content/pdf/10.1007%2Fs10270-008-0089-9.pdf)
  - *qed:* a TGG-like correspondence model (model element ID <-> code span) is the data structure qed needs: generators should emit a trace/source map (qed already has `qed trace` tracing findings in generated code to the model, per the latest commit), and the lifter should update only correspondences touched by the diff.
- **Stevens, P. "Bidirectional Model Transformations in QVT: Semantic Issues and Open Questions." MODELS 2007 (LNCS 4735, pp. 1-15); SoSyM 9:7-20, DOI 10.1007/s10270-008-0109-9.** [SEARCH-VERIFIED; year conflicts across records 2008/2009/2010] Argues MDD transformation languages must express non-bijective transformations; proposes correctness/hippocraticness postulates for "safe" transformations. — [DOI](https://www.doi.org/10.1007/S10270-008-0109-9); [Edinburgh report](https://www.inf.ed.ac.uk/publications/report/1209.html)
  - *qed:* hippocraticness = "if code is already consistent with the model, lifting proposes no patch"; qed should test this on every fixture (regenerate, lift, expect empty patch).
- **Cheney, J., Gibbons, J., McKinna, J., Stevens, P. "On Principles of Least Change and Least Surprise for Bidirectional Transformations." JOT 16(1), 2017, 3:1-31. DOI 10.5381/jot.2017.16.1.a3** (earlier: "Towards a Principle of Least Surprise for Bidirectional Transformations", Bx 2015, CEUR 1396). OA (CC BY-ND). [SEARCH-VERIFIED] Least Change alone cannot determine optimal bx behaviour from the consistency relation; proposes "reasonable behaviour" and continuity (Hölder) formalisations of least surprise. — [Oxford abstract](https://www.cs.ox.ac.uk/publications/publication10915-abstract.html); [PDF](https://groups.inf.ed.ac.uk/bx/2016-JOT-LeastChange.pdf)
  - *qed:* when several model patches explain a code edit (e.g., a changed constant could be a range bound or a rule literal), qed must not silently pick "minimal"; present ranked candidates to the human (or the LLM) and let the gate decide. Small code edits should yield small model patches (a testable continuity property).
- **Benchmarx.** Anjorin, A. et al. "BenchmarX" (EDBT/ICDT Workshops 2014, pp. 82-86); Anjorin, Buchmann, Westfechtel, Diskin, Ko, Leblebici et al. "Benchmarx Reloaded" (Bx 2017); Anjorin, A., Buchmann, T., Westfechtel, B., Diskin, Z., Ko, H.-S., Eramo, R., Hinkel, G., Samimi-Dehkordi, L., Zündorf, A. "Benchmarking bidirectional transformations: theory, implementation, application, and assessment", SoSyM 2020, DOI 10.1007/s10270-019-00752-X (author list beyond Anjorin/Buchmann/Westfechtel/Ko from background knowledge, NOT OPENED). OA manuscript. [SEARCH-VERIFIED] Families-to-Persons case: backward direction is harder because a person may map to parent or child (inherent ambiguity). TTC 2026 extends F2P to concurrent synchronization. — [SoSyM manuscript](https://josh-hs-ko.github.io/manuscripts/SoSyM20.pdf); [TTC 2017 F2P case](https://transformationtoolcontest.github.io/2017/TTC_2017_paper_2.pdf); [TTC 2026 paper](https://ceur-ws.org/Vol-4338/TTC-paper1.pdf)
  - *qed:* add a "lifting benchmark" to `bench/suite.toml` modelled on Benchmarx: scripted code edits per cartridge, expected model patch (or expected refusal), and checks for hippocraticness, PutGet and least surprise.
- **Zhao, J., Zhao, Y., Yao, P., Zeng, F., Zhan, B., Ren, K. "KBX: Verified Model Synchronization via Formal Bidirectional Transformation." arXiv:2404.18771, 2024.** OA, preprint (no peer-reviewed venue listed). [OPENED] Matching-logic BX model, derives BX definitions from unidirectional ones so developers do not write the reverse direction, synchronizer generated with the K framework; UML <-> HCSP case; 82.8% less development effort than hand-writing K specs. — [arXiv](https://arxiv.org/abs/2404.18771)
  - *qed:* closest to qed's "formally checked sync for safety-critical systems"; the idea of *deriving* the reverse direction from the forward generator is directly applicable to qed's deterministic printers (invert printer templates into code parsers).
- **bx-community wiki** (bx-community.wikidot.com): not reached in this pass. [NOT OPENED]

### Inferences
- The formal target for qed's feature is an *edit lens* from code deltas to model patches, with the laws: hippocraticness (no change in, no patch out), PutGet (regenerating from the lifted model reproduces the edited code, else refuse), and a least-surprise policy for ambiguous lifts.
- qed's existing pieces map well: patch grammar = delta language; `qed trace` = correspondence model; Lean gate = consistency check of the lifted model; `gen --check` = drift detector / PutGet check.

### Gaps
- Did not open the bx-community wiki or the BX example repository.
- BiGUL's verification tool (Agda) is from background knowledge, not verified here.

## Model-code co-evolution, drift detection and empirical evidence on editing generated code

### Takeaway
Drift detection between a high-level model and code has a mature basis in reflexion models; recent industrial work shows that even *identifying* manual edits to generated code takes heavy pre-processing. Empirical evidence on *why* developers edit generated code is thin.

### Cited Findings
- **Murphy, G.C., Notkin, D., Sullivan, K. "Software Reflexion Models: Bridging the Gap Between Source and High-Level Models." FSE 1995; journal: "...between Design and Implementation", IEEE TSE 27(4):364-380, 2001, DOI 10.1109/32.917525.** FSE version OA on author page; TSE paywalled. [SEARCH-VERIFIED] Engineer states a high-level model and a mapping to source; tool computes convergences, divergences and absences; applied to NetBSD VM and an Excel reengineering case (RMTool). — [UBC page (FSE 95)](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html)
  - *qed:* the reflexion three-way report (convergent / divergent / absent) is a good presentation format for `qed drift`: per model element, "generated code matches", "code differs (liftable / not liftable)", "code has no model element".
- **Jongeling, R., Bhatambrekar, S., Löfberg, A., Cicchetti, A., Ciccozzi, F., Carlson, J. "Identifying Manual Changes to Generated Code: Experiences from the Industrial Automation Domain." MODELS 2021, pp. 35-45.** OA (MDU PDF). [SEARCH-VERIFIED] Generated code is changed by hand after deployment; first step to restore consistency is identifying those edits, which needed substantial pre-processing; uses higher-order transformations to stay robust to modelling-language changes. — [MODELS 2021 page](https://conf.researchr.org/details/models-2021/models-2021-technical-papers/63/Identifying-Manual-Changes-to-Generated-Code-Experiences-from-the-Industrial-Automat); [MDU PDF](https://www.es.mdu.se/pdf_publications/6253.pdf)
  - *qed:* industrial confirmation that edits to generated code happen in safety-adjacent domains; qed's determinism and canonical formatting make the identification step trivial (regenerate and diff), which is a selling point to state in the paper notes.
- **"How Do Developers Solve Software-engineering Tasks on Model-based Code Generators? An Empirical Study Design." MODELS 2015 (study design; 25 developers, 2 generators).** [SEARCH-VERIFIED only via ResearchGate snippet; authors not confirmed] Notes platform evolution forces developers to modify generated code of individual generation instances ad hoc. — [ResearchGate](https://www.researchgate.net/publication/282348653_How_Do_Developers_Solve_Software-engineering_Tasks_on_Model-based_Code_Generators_An_Empirical_Study_Design)
- **Zhang, W., Herb, M., Cheng, W.C.D., Wagner, M., Jiang, B., Liu, T., Koziolek, A. "Keeping Models and Code in Sync: Roundtrip Engineering for Tactical Domain-Driven Design." arXiv:2608.05612, Aug 2026.** OA preprint. [OPENED] JDomInO: shared metamodel; deterministic forward generation of Java from a DDD model; reverse path reconstructs the domain model from Java code (unit-tested, end-to-end validation pending); proposes the model as context for AI code assistants. Handling of out-of-metamodel edits not described in the abstract. — [arXiv](https://arxiv.org/abs/2608.05612)
  - *qed:* very recent, same architecture (deterministic forward + reverse to metamodel + model as LLM context); a direct comparison point for the paper. Its reverse path is state-based (whole-model reconstruction), which qed can improve on with delta lifting and a formal gate.
- **Allamanis, M., Panthaplackel, S., Yin, P. "Unsupervised Evaluation of Code LLMs with Round-Trip Correctness." arXiv:2402.08699, 2024 (ICML 2024 per background knowledge, NOT OPENED).** OA. [SEARCH-VERIFIED] Evaluates LLMs by describing code then regenerating; includes an editing variant. — [arXiv](https://arxiv.org/abs/2402.08699)
  - *qed:* method for benchmarking an LLM lifter: code edit -> LLM proposes model patch -> regenerate -> compare to edited code (PutGet as an automatic oracle, no human labels).

### Inferences
- qed's deterministic, byte-reproducible generation removes the hardest step reported by Jongeling et al.; the remaining challenge is attribution (which model element owns a code span), which the trace map solves.

### Gaps
- Found no large empirical study quantifying *why* developers (or LLM agents) edit generated code; the MODELS 2015 item is only a study design. Searching "low-code" or "generated code maintenance survey" could find more.
- No study found specifically of LLM coding agents editing generated code and lifting edits back into a model (searched 2024-2026); JDomInO is the closest.

## Translating a code diff into a model change (edit lifting, incremental reverse engineering, bootstrap)

### Takeaway
No source found does general "code diff -> model patch" lifting for behaviour; the pieces exist separately: delta lenses (formal), TGG correspondences (incremental), semantic lifting of low-level model differences to edit operations (model-diff side), and per-feature reverse mappings (FSMLs). qed can combine them because its action language is bounded and its printers are deterministic.

### Cited Findings
- Delta/edit lenses define put on deltas — [Diskin et al. ICMT 2010](https://gsd.uwaterloo.ca/sites/default/files/ICMT10_0.pdf); [Edit lenses, POPL 2012](https://dx.doi.org/10.1145/2103656.2103715)
- Incremental TGG synchronization updates only affected correspondences — [Giese and Wagner, SoSyM 2009](https://link.springer.com/content/pdf/10.1007%2Fs10270-008-0089-9.pdf)
- FSML reverse mappings per framework feature enable iterative RTE and bootstrapping from existing code — [Antkiewicz and Czarnecki 2006](https://gsd.uwaterloo.ca/publications/view/75.html)
- Deriving the reverse direction from a forward definition — [KBX, arXiv 2404.18771](https://arxiv.org/abs/2404.18771)
- Industrial tools reverse-engineer structure only; EA does not synchronize method bodies — [EA user guide](https://sparxsystems.com/enterprise_architect_user_guide/13.5/model_domains/synchronisingcode.html)
- [NOT OPENED, verify] Kehrer, T., Kelter, U., Taentzer, G. "A Rule-Based Approach to the Semantic Lifting of Model Differences in the Context of Model Versioning", ASE 2011 (SiLift): lifts low-level model diffs to user-level edit operations. Relevant for presenting lifted changes as named operations.
- [NOT OPENED, verify] Xiong, Y. et al. "Towards Automatic Model Synchronization from Model Transformations", ASE 2007: derives synchronizers from ATL transformations (UML <-> Java case). Directly relevant to "derive lifter from generator".
- [NOT OPENED] "A New Approach for Reflection of Code Modifications to Model in..." SciTePress 2018 appeared in search; not inspected. — [SciTePress](https://www.scitepress.org/papers/2018/66109/pdf/index.html)

### Inferences
- Proposed qed design (inference, not from a single source): (1) detect drift = regenerate and diff; (2) map each diff hunk to model elements via the trace map; (3) per cartridge, a *structural inverse parser* of the printer's idioms (C/Rust/SV) recognises edits that stay inside the generated idiom (constant changes, guard expressions, added enum literal, added transition) and emits candidate patches; (4) everything else goes to an LLM with the model as context, constrained to the patch grammar; (5) each candidate must pass hippocraticness and PutGet (regenerate reproduces the edited code modulo formatting) and then the Lean gate; (6) non-liftable edits are reported as reflexion-style "divergences" with element IDs.
- Bootstrap from an existing project is the degenerate case (lift from empty model), as in FSML reverse mapping; expect only partial models, so bootstrap output should be a model plus a divergence report.

### Gaps
- No source verified for code-diff-to-model-patch for *behavioural* code (guards/effects); qed may be first. SiLift and Xiong ASE 2007 need opening.

## Version control of models alongside code and review presentation

### Takeaway
Textual models diff and merge with ordinary VCS (Umple's argument); for review, semantic lifting of diffs to named edit operations and reflexion-style agree/disagree summaries are the established presentation forms.

### Cited Findings
- Versioning and merging model and code uniformly as text with existing tools — [Badreddin, Lethbridge, Forward, MODELSWARD 2014](https://www.scitepress.org/Papers/2014/46998/)
- Reflexion models show convergence/divergence/absence between high-level model and code — [Murphy et al. FSE 1995](https://www.cs.ubc.ca/~murphy/papers/rm/fse95.html)
- Concurrent synchronization and conflict resolution tests now part of the F2P benchmark (TTC 2026) — [CEUR Vol-4338 short paper](https://ceur-ws.org/Vol-4338/TTC-short1.pdf); [TTC paper](https://ceur-ws.org/Vol-4338/TTC-paper1.pdf)

### Inferences
- Present a lifted change as: the code diff (what the human/agent did), the proposed model patch in CNL (canonical, `qed fmt`), the before/after Mermaid diagram diff qed already produces, the Lean gate verdict, and the regenerated-code diff (should equal the original edit; any residual is shown). Concurrent edits to model and code in one change set are a concurrent-synchronization problem (TTC 2026 F2P extension) and should be rejected or serialized initially.

### Gaps
- Did not find primary sources on model-aware merge tools (EMF Compare, etc.) within budget.

---

## PAYWALLED / MUST OBTAIN

*Status, 2026-12-10: many items below are now held locally; [`../wanted.md`](../wanted.md) lists what is still missing and [`../../library.md`](../../library.md) what is held.*

- **Hettel, Lawley, Raymond, ICMT 2008 (Springer, LNCS 5063)** — QUT ePrints may have an OA copy; obtain the final version for the formal RTE definitions for partial, non-injective transformations (core of qed's liftability definition). https://link.springer.com/chapter/10.1007/978-3-540-69927-9_3
- **Giese and Wagner, SoSyM 8(1), 2009** — incremental TGG synchronization algorithms and correspondence model design. https://doi.org/10.1007/s10270-008-0089-9
- **Schürr, WG '94, LNCS 903** — original TGG definition. https://doi.org/10.1007/3-540-59071-4_45
- **Murphy, Notkin, Sullivan, IEEE TSE 27(4), 2001** — journal version of reflexion models (FSE 95 version is OA). https://doi.org/10.1109/32.917525
- **Ko, Zan, Hu, PEPM 2016 (ACM)** — BiGUL putback core language; template for a verified lifter. https://doi.org/10.1145/2847538.2847544
- **Hofmann, Pierce, Wagner, "Edit Lenses", POPL 2012 (ACM)** — formal model for diff-to-patch lifting. https://doi.org/10.1145/2103656.2103715
- **Stevens, SoSyM (QVT semantic issues)** — hippocraticness and correctness postulates. https://doi.org/10.1007/s10270-008-0109-9
- **Vlissides, *Pattern Hatching* (1998), Generation Gap chapter** — primary description of the pattern.
- **"Towards Round-Trip Engineering of Code Fragments Embedded in Models", MODELS-C 2022 (ACM)** — White Rose eprint looks OA; obtain to confirm authors and sync-region design. https://dl.acm.org/doi/10.1145/3550356.3561578
- **Kehrer, Kelter, Taentzer, ASE 2011 (SiLift)** and **Xiong et al., ASE 2007** — not opened; semantic lifting of diffs and deriving synchronizers from transformations.
