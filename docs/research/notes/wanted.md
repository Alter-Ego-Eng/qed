# Wanted: sources still missing

Revised on 2026-12-08. If you get one of these, keep it under the git-ignored `downloads/`
(never commit it), add it to `../library.md`, remove it here and update the note that cites it.

## Still to obtain

| Source | Type | Note | Why it matters |
| --- | --- | --- | --- |
| F. Aarts et al., Tomte papers: *Formal Methods in System Design* 46(1), 2015; ICTAC 2015 | papers | `reverse-engineering.md` | Automatic abstraction refinement for integer thresholds, the baseline for using the model as the learner's mapper (18c). |
| B. Fluri, H. C. Gall, "Classifying Change Types for Qualifying Change Couplings", ICPC 2006 | paper | `model_diff_visualisation.md` | The change-type taxonomy with significance levels. |
| S. A. Bohner, R. S. Arnold, *Software Change Impact Analysis*, IEEE CS Press, 1996 | book | `impact_and_risk.md` | Standard definitions (starting, estimated and actual impact sets; precision and recall of impact analysis). |
| Any published evaluation of the Tessl Framework (spec-as-source generator) | paper | `benchmarks_sota_frameworks.md` | The docs, changelog and blog reviews contain no effectiveness data. |
| N. Walkinshaw, K. Bogdanov, S. Ali, M. Holcombe, *Software Testing, Verification and Reliability* 18(2), 2008 | paper | `reverse-engineering.md` | "The user names states, the tool finds transitions" (18b). |
| F. Howar, B. Steffen, "Active Automata Learning in Practice", LNCS 11026, 2018 | chapter | `reverse-engineering.md` | Updated industrial lessons on learning (18c). |
| D. Lee, M. Yannakakis, "Testing finite-state machines: state identification and verification", *IEEE Trans. Computers* 43(3), 1994 | paper | `reverse-engineering.md` | Adaptive distinguishing sequences, the oracle that unblocked the Océ case (18c). |
| D. Peled, M. Vardi, M. Yannakakis, "Black Box Checking", FORTE 1999 / *J. Automata, Languages and Combinatorics* 7(2), 2002 (only the first page was received) | paper | `reverse-engineering.md` | Learning interleaved with checking of model properties (18c). |
| J. Tretmans, "Model Based Testing with Labelled Transition Systems", LNCS 4949, 2008 | chapter | `reverse-engineering.md` | ioco, for services and nondeterministic targets (18c). |
| D. Lorenzoli, L. Mariani, M. Pezzè, GK-tail, ICSE 2008 | paper | `reverse-engineering.md` | EFSM inference with Daikon guards (18b). |
| J.-J. Somé, T. Lethbridge, IWPC 2002 | paper | `reverse-engineering.md` | State detection from naming conventions in C/C++ (18b). |

The low-priority items of the table "Sources to obtain" in
[`../reverse-engineering.md`](../reverse-engineering.md#sources-to-obtain-paywalled) still
missing (seminal papers for citation only: Schürr's TGG paper (WG '94), the TSE 2001 version of
reflexion models, Sneed and Erdos (IWPC 1996), CBMC (TACAS 2004), Vlissides' *Pattern Hatching*,
ISO/IEC 19506, Kung et al. 1994, Sen and Mall 2016, Knor et al. 1998, Jiresal et al. 2011,
van den Brand et al. 2008) are needed only when the paper is written.
