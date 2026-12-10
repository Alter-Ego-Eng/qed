# Wanted: sources still missing

Only what is not yet held; what is held is listed in [`../library.md`](../library.md). Revised
on 2026-12-10. If you get one of these, put it in `downloads/to_review/` (git-ignored, never
committed); once it is sorted into the library, it is removed here and the note that cites it
is updated.

## Still to obtain

| Source | Type | Note | Why it matters |
| --- | --- | --- | --- |
| J.-J. Somé, T. Lethbridge, "Enhancing Program Comprehension with Recovered State Models", IWPC 2002 (not their 1999 Ottawa report) | paper | `reverse_engineering/static_model_recovery.md` | State detection from naming conventions in C/C++ and the state-variable definition graph (18b). |
| B. Fluri, H. C. Gall, "Classifying Change Types for Qualifying Change Couplings", ICPC 2006 | paper | `model_diff_visualisation.md` | The change-type taxonomy with significance levels. |
| S. A. Bohner, R. S. Arnold, *Software Change Impact Analysis*, IEEE CS Press, 1996 | book | `impact_and_risk.md` | Standard definitions (starting, estimated and actual impact sets; precision and recall of impact analysis). |
| Any published evaluation of the Tessl Framework (spec-as-source generator) | paper | `benchmarks_sota_frameworks.md` | The docs, changelog and blog reviews contain no effectiveness data. |
| I. Beschastnikh, Y. Brun, S. Schneider, M. Sloan, M. D. Ernst, "Leveraging Existing Instrumentation to Automatically Infer Invariant-Constrained Models" (Synoptic), ESEC/FSE 2011 (the full paper, not the tool demonstration) | paper | `reverse_engineering/automata_learning_conformance.md` | Log-based model inference with mined invariants. Author copy likely free. |
| A. Kalohia, "Leveraging Generative AI for Extracting Business Requirements from Legacy COBOL and PL/I Code", SSRN | paper | `reverse_engineering/llm_code_to_model.md` | LLM extraction of requirements from legacy code. Free with registration. |

## Low priority

For citation only, when the paper is written:

- A. Schürr, "Specification of Graph Translators with Triple Graph Grammars", WG '94, LNCS 903
- G. Murphy, D. Notkin, K. Sullivan, reflexion models, IEEE TSE 27(4), 2001 (the journal version)
- H. Sneed, K. Erdos, "Extracting business rules from source code", IWPC 1996
- E. Clarke, D. Kroening, F. Lerda, CBMC, TACAS 2004 (the paper, not the user manual)
- J. Vlissides, *Pattern Hatching: Design Patterns Applied*, Addison-Wesley, 1998
- ISO/IEC 19506:2012 (KDM), only if the ISO wording is needed (the OMG KDM text is free)
- J.-L. Hainaut et al., constraint recovery from programs, DEXA 1998
- Kung et al. 1994 (C++ object state behaviour by symbolic execution); Sen and Mall 2016 (Java)
- Knor, Trausmuth, Weidl 1998 (C/C++ state machine reengineering by pattern matching)
- Jiresal et al. 2011 (statechart extraction)
- M. van den Brand, A. Serebrenik, D. van Zeeland, "Extraction of state machines of legacy C code with Cpp2XMI", BENEVOL 2008
