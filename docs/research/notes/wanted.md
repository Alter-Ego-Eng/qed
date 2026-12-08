# Wanted: sources still missing

Revised on 2026-12-08. If you get one of these, keep it under the git-ignored `downloads/`
(never commit it), add it to `../library.md`, remove it here and update the note that cites it.

## Still to obtain

| Source | Type | Note | Why it matters |
| --- | --- | --- | --- |
| Y. Xiong, D. Liu, Z. Hu, H. Zhao, M. Takeichi, H. Mei, "Towards Automatic Model Synchronization from Model Transformations", ASE 2007 | paper | `reverse-engineering.md` | Deriving the lifter from the forward generator (step 18a). |
| F. Aarts et al., Tomte papers: *Formal Methods in System Design* 46(1), 2015; ICTAC 2015 | papers | `reverse-engineering.md` | Automatic abstraction refinement for integer thresholds, the baseline for using the model as the learner's mapper (18c). |
| B. Fluri, H. C. Gall, "Classifying Change Types for Qualifying Change Couplings", ICPC 2006 | paper | `model_diff_visualisation.md` | The change-type taxonomy with significance levels. |
| S. A. Bohner, R. S. Arnold, *Software Change Impact Analysis*, IEEE CS Press, 1996 | book | `impact_and_risk.md` | Standard definitions (starting, estimated and actual impact sets; precision and recall of impact analysis). |
| IEC 60812:2018, *Failure modes and effects analysis (FMEA and FMECA)* | standard | `impact_and_risk.md` | The normative FMEA text. |
| Any published evaluation of the Tessl Framework (spec-as-source generator) | paper | `benchmarks_sota_frameworks.md` | The docs, changelog and blog reviews contain no effectiveness data. |
| N. Walkinshaw, K. Bogdanov, S. Ali, M. Holcombe, *Software Testing, Verification and Reliability* 18(2), 2008 | paper | `reverse-engineering.md` | "The user names states, the tool finds transitions" (18b). |
| C. de la Higuera, *Grammatical Inference*, Cambridge University Press, 2010 | book | `reverse-engineering.md` | Passive learning (RPNI, EDSM, k-tails) behind mining from traces (18b). |
| F. Howar, B. Steffen, "Active Automata Learning in Practice", LNCS 11026, 2018 | chapter | `reverse-engineering.md` | Updated industrial lessons on learning (18c). |
| D. Lee, M. Yannakakis, "Testing finite-state machines: state identification and verification", *IEEE Trans. Computers* 43(3), 1994 | paper | `reverse-engineering.md` | Adaptive distinguishing sequences, the oracle that unblocked the Océ case (18c). |
| D. Peled, M. Vardi, M. Yannakakis, "Black Box Checking", FORTE 1999 / *J. Automata, Languages and Combinatorics* 2002 | paper | `reverse-engineering.md` | Learning interleaved with checking of model properties (18c). |
| J. Tretmans, "Model Based Testing with Labelled Transition Systems", LNCS 4949, 2008 | chapter | `reverse-engineering.md` | ioco, for services and nondeterministic targets (18c). |
| D. Lorenzoli, L. Mariani, M. Pezzè, GK-tail, ICSE 2008 | paper | `reverse-engineering.md` | EFSM inference with Daikon guards (18b). |
| P. Stevens, "Bidirectional model transformations in QVT", *SoSyM* 9, 2010 | paper | `reverse-engineering.md` | Hippocraticness and the correctness postulates of a lifter. |
| H.-S. Ko, T. Zan, Z. Hu, BiGUL, PEPM 2016 | paper | `reverse-engineering.md` | A verified putback: template for a lifter checked in Lean. |
| J.-J. Somé, T. Lethbridge, IWPC 2002 | paper | `reverse-engineering.md` | State detection from naming conventions in C/C++ (18b). |
| G. Necula, "Translation validation for an optimizing compiler", PLDI 2000 | paper | `reverse-engineering.md` | Practical translation validation (proving each generation run). |
| BNP Paribas, "LLM-Assisted Retro-Documentation for Legacy COBOL Applications in Banking", ACM (doi:10.1145/3786170.3788390) | paper | `reverse-engineering.md` | Industrial fidelity of LLM documentation from code. |
| K. Siala, K. Lano, LLM plus abstraction rules for UML from code (venue to find) | paper | `reverse-engineering.md` | LLM against rule-based class extraction. |

The low-priority items of the table "Sources to obtain" in
[`../reverse-engineering.md`](../reverse-engineering.md#sources-to-obtain-paywalled) (seminal
papers for citation only: Angluin 1987, TTT, Chow, Fujiwara, Ammons, Perracotta, Schürr's TGG,
the TSE version of reflexion models, Sneed and Erdos, CBMC, *Pattern Hatching*, ISO/IEC 19506)
are needed only when the paper is written.
