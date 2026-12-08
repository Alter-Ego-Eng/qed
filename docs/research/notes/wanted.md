# Wanted: sources still missing

Revised on 2026-12-08, after the user obtained most of the earlier list. Everything else the
five topic notes cite as **[full text, local copy]** is held locally, git-ignored, under
`downloads/`, as listed in `../library.md`. If you get one of the items below, keep it there
too (never commit it) and update the corresponding note.

| Source | Note | Why it matters |
| --- | --- | --- |
| Furnas. *Generalized Fisheye Views.* CHI 1986, doi:10.1145/22627.22342 | `model_diff_visualisation.md` | The original focus+context degree-of-interest function, for "show the changed element plus its typed neighbourhood". |
| Fluri, Gall. *Classifying Change Types for Qualifying Change Couplings.* ICPC 2006 | `model_diff_visualisation.md` | The change-type taxonomy with significance levels that Change Distilling (TSE 2007, held) reuses; the full table and the rationale for each level would seed qed's per-verb significance table. |
| Bohner, Arnold. *Software Change Impact Analysis.* IEEE CS Press, 1996 (book) | `impact_and_risk.md` | The standard definitions (starting impact set, estimated and actual impact sets, precision and recall of impact analysis) to use when reporting qed's impact listing. |
| IEC 60812:2018, *Failure modes and effects analysis (FMEA and FMECA)* (standard) | `impact_and_risk.md` | The normative FMEA text for qed's safety-critical audience, including its current position on RPN versus severity-first ranking (Stamatis 2003, held, covers the older practice). |
| Gulacsik. *The Impact of Color-Coded Uncertainty on Understanding and Decision-Making.* MSc thesis, University of Washington, 2019 | `impact_and_risk.md` | Numbers versus colour codes in decisions; only a search snippet was seen. |
| Farrag. *The Productivity-Reliability Paradox* (arXiv 2605.01160), full text | `benchmarks_sota_frameworks.md` | The only reported multi-month Spec Kit pilot; only the abstract was read. |
| **Reverse engineering and round trip (added 2026-12-08)**: the 33 sources in the table "Sources to obtain" of [`../reverse-engineering.md`](../reverse-engineering.md#sources-to-obtain-paywalled). High priority: Broy et al., *Model-Based Testing of Reactive Systems* (LNCS 3472, book); Steffen, Howar, Merten, *Introduction to Active Automata Learning from a Practical Perspective* (LNCS 6659); Hofmann, Pierce, Wagner, *Edit Lenses* (POPL 2012); Giese, Wagner (SoSyM 2009); Xiong et al. (ASE 2007); Cassel et al. (FAoC 2016); the Tomte papers (FMSD 2015, ICTAC 2015); Said, Quante, Koschke (EMSE 2020); COBRAIN (ACM 2025); Pnueli, Siegel, Singerman, *Translation Validation* (TACAS 1998) | `reverse-engineering.md` | The design of `qed lift` and `qed recover`: conformance test suites, learning with data guards, edit lenses, translation validation. Free author copies exist for several others (listed there): fetch those first |
| Any published evaluation of the Tessl Framework (spec-as-source generator) | `benchmarks_sota_frameworks.md` | The docs, changelog and blog reviews (held) contain no effectiveness data. |
