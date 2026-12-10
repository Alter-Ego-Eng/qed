# Wanted: sources still missing

Revised on 2026-12-10, after the two deliveries sorted that day (see "Received" below). If you get one
of these, keep it under the git-ignored `downloads/` (never commit it), add it to
`../library.md`, remove it here and update the note that cites it. Put new files in
`downloads/to_review/`; they are sorted from there.

## Still to obtain

| Source | Type | Note | Why it matters |
| --- | --- | --- | --- |
| J.-J. Somé, T. Lethbridge, "Enhancing Program Comprehension with Recovered State Models", IWPC 2002 | paper | `reverse_engineering/static_model_recovery.md` | State detection from naming conventions in C/C++ (18b). The 1999 Ottawa report is held and covers the approach; the IWPC paper adds the state-variable definition graph. |
| B. Fluri, H. C. Gall, "Classifying Change Types for Qualifying Change Couplings", ICPC 2006 | paper | `model_diff_visualisation.md` | The change-type taxonomy with significance levels. |
| S. A. Bohner, R. S. Arnold, *Software Change Impact Analysis*, IEEE CS Press, 1996 | book | `impact_and_risk.md` | Standard definitions (starting, estimated and actual impact sets; precision and recall of impact analysis). |
| Any published evaluation of the Tessl Framework (spec-as-source generator) | paper | `benchmarks_sota_frameworks.md` | The docs, changelog and blog reviews contain no effectiveness data. |
| I. Beschastnikh, Y. Brun, S. Schneider, M. Sloan, M. D. Ernst, "Leveraging Existing Instrumentation to Automatically Infer Invariant-Constrained Models" (Synoptic), ESEC/FSE 2011 | paper | `reverse_engineering/automata_learning_conformance.md` | The Synoptic paper itself; only its 4-page tool demonstration is held (with CSight and Texada). Author copy likely free. |
| A. Kalohia, "Leveraging Generative AI for Extracting Business Requirements from Legacy COBOL and PL/I Code", SSRN | paper | `reverse_engineering/llm_code_to_model.md` | Free with registration. |

Low priority, for citation only when the paper is written: Schürr's TGG paper (WG '94,
LNCS 903); the TSE 2001 version of reflexion models (the FSE 1995 version is held); Sneed and
Erdos (IWPC 1996); CBMC (TACAS 2004; the 2006 user manual is held); Vlissides' *Pattern
Hatching* (1998); ISO/IEC 19506 (the OMG KDM text is free); Hainaut et al., DEXA 1998 (his
2002 book and the INFORSID 1998 paper are held); Kung et al. 1994; Sen and Mall 2016; Knor et
al. 1998; Jiresal et al. 2011; van den Brand et al. (BENEVOL 2008).

## Received on 2026-12-10

Sorted into `downloads/` and listed in `../library.md`:

- From this list: Tretmans (LNCS 4949), Lee and Yannakakis (IEEE TC 1994), Black Box Checking
  (the FORTE/PSTV 1999 version, complete), GK-tail (ICSE 2008), Tomte (FMSD 2015), Howar and
  Steffen (in the LNCS 11026 volume, held whole).
- Author copies the research notes pointed to: Hettel et al. (ICMT 2008), Smeenk et al. (ICFEM
  2015), Schuts et al. (BENEVOL 2024), MINT (EMSE 2016), the ASML interface-protocol paper
  (SoSyM 2020), the TCP (CAV 2016) and SSH (SPIN 2017) learning case studies, Foster et al.'s
  lenses (TOPLAS 2007), the least-change paper (JOT), Benchmarx (SoSyM 2020), the BiGUL lecture
  notes, the code-fragment round-trip paper (MODELS-C 2022), Somé and Lethbridge's 1999 report,
  Hainaut's database reverse engineering book.
- More of Lee and Yannakakis (fault detection, the survey, real-time minimisation, machine
  decomposition, protocol interoperability), L# (arXiv and TACAS 2022), and recent LLM work on
  specifications, verification, architecture recovery and business rules (35 papers).
- A new topic, C verification with Frama-C: the ACSL 1.24 reference, the Frama-C 33 user manual
  and plug-in guide, the *Guide to Software Verification with Frama-C* (2024), Almeida et al.'s
  *Rigorous Software Development*, and four papers. No note covers it yet: it bears on the C
  cartridge (`c-embedded`), which could emit ACSL contracts from the model's rules for Frama-C
  to prove.

Second delivery, the same day: Walkinshaw et al. (STVR 2008), Tomte at ICTAC 2015 (conference
and full versions), Vaandrager's "Model Learning" (CACM 2017), Schuts et al. (iFM 2016), the
MoDisco journal paper (IST 2014), Cosentino et al. (WCRE 2013), CSight (ICSE 2014), the
Synoptic tool demonstration, Pei et al. (ICML 2023), Börger on the ASM method, Al-Fedaghi
(2022), and the PCODA 2008 workshop report (not BENEVOL 2008: van den Brand et al. are still
missing).

Set aside in `downloads/duplicates/` (see `downloads/INDEX.md`): copies of papers already held,
other editions, two incomplete e-book downloads, and five unrelated files picked up by keyword
searches ("FRAMA", "rigorous").
