# Reference library

Standards, books and papers that maintainers keep locally (in the git-ignored
`downloads/` folder, sorted into `standards/`, `manuals/`, `books/`, `papers/`, `slides/` and `web/`).
**The files are never committed**; this page lists the references so that
anyone can obtain them. What qed takes from them is in the [topic notes](README.md).

## Standards

| Reference | Link |
| --- | --- |
| OMG, *Action Language for Foundational UML (Alf)*, v1.1, formal/17-07-04, July 2017 | https://www.omg.org/spec/ALF/1.1/ |
| Model Driven Solutions, *Alf v1.1 Language Reference Guide*, November 2018 (corrected) | https://modeldriven.com/wp-content/uploads/2024/06/Alf-v1.1-Language-Reference-Guide.pdf |
| OMG, *Semantics of a Foundational Subset for Executable UML Models (fUML)*, v1.5, formal/21-03-01, February 2021 | https://www.omg.org/spec/FUML/1.5/ |
| OMG, *Unified Modeling Language (UML)*, v2.5.1, formal/17-12-05, December 2017 | https://www.omg.org/spec/UML/2.5.1/ |
| OMG, *UML Profile for MARTE*, v1.3, formal/24-06-03, June 2024 | https://www.omg.org/spec/MARTE/ |
| OMG, *Systems Modeling Language (SysML)*, v2.0, Part 1: Language Specification, formal/26-03-02, March 2026 | https://www.omg.org/spec/SysML/ |
| OMG, *SysML* v2.0, Part 2: SysML v1 to SysML v2 Transformation, formal/26-03-03, March 2026 | https://www.omg.org/spec/SysML/ |
| IEC 60812:2018, *Failure modes and effects analysis (FMEA and FMECA)*, as UNE-EN IEC 60812:2018 (English text) | Not free (IEC/national bodies) |
| American Bureau of Shipping, *Guidance Notes on Failure Mode and Effects Analysis (FMEA) for Classification*, 2015 (updated 2018) | Free from ABS |
| P. Baudin et al., *ACSL: ANSI/ISO C Specification Language*, version 1.24, CEA-List and Inria (CC BY 4.0) | https://frama-c.com/html/acsl.html |

## Tool manuals

| Reference | Link |
| --- | --- |
| L. Correnson et al., *Frama-C User Manual*, Frama-C 33.0 (Arsenic), CEA-List, 2026 (CC BY-SA 4.0) | https://frama-c.com/html/documentation.html |
| J. Signoles et al., *Frama-C Plug-in Development Guide*, Frama-C 33.0 (Arsenic), CEA-List, 2026 (CC BY-SA 4.0) | https://frama-c.com/html/documentation.html |

## Books

| Reference | Notes |
| --- | --- |
| S. J. Mellor, M. J. Balcer, *Executable UML: A Foundation for Model-Driven Architecture*, Addison-Wesley, 2002 | Model compilers, action language |
| D. Milićev, *Model-Driven Development with Executable UML*, Wiley (Wrox), 2009 | Executable semantics for information systems |
| A. Kleppe, J. Warmer, W. Bast, *MDA Explained: The Model Driven Architecture: Practice and Promise*, Addison-Wesley, 2003, ISBN 0-321-19442-X | PIM/PSM, transformation definitions |
| M. Brambilla, J. Cabot, M. Wimmer, *Model-Driven Software Engineering in Practice*, 2nd ed., Morgan & Claypool, 2017 | MDE textbook |
| B. Selic, S. Gérard, *Modeling and Analysis of Real-Time and Embedded Systems with UML and MARTE*, Morgan Kaufmann, 2014 | Profile design, NFP, allocation |
| B. C. Pierce, *Types and Programming Languages*, MIT Press, 2002 | Typing relations, soundness |
| B. C. Pierce (ed.), *Advanced Topics in Types and Programming Languages*, MIT Press, 2005 | |
| M. Voelter et al., *DSL Engineering: Designing, Implementing and Using Domain-Specific Languages*, dslbook.org, 2013 | Donationware: http://dslbook.org |
| D. H. Stamatis, *Failure Mode and Effect Analysis: FMEA from Theory to Execution*, 2nd ed., ASQ Quality Press, 2003 | Severity, occurrence, detection; RPN and its pitfalls |
| M. Broy, B. Jonsson, J.-P. Katoen, M. Leucker, A. Pretschner (eds.), *Model-Based Testing of Reactive Systems: Advanced Lectures*, LNCS 3472, Springer, 2005 | Conformance test suites (W, Wp, UIO, ADS), ioco, automata learning: step 18c |
| D. Lo, S.-C. Khoo, J. Han, C. Liu (eds.), *Mining Software Specifications: Methodologies and Applications*, CRC Press, 2011 | Specification mining (automata, rules, invariants): step 18b |
| H. Balzert, *Lehrbuch der Softwaretechnik: Basiskonzepte und Requirements Engineering*, 3rd ed., Spektrum, 2009 (German) | Requirements engineering textbook |
| C. de la Higuera, *Grammatical Inference: Learning Automata and Grammars*, Cambridge University Press, 2010 | Passive learning (RPNI, EDSM, k-tails): step 18b |
| J. Vlissides, J. Coplien, N. Kerth (eds.), *Pattern Languages of Program Design 2*, Addison-Wesley, 1996 | Pattern catalogue (not *Pattern Hatching*) |
| A. Bennaceur, R. Hähnle, K. Meinke (eds.), *Machine Learning for Dynamic Software Analysis: Potentials and Limits*, LNCS 11026, Springer, 2018 | Holds Howar and Steffen, "Active Automata Learning in Practice", and Neider et al.'s learning benchmarks: step 18c |
| N. Kosmatov, V. Prevosto, J. Signoles (eds.), *Guide to Software Verification with Frama-C*, Springer, 2024 | Deductive verification, value analysis and runtime checks of C: contracts for the C cartridge |
| J. B. Almeida, M. J. Frade, J. S. Pinto, S. Melo de Sousa, *Rigorous Software Development: An Introduction to Program Verification*, 2nd ed., Springer UTiCS (first edition 2011, also held) | Hoare logic, ACSL and Frama-C, SPARK |
| J.-L. Hainaut, *Introduction to Database Reverse Engineering*, University of Namur, 2002 | Free from the author; implicit constraints recovered from programs |
| A. Bove, L. S. Barbosa, A. Pardo, J. S. Pinto (eds.), *Language Engineering and Rigorous Software Development*, LerNet ALFA Summer School 2008, LNCS 5520, Springer, 2009 | Tutorial lectures |
| D. Fisman, G. Roşu (eds.), *TACAS 2022*, Part I, LNCS 13243, Springer, 2022 | Holds the published L# paper (Vaandrager et al.) |
| T. Higashino (ed.), *OPODIS 2004*, LNCS 3544, Springer, 2005 | Holds Lee, Liu, Yannakakis, "Protocol System Integration, Interface and Interoperability" (interface-preserving minimisation) |
| A. Zaidman, A. Hamou-Lhadj, O. Greevy, D. Röthlisberger (eds.), *PCODA 2008: Program Comprehension through Dynamic Analysis*, TU Delft report TUD-SERG-2008-036 | Execution traces as sequence diagrams, feature location (not BENEVOL 2008) |

## Papers

| Reference | Open version |
| --- | --- |
| L. de Moura, S. Ullrich, "The Lean 4 Theorem Prover and Programming Language (System Description)", CADE-28, LNCS 12699, Springer, 2021 | https://doi.org/10.1007/978-3-030-79876-5_37 |
| N. E. Fuchs, R. Schwitter, "Attempto Controlled English (ACE)", CLAW 96, KU Leuven, 1996 | https://arxiv.org/abs/cmp-lg/9603003 |
| N. E. Fuchs, K. Kaljurand, T. Kuhn, "Attempto Controlled English for Knowledge Representation", Reasoning Web 2008, LNCS 5224, Springer, 2008 | https://doi.org/10.1007/978-3-540-85658-0_3 |
| E. Planas, J. Cabot, C. Gómez, "Lightweight and static verification of UML executable models", Computer Languages, Systems & Structures 46:66–90, 2016 | https://doi.org/10.1016/j.cl.2016.07.002 |
| E. Posse, J. Dingel, "An executable formal semantics for UML-RT", Software & Systems Modeling, 2014 | https://doi.org/10.1007/s10270-014-0399-z |
| H. H. Hansen, J. Ketema, B. Luttik, M. R. Mousavi, J. van de Pol, "Towards model checking executable UML specifications in mCRL2", Innovations in Systems and Software Engineering 6:83–90, 2010 | https://doi.org/10.1007/s11334-009-0116-1 |
| G. Graw, P. Herrmann, "Transformation and Verification of Executable UML Models", ENTCS 101:3–24, 2004 | https://doi.org/10.1016/j.entcs.2004.09.006 |
| P. Peñil, J. Medina, H. Posadas, E. Villar, "Generating heterogeneous executable specifications in SystemC from UML/MARTE models", Innovations in Systems and Software Engineering 6:65–71, 2010 | https://doi.org/10.1007/s11334-009-0105-4 |
| J. L. Risco-Martín, J. M. de la Cruz, S. Mittal, B. P. Zeigler, "eUDEVS: Executable UML with DEVS Theory of Modeling and Simulation", SIMULATION 85:750, 2009 | SAGE |
| T. Buchmann, "Prodeling with the Action Language for Foundational UML", ENASE 2017 | https://doi.org/10.5220/0006353602630270 |
| S. Motogna, I. Lazăr, B. Pârv, "Developing Executable UML Components Based on fUML and Alf", book chapter 14, IGI Global, 2015 | https://doi.org/10.4018/978-1-4666-6359-6.ch014 |
| F. Bedini, R. Maschotta, A. Wichmann, A. Zimmermann, "An fUML extension simplifying executable UML models implemented for a C++ execution engine", TU Ilmenau, 2017 (venue to confirm) | |
| M.-F. Wendland, "Towards Executable UML Interactions based on fUML", 2017 (venue to confirm) | |
| A. Karaulov, A. Strabykin, "Constraint-based Optimizations of Executable UML Models", 2009 (venue to confirm) | |
| F. Lu, K. Yang et al., "Application of Executable UML Technology for Verification of Armored Vehicle Information System Model", Applied Mechanics and Materials 602–605:1324–1328, 2014 | https://doi.org/10.4028/www.scientific.net/AMM.602-605.1324 |
| M. Kindahl, review of *Types and Programming Languages*, ACM SIGACT News 37(4), December 2006 | |
| D. Harel, "Statecharts: a visual formalism for complex systems", Science of Computer Programming 8(3):231–274, 1987 | https://doi.org/10.1016/0167-6423(87)90035-9 |
| B. Rumpe, "Executable Modeling with UML — A Vision or a Nightmare?", IRMA 2002 | https://arxiv.org/abs/1409.6597 |
| S. Guermazi, J. Tatibouet, A. Cuccuru, S. Dhouib, S. Gérard, E. Seidewitz, "Executable Modeling with fUML and Alf in Papyrus: Tooling and Experiments", EXE workshop, 2015 (year to confirm) | |
| J. Malm, F. Ciccozzi, J. Gustafsson, B. Lisper, J. Skoog, "Static Flow Analysis of the Action Language for Foundational UML", ETFA 2016 (year to confirm) | |
| E. Seidewitz, *Programming in UML: An Introduction to fUML and Alf*, tutorial slides, OMG Executable UML Information Day, 2011 | |

### Model differencing and review (steps 12 and 14)

| Reference | Open version |
| --- | --- |
| D. Ohst, M. Welle, U. Kelter, "Differences between versions of UML diagrams", ESEC/FSE 2003 | https://doi.org/10.1145/940071.940102 |
| B. Fluri, M. Würsch, M. Pinzger, H. Gall, "Change Distilling: Tree Differencing for Fine-Grained Source Code Change Extraction", IEEE TSE 33(11), 2007 | https://doi.org/10.1109/TSE.2007.70731 |
| P. Brosch, G. Kappel, P. Langer, M. Seidl, K. Wieland, M. Wimmer, "An Introduction to Model Versioning", SFM 2012, LNCS 7320 | https://doi.org/10.1007/978-3-642-30982-3_10 |
| D. Archambault, H. Purchase, B. Pinaud, "Animation, Small Multiples, and the Effect of Mental Map Preservation in Dynamic Graphs", IEEE TVCG 17(4), 2011 | https://doi.org/10.1109/TVCG.2010.78 |
| K. Misue, P. Eades, W. Lai, K. Sugiyama, "Layout adjustment and the mental map", J. Visual Languages and Computing 6(2), 1995 | https://doi.org/10.1006/jvlc.1995.1010 |
| T. Baum, K. Schneider, A. Bacchelli, "Associating working memory capacity and code change ordering with code review performance", Empirical Software Engineering 24(4), 2019 | https://doi.org/10.1007/s10664-018-9676-8 |
| V.-G. Dulcă, I. Avram, *Diagram merging and diffing in the context of online IDEs*, Diplomarbeit, TU Wien, 2022 | https://repositum.tuwien.at |
| G. W. Furnas, "Generalized Fisheye Views", CHI 1986 | https://doi.org/10.1145/22627.22342 |
| B. Fluri, H. C. Gall, M. Pinzger, "Fine-Grained Analysis of Change Couplings", SCAM 2005 | |
| B. Fluri, M. Würsch, E. Giger, H. C. Gall, "Analyzing the co-evolution of comments and source code", Software Quality Journal 17(4), 2009 | https://doi.org/10.1007/s11219-009-9075-x |
| H. C. Gall, B. Fluri, M. Pinzger, "Change Analysis with Evolizer and ChangeDistiller", IEEE Software 26(1), 2009 | |
| B. Fluri et al., "A Retrospective of ChangeDistiller", IEEE TSE, 2025 (author version) | |
| G. A. Oliva, M. A. Gerosa, "Change Coupling Between Software Artifacts: Learning from Past Changes", chapter 11 of *The Art and Science of Analyzing Software Data*, Morgan Kaufmann, 2015 | |
| S. Levin, A. Yehudai, "Boosting Automatic Commit Classification Into Maintenance Activities By Utilizing Source Code Changes", PROMISE 2017 | |
| S. Levin, A. Yehudai, "The Co-Evolution of Test Maintenance and Code Maintenance Through the Lens of Fine-Grained Semantic Changes", ICSME 2017 | |

### Change impact and risk (step 14)

| Reference | Open version |
| --- | --- |
| L. C. Briand, Y. Labiche, L. O'Sullivan, M. M. Sówka, "Automated impact analysis of UML models", JSS 79(3):339–352, 2006 | https://doi.org/10.1016/j.jss.2005.05.001 |
| S. Lehnert, "A taxonomy for software change impact analysis", IWPSE-EVOL 2011 | https://doi.org/10.1145/2024445.2024454 |
| S. Lehnert, *A review of software change impact analysis*, TU Ilmenau, 2011 | urn:nbn:de:gbv:ilm1-2011200618 |
| S. Lehnert, Q. Farooq, M. Riebisch, "Rule-based Impact Analysis for Heterogeneous Software Artifacts", CSMR 2013 | https://doi.org/10.1109/CSMR.2013.30 |
| A. Goknil, I. Kurtev, K. van den Berg, "A Rule-Based Change Impact Analysis Approach in Software Architecture for Requirements Changes", 2016 | https://arxiv.org/abs/1608.02757 |
| A. Tajmoradi, C. Knieke, S. Lawrenz, A. Rausch, "Evaluation of Change Impact Analysis Tools in a Real-World Case Study" (year to confirm) | |
| N. Kama, S. Basri, "Considering Partially Developed Artifacts in Change Impact Analysis Implementation", Journal of Software 9(8), 2014 | |
| Y. Wang, J. Zhang, Y. Fu, "Rule-Based Change Impact Analysis Method in Software Development", ICCIA 2017 | |
| F. Déhoulé, L. Badri, M. Badri, "A Change Impact Analysis Model for Aspect Oriented Programs" (year to confirm) | |
| J. S. O'Neal, *Analyzing the impact of changing software requirements: a traceability-based methodology*, PhD thesis, Louisiana State University, 2003 | https://repository.lsu.edu |
| A. Mockus, D. M. Weiss, "Predicting risk of software changes", Bell Labs Technical Journal 5(2), 2000 | https://doi.org/10.1002/bltj.2229 |
| L. A. Cox Jr., "What's Wrong with Risk Matrices?", Risk Analysis 28(2), 2008 | https://doi.org/10.1111/j.1539-6924.2008.01030.x |
| G. Gulacsik, *The Impact of Color-Coded Uncertainty on Understanding and Decision-Making*, MSc thesis, University of Washington, 2019 | |
| E. Cardinaels et al., "Navigating Through the Noise: The Effect of Color-Coded Performance Feedback on Decision Making", SSRN 4688492 (year to confirm) | https://ssrn.com/abstract=4688492 |

### Repair and diagnostics (step 13)

| Reference | Open version |
| --- | --- |
| A. V. Aho, T. G. Peterson, "A Minimum Distance Error-Correcting Parser for Context-Free Languages", SIAM J. Comput. 1(4), 1972 | https://doi.org/10.1137/0201022 |
| M. G. Burke, G. A. Fisher, "A Practical Method for LR and LL Syntactic Error Diagnosis and Recovery", ACM TOPLAS 9(2), 1987 | https://doi.org/10.1145/22719.22720 |
| D. Kim, J. Nam, J. Song, S. Kim, "Automatic Patch Generation Learned from Human-Written Patches", ICSE 2013 | https://doi.org/10.1109/ICSE.2013.6606626 |
| H. Seo, C. Sadowski, S. Elbaum, E. Aftandilian, R. Bowdidge, "Programmers' Build Errors: A Case Study (at Google)", ICSE 2014 | https://research.google/pubs/pub42184/ |
| B. A. Becker et al., "Fix the First, Ignore the Rest: Dealing with Multiple Compiler Error Messages", SIGCSE 2018 | https://doi.org/10.1145/3159450.3159453 |
| B. A. Becker et al., "Compiler Error Messages Considered Unhelpful", ITiCSE-WGR 2019 | https://doi.org/10.1145/3344429.3372508 |
| T. Dy, M. M. Rodrigo, "A Detector for Non-literal Java Errors", Koli Calling 2010 | https://doi.org/10.1145/1930464.1930485 |
| T. Dy, *Helping the Compiler Help You*, slides, 2012 (the MSc thesis itself, Ateneo de Manila University, 2011, is not held) | https://archium.ateneo.edu/theses-dissertations/162 |
| A. Salmon, K. Hammer et al., "Debugging Without Error Messages", 2025 | https://arxiv.org/abs/2501.05706 |
| M. Sulír, J. Porubän, S. Chodarev, "Local Software Buildability across Java Versions (Registered Report)", 2024 | https://arxiv.org/abs/2408.11544 |
| N. Meng, *Empirical Studies on Bugs*, lecture slides, Virginia Tech, 2016 | |
| M. Le-Anh, C. C. Le, T. N. Nguyen et al., "Enhancing Program Repair with Specification Guidance and Intermediate Behavioral Signals", 2026 | https://arxiv.org/abs/2604.11770 |

### Reverse engineering and round trip (step 18)

| Reference | Open version |
| --- | --- |
| A. Grosche, B. Igel, O. Spinczyk, "Transformation- and Pattern-based State Machine Mining from Embedded C Code", ICSOFT 2020 | https://www.scitepress.org/Papers/2020/97698/97698.pdf |
| W. Said, J. Quante, R. Koschke, "Towards Interactive Mining of Understandable State Machine Models from Embedded Software", MODELSWARD 2018 | https://www.scitepress.org/PublishedPapers/2018/65935/65935.pdf |
| W. Said, J. Quante, R. Koschke, "Mining understandable state machine models from embedded code", Empirical Software Engineering 25, 2020 | https://doi.org/10.1007/s10664-020-09865-0 |
| J. Quante, R. Koschke, "Dynamic object process graphs", Journal of Systems and Software 81(4), 2008 | https://doi.org/10.1016/j.jss.2007.06.005 |
| Chiranjeevi B S, S. Chimalakonda, "LLM Vs Rule-Based: The COBRAIN Tool and An Empirical Study on Extracting Business Rules from COBOL", ACM, 2025 | https://doi.org/10.1145/3756681.3756982 |
| B. Steffen, F. Howar, M. Merten, "Introduction to Active Automata Learning from a Practical Perspective", SFM 2011, LNCS 6659 | |
| S. Cassel, F. Howar, B. Jonsson, B. Steffen, "Active learning for extended finite state machines", Formal Aspects of Computing 28(2), 2016 | https://doi.org/10.1007/s00165-016-0355-5 |
| F. Aarts, P. Fiterău-Broştean, H. Kuppens, F. Vaandrager, "Learning Nondeterministic Register Automata Using Mappers", slides, MBSD colloquium, Radboud University, 2015 | |
| M. Hofmann, B. C. Pierce, D. Wagner, "Edit Lenses", POPL 2012 | https://doi.org/10.1145/2103656.2103715 |
| Z. Diskin, Y. Xiong, K. Czarnecki, "From State- to Delta-Based Bidirectional Model Transformations: the Asymmetric Case", Journal of Object Technology 10(1), 2011 | https://doi.org/10.5381/jot.2011.10.1.a6 |
| Y. Xiong et al., "From Bidirectional Model Transformation to Model Synchronization", ENTCS, 2009 | |
| H. Giese, R. Wagner, "Incremental Model Synchronization with Triple Graph Grammars", MoDELS 2006, LNCS 4199 | |
| H. Giese, R. Wagner, "From model transformation to incremental bidirectional model synchronization", SoSyM 8(1), 2009 | https://doi.org/10.1007/s10270-008-0089-9 |
| J. Greenyer, S. Pook, J. Rieke, "Preventing Information Loss in Incremental Model Synchronization by Reusing Elements", ECMFA 2011 | |
| A. Pnueli, M. Siegel, E. Singerman, "Translation Validation", TACAS 1998, LNCS 1384 | https://doi.org/10.1007/BFb0054170 |
| L. Zuck, A. Pnueli, Y. Fang, B. Goldberg, "Translation and Run-Time Validation of Optimized Code", ENTCS 70(4), 2002 | https://doi.org/10.1016/S1571-0661(04)80584-X |
| L. Zuck et al., "Translation and Run-Time Validation of Loop Transformations", Formal Methods in System Design 27, 2005 | |
| G. Ammons, R. Bodík, J. R. Larus, "Mining Specifications", POPL 2002 | |
| J. Yang, D. Evans, D. Bhardwaj, T. Bhat, M. Das, "Perracotta: Mining Temporal API Rules from Imperfect Traces", ICSE 2006 (with slides by T. Xia, 2006) | |
| G. Reger, H. Barringer, D. Rydeheard, "Automata-based Pattern Mining from Imperfect Traces", ACM SIGSOFT SEN, 2015 | Manchester Research Explorer |
| J. C. Corbett et al., "Bandera: Extracting Finite-state Models from Java Source Code", ICSE 2000 | |
| G. C. Murphy, D. Notkin, K. Sullivan, "Software Reflexion Models: Bridging the Gap between Source and High-Level Models", FSE 1995 | |
| I. Pashov, M. Riebisch, "Using Feature Modeling for Program Comprehension and Software Architecture Recovery", ECBS 2004 | |
| N. Walkinshaw, K. Bogdanov, M. Holcombe, "Identifying State Transitions and their Functions in Source Code" (year to confirm, about 2006) | |
| N. Walkinshaw, K. Bogdanov, "Automated Comparison of State-Based Software Models in Terms of Their Language and Structure", ACM TOSEM 22(2), 2013 | https://doi.org/10.1145/2430545.2430549 |
| O. O. Adesina, T. C. Lethbridge, S. S. Somé et al., "Improving Formal Analysis of State Machines with Particular Emphasis on And-Cross Transitions", accepted manuscript, 2017 | |
| A. J. Mooij, J. Ketema, S. Klusener, M. Schuts, "Reducing Code Complexity through Code Refactoring and Model-Based Rejuvenation", 2020 | |
| H. A. Siala, K. Lano, "Leveraging LLMs for Abstracting UML and OCL Representations from Java and Python Programs", JSS preprint (year to confirm, about 2025) | |
| M. Latreche et al. (BNP Paribas), "LLM-Assisted Retro-Documentation for Legacy COBOL Applications in Banking", ACM | https://doi.org/10.1145/3786170.3788390 |
| D. Angluin, "Learning Regular Sets from Queries and Counterexamples", Information and Computation 75, 1987 | |
| M. Isberner, F. Howar, B. Steffen, "The TTT Algorithm: A Redundancy-Free Approach to Active Automata Learning", RV 2014 | |
| M. Isberner, F. Howar, B. Steffen, "Learning register automata: from languages to program structures", Machine Learning, 2014 | https://doi.org/10.1007/s10994-013-5419-7 |
| S. Cassel et al., "A succinct canonical register automaton model", JLAMP 84, 2015 | |
| B. K. Aichernig, M. Tappler, "Probabilistic black-box reachability checking (extended version)", Formal Methods in System Design 54, 2019 | https://doi.org/10.1007/s10703-019-00333-0 |
| J. Moerman, *Nominal Techniques and Black Box Testing for Automata Learning*, PhD thesis, Radboud University, 2019 | |
| M. Tappler, *Learning-Based Testing in Networked Environments in the Presence of Timed and Stochastic Behaviour*, PhD thesis, TU Graz, 2019 | |
| T. S. Chow, "Testing Software Design Modeled by Finite-State Machines", IEEE TSE 4(3), 1978 | |
| S. Fujiwara, G. v. Bochmann, F. Khendek, M. Amalou, A. Ghedamsi, "Test selection based on finite state models", IEEE TSE, 1991 | |
| C. de la Higuera, *Grammatical inference*, slides, PASCAL bootcamp, Marseille | |
| Y. Xiong, D. Liu, Z. Hu, H. Zhao, M. Takeichi, H. Mei, "Towards Automatic Model Synchronization from Model Transformations", ASE 2007 | |
| P. Stevens, "Bidirectional model transformations in QVT: semantic issues and open questions", SoSyM 9, 2010 | https://doi.org/10.1007/s10270-008-0109-9 |
| H.-S. Ko, T. Zan, Z. Hu, "BiGUL: A Formally Verified Core Language for Putback-Based Bidirectional Programming", PEPM 2016 | |
| E. Kindler, R. Wagner, *Triple Graph Grammars: Concepts, Extensions, Implementations, and Application Scenarios*, tech. report tr-ri-07-284, University of Paderborn, 2007 | |
| J. Greenyer, E. Kindler, "Comparing relational model transformation technologies: implementing QVT with Triple Graph Grammars", SoSyM 9, 2010 | https://doi.org/10.1007/s10270-009-0121-8 |
| H. Ehrig, F. Hermann et al., "Propagation of constraints along model transformations using triple graph grammars and borrowed context", JVLC 24, 2013 | |
| F. Hermann, H. Ehrig, F. Orejas et al., "Formal analysis of model transformations based on triple graph grammars", MSCS 24(4), 2014 | https://doi.org/10.1017/S0960129512000370 |
| H. Giese, S. Hildebrandt, L. Lambers, "Bridging the gap between formal semantics and implementation of triple graph grammars", SoSyM 13, 2014 | https://doi.org/10.1007/s10270-012-0247-y |
| F. Hermann, H. Ehrig, F. Orejas, K. Czarnecki et al., "Model synchronization based on triple graph grammars: correctness, completeness and invertibility", SoSyM 14, 2015 | https://doi.org/10.1007/s10270-012-0309-1 |
| L. Fritsche, J. Kosiol, A. Schürr et al., "Avoiding unnecessary information loss: correct and efficient model synchronization based on triple graph grammars", STTT, 2020 | https://doi.org/10.1007/s10009-020-00588-7 |
| G. C. Necula, "Translation Validation for an Optimizing Compiler", PLDI 2000 | |
| E. Clarke, D. Kroening, *ANSI-C Bounded Model Checker User Manual*, CMU, 2006 | |
| J. Tretmans, "Model Based Testing with Labelled Transition Systems", in *Formal Methods and Testing*, LNCS 4949, 2008 | https://doi.org/10.1007/978-3-540-78917-8_1 (Radboud repository copy held) |
| D. Lee, M. Yannakakis, "Testing finite-state machines: state identification and verification", IEEE Trans. Computers 43(3), 1994 | |
| M. Yannakakis, D. Lee, "Testing Finite State Machines: Fault Detection", JCSS 50, 1995 (scan; text by OCR) | |
| D. Lee, M. Yannakakis, "Principles and methods of testing finite state machines: a survey", Proc. IEEE 84(8), 1996 | |
| M. Yannakakis, D. Lee, "An Efficient Algorithm for Minimizing Real-Time Transition Systems", FMSD 11, 1997 | |
| D. Lee, M. Yannakakis, "Closed partition lattice and machine decomposition", IEEE Trans. Computers 51(2), 2002 | |
| D. Peled, M. Y. Vardi, M. Yannakakis, "Black Box Checking", FORTE/PSTV 1999 | |
| F. Aarts, B. Jonsson, J. Uijen, F. Vaandrager, "Generating models of infinite-state communication protocols using regular inference with abstraction" (Tomte), FMSD 46, 2015 | https://doi.org/10.1007/s10703-014-0216-x |
| F. Vaandrager, B. Garhewal, J. Rot, T. Wißmann, "A New Approach for Active Automata Learning Based on Apartness" (L#), TACAS 2022 | https://arxiv.org/abs/2107.05419 |
| S. Ali, H. Sun, Y. Zhao, "Model Learning: A Survey on Foundation, Tools and Applications", 2019 | https://arxiv.org/abs/1901.01910 |
| D. Neider, R. Smetsers, F. Vaandrager, H. Kuppens, "Benchmarks for Automata Learning and Conformance Testing", LNCS 11026, 2018 | Radboud author copy |
| W. Smeenk, J. Moerman, F. Vaandrager, D. N. Jansen, "Applying Automata Learning to Embedded Control Software", ICFEM 2015, LNCS 9407 | Radboud author copy |
| P. Fiterău-Broştean, R. Janssen, F. Vaandrager, "Combining Model Learning and Model Checking to Analyze TCP Implementations", CAV 2016 | Radboud author copy |
| P. Fiterău-Broştean, T. Lenaerts, E. Poll, J. de Ruiter, F. Vaandrager, P. Verleg, "Model Learning and Model Checking of SSH Implementations", SPIN 2017 | Radboud author copy |
| F. Aarts, J. de Ruiter, E. Poll, "Formal models of bank cards for free", SECTEST 2013 | |
| J. de Ruiter, E. Poll, "Protocol State Fuzzing of TLS Implementations", USENIX Security 2015 | https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/de-ruiter |
| Y. Zardari, *Learning Fresh-Register Automata*, MSc dissertation, Trinity College Dublin, 2020 | |
| B. Hooimeijer, M. Geilen, J. F. Groote, D. Hendriks, R. Schiffelers, "Constructive Model Inference: Model Learning for Component-based Software Architectures", ICSOFT 2022 | SciTePress |
| K. Aslam, L. Cleophas, R. Schiffelers, M. van den Brand, "Interface protocol inference to aid understanding legacy software components", SoSyM 19, 2020 | https://doi.org/10.1007/s10270-020-00809-2 |
| M. Schuts, J. Hooman, M. Alonso, "Combining Static and Dynamic Techniques for Refactoring Industrial FSMs in C++", BENEVOL 2024 | CEUR |
| D. Lorenzoli, L. Mariani, M. Pezzè, "Automatic Generation of Software Behavioral Models" (GK-tail), ICSE 2008 | |
| N. Walkinshaw, K. Bogdanov, "Inferring Finite-State Models with Temporal Constraints", ASE 2008 | |
| N. Walkinshaw, K. Bogdanov, M. Holcombe, S. Salahuddin, "Improving dynamic software analysis by applying grammar inference principles", JSME 20, 2008 | |
| N. Walkinshaw, R. Taylor, J. Derrick, "Inferring Extended Finite State Machine Models from Software Executions" (MINT), EMSE 21, 2016 | White Rose author copy |
| N. Walkinshaw, G. Fraser, "Uncertainty-Driven Black-Box Test Data Generation", ICST 2017 | White Rose author copy |
| C. Lemieux, D. Park, I. Beschastnikh, "General LTL Specification Mining" (Texada), ASE 2015 | |
| M. D. Ernst et al., "The Daikon system for dynamic detection of likely invariants", SCP 69, 2007 | |
| D. C. DuVarney, S. P. Iyer, "C Wolf – A Toolset for Extracting Models from C Programs", FORTE 2002, LNCS 2529 | |
| S. S. Somé, T. C. Lethbridge, "State Oriented Program Comprehension in legacy distributed telecommunication systems", University of Ottawa, 1999 (the report behind IWPC 2002) | https://www.site.uottawa.ca/~tcl/papers/somestates99/SomeStates99.pdf |
| J. Henrard, D. Roland, V. Englebert, J.-M. Hick, J.-L. Hainaut, "Outils d'analyse de programmes pour la rétro-conception de bases de données", INFORSID 1998 (French) | UNamur research portal |
| H. Bruneliere, F. Madiot, "How to Deal With Your IT Legacy? Reverse Engineering with MoDisco", EclipseCon 2010 | HAL |
| T. Hettel, M. Lawley, K. Raymond, "Model Synchronisation: Definitions for Round-Trip Engineering", ICMT 2008, LNCS 5063 | QUT ePrints |
| M. Antkiewicz, K. Czarnecki, "Framework-Specific Modeling Languages with Round-Trip Engineering", MoDELS 2006 | |
| T. C. Lethbridge et al., "Merging Modeling and Programming using Umple", ISoLA 2016 | Author preprint |
| T. Greifenberg et al., "A Comparison of Mechanisms for Integrating Handwritten and Generated Code for Object-Oriented Programming Languages", MODELSWARD 2015 | https://arxiv.org/abs/1509.04498 |
| R. Jongeling et al., "Identifying manual changes to generated code: Experiences from the industrial automation domain", MODELS 2021 (year to confirm) | |
| V. Guana, E. Stroulia, "How Do Developers Solve Software-engineering Tasks on Model-based Code Generators? An Empirical Study Design", HuFaMo 2015 | |
| S. Almutairi, A. Zolotas, D. Kolovos, "Towards Round-Trip Engineering of Code Fragments Embedded in Models", MODELS-C 2022 | White Rose author copy |
| W. Zhang, M. Herb et al., "Keeping Models and Code in Sync: Roundtrip Engineering for Tactical Domain-Driven Design", 2026 | https://arxiv.org/abs/2608.05612 |
| J. N. Foster, M. B. Greenwald, J. T. Moore, B. C. Pierce, A. Schmitt, "Combinators for Bidirectional Tree Transformations", TOPLAS 29(3), 2007 | |
| J. Cheney, J. Gibbons, J. McKinna, P. Stevens, "On principles of Least Change and Least Surprise for bidirectional transformations", JOT 16(1), 2017 (year to confirm) | JOT (CC BY-ND) |
| Z. Hu, H.-S. Ko, "Principles and Practice of Bidirectional Programming in BiGUL", BX summer school 2016 lecture notes | https://zhenjiang888.github.io/pub/bxschool16.pdf |
| A. Anjorin et al., "Benchmarking Bidirectional Transformations: Theory, Implementation, Application, and Assessment" (Benchmarx), SoSyM 19, 2020 | Author manuscript |
| T. Buchmann, "The Families to Persons Case Revisited: A BXtendDSL Solution with Concurrent Model Synchronization", TTC at STAF 2026 | CEUR |
| J. Zhao, Y. Zhao et al., "KBX: Verified Model Synchronization via Formal Bidirectional Transformation", 2024 | https://arxiv.org/abs/2404.18771 |
| S. Mimram, C. Di Giusto, "A Categorical Theory of Patches", 2013 | https://arxiv.org/abs/1311.3903 |
| D. Lee, C. Liu, M. Yannakakis, "Protocol System Integration, Interface and Interoperability", OPODIS 2004 (in the proceedings above) | |
| J. Geist, T. Meade, S. Zhang, Y. Jin, "Improving FSM State Enumeration Performance for Hardware Security with RECUT and REFSM-SAT", 2023 | https://arxiv.org/abs/2311.10273 |
| Q. Shi, X. Xu, X. Zhang, "Extracting Protocol Format as State Machine via Controlled Static Loop Analysis", 2023 | https://arxiv.org/abs/2305.13483 |
| N. Walkinshaw, K. Bogdanov, S. Ali, M. Holcombe, "Automated discovery of state transitions and their functions in source code", STVR 18(2), 2008 | https://doi.org/10.1002/stvr.380 |
| F. Aarts, P. Fiterău-Broştean, H. Kuppens, F. Vaandrager, "Learning Register Automata with Fresh Value Generation" (Tomte), ICTAC 2015 (conference and full versions) | Radboud author copy |
| F. Vaandrager, "Model Learning", Communications of the ACM 60(2), 2017 | https://doi.org/10.1145/2967606 |
| M. Schuts, J. Hooman, F. Vaandrager, "Refactoring of Legacy Software using Model Learning and Equivalence Checking: an Industrial Experience Report", iFM 2016, LNCS 9681 | Radboud author copy |
| I. Beschastnikh, J. Abrahamson, Y. Brun, M. D. Ernst, "Synoptic: Studying Logged Behavior with Inferred Models", ESEC/FSE 2011 tool demonstration | |
| I. Beschastnikh, Y. Brun, M. D. Ernst, A. Krishnamurthy, "Inferring Models of Concurrent Systems from Logs of Their Behavior with CSight", ICSE 2014 | |
| H. Bruneliere, J. Cabot, G. Dupé, F. Madiot, "MoDisco: a Model Driven Reverse Engineering Framework", Information and Software Technology 56(8), 2014 | HAL hal-00972632 |
| V. Cosentino, J. Cabot, P. Albert, P. Bauquel, J. Perronnet, "Extracting Business Rules from COBOL: A Model-Based Framework", WCRE 2013 | HAL hal-00869235 |
| E. Börger, "The Abstract State Machines Method for High-Level System Design and Analysis", 2007 (BCS-FACS lecture) | Author copy |
| S. Al-Fedaghi, "State-Based Behavior Modeling in Software and Systems Engineering", IJCSNS 22(5), 2022 | https://arxiv.org/abs/2205.07018 |

### LLMs, specifications and verification (steps 18 and 19)

| Reference | Open version |
| --- | --- |
| H. Wei et al., "Unleashing the Power of LLM to Infer State Machine from the Protocol Implementation", 2024 | https://arxiv.org/abs/2405.00393 |
| M. Zhang et al., "Automated Extraction of Protocol State Machines from 3GPP Specifications with Domain-Informed Prompts and LLM Ensembles", 2025 | https://arxiv.org/abs/2510.14348 |
| K. Liu, D. Chakraborty, A. Liggesmeyer, A. Zeller, "Synthesizing Precise Protocol Specs from Natural Language for Effective Test Generation", 2025 | https://arxiv.org/abs/2511.17977 |
| R. Meng, M. Mirchev, M. Böhme, A. Roychoudhury, "Large Language Model guided Protocol Fuzzing", NDSS 2024 | NDSS |
| M. Endres, S. Fakhoury, S. Chakraborty, S. K. Lahiri, "Can Large Language Models Transform Natural Language Intent into Formal Method Postconditions?", FSE 2024 | https://arxiv.org/abs/2310.01831 |
| S. K. Lahiri, "Evaluating LLM-driven User-Intent Formalization for Verification-Aware Languages", FMCAD 2024 | https://arxiv.org/abs/2406.09757 |
| H. Wu, C. Barrett, N. Narodytska, "Lemur: Integrating Large Language Models in Automated Program Verification", ICLR 2024 | https://arxiv.org/abs/2310.04870 |
| C. Sun, Y. Sheng, O. Padon, C. Barrett, "Clover: Closed-Loop Verifiable Code Generation", 2023 | https://arxiv.org/abs/2310.17807 |
| L. Ma et al., "SpecGen: Automated Generation of Formal Program Specifications via Large Language Models", 2024 | https://arxiv.org/abs/2401.08807 |
| C. Wen et al., "Enchanting Program Specification Synthesis by Large Language Models using Static Analysis and Program Verification" (AutoSpec), CAV 2024 | https://arxiv.org/abs/2404.00762 |
| C. Sun et al., "ClassInvGen: Class Invariant Synthesis using Large Language Models", 2025 | https://arxiv.org/abs/2502.18917 |
| M. R. Akhond, S. Chakraborty, G. Uddin, "LLM For Loop Invariant Generation and Fixing: How Far Are We?", 2025 | https://arxiv.org/abs/2511.06552 |
| C. Yang et al., "AutoVerus: Automated Proof Generation for Rust Code", 2024 | https://arxiv.org/abs/2409.13082 |
| A. Agarwal et al., "Verus-SpecGym: An Agentic Environment for Evaluating Specification Autoformalization", 2026 | https://arxiv.org/abs/2605.26457 |
| D. Wang et al., "VerusEval: Evaluating LLM-Generated Verus Specifications Beyond Verifier Acceptance", 2026 | https://arxiv.org/abs/2610.26464 |
| J. Tafese, M. Hooshyar, S. Bayless, N. Feng, A. Gurfinkel, "Verifiable Checks for Business Rule Consistency", FMCAD 2026 | https://arxiv.org/abs/2608.00396 |
| J. Qiu et al., "Tenspiler: A Verified-Lifting-Based Compiler for Tensor Operations", ECOOP 2024 | https://arxiv.org/abs/2404.18249 |
| S. Bhatia, J. Qiu, N. Hasabnis, S. A. Seshia, A. Cheung, "Verified Code Transpilation with LLMs", 2024 | https://arxiv.org/abs/2406.03003 |
| M. Shiraishi, Y. Cao, T. Shinagawa, "SmartC2Rust: Iterative, Feedback-Driven C-to-Rust Translation via Large Language Models for Safety and Equivalence", 2024 | https://arxiv.org/abs/2409.10506 |
| R. Bairi et al., "CodePlan: Repository-level Coding using LLMs and Planning", 2023 | https://arxiv.org/abs/2309.12499 |
| M. Allamanis, S. Panthaplackel, P. Yin, "Unsupervised Evaluation of Code LLMs with Round-Trip Correctness", ICML 2024 | https://arxiv.org/abs/2402.08699 |
| F. Liu et al., "Beyond Functional Correctness: Exploring Hallucinations in LLM-Generated Code", 2024 | https://arxiv.org/abs/2404.00971 |
| K. Maharaj et al., "ETF: An Entity Tracing Framework for Hallucination Detection in Code Summaries", 2024 | https://arxiv.org/abs/2410.14748 |
| A. Hatahet, C. Knieke, A. Rausch, "Generating Software Architecture Description from Source Code using Reverse Engineering and Large Language Model", 2025 | https://arxiv.org/abs/2511.05165 |
| R. Pan, B. Mao, T. Ma, Z. Ling, "ArchAgent: Scalable Legacy Software Architecture Recovery with LLMs", 2026 | https://arxiv.org/abs/2601.13007 |
| Y. Zhang, C. Liu, Y. Sun, "Semantic-Enhanced Automatic Refinement of Architecture Recovery Results Using LLMs", 2026 | https://arxiv.org/abs/2607.23774 |
| O. Baryshnikov, A. M. Alekseev, "Query2Diagram: Answering Developer Queries with UML Diagrams", 2026 | https://arxiv.org/abs/2604.23816 |
| M. Rahmanian, A. Sami, Y. Yu, "Large Language Models for Software Engineering Diagrams: A Systematic Review of UML and ER modelling", 2026 | https://arxiv.org/abs/2607.26100 |
| A. Mancas, M. Ammam, H. Ali, "Towards Automated Domain Model Extraction from Source Code using Heuristics and Open-Source LLMs", 2026 | https://arxiv.org/abs/2608.12228 |
| J. Liang, P. Liang, C. Wang, "UML Class Diagram Evaluation and Repair Strategies based on LLMs", 2026 | https://arxiv.org/abs/2608.28800 |
| A. Korn, J. Bartel, M. Unterbusch, A. Vogelsang, "On the Viability of Requirements Generation From Code: An Experience Report", 2026 | https://arxiv.org/abs/2606.25550 |
| G. Agrawal et al., "From Code to Requirements: Agentic Reverse Engineering of Business Rules at Enterprise Scale", 2026 | https://arxiv.org/abs/2609.22719 |
| S. N. Ahmed, M. Galib, "AgentModernize: Preserving Business Logic in Legacy Modernization with Multi-Agent LLMs and Behavioral Specification Graphs", 2026 | https://arxiv.org/abs/2605.17535 |
| H. Lin et al., "CoSTAR: Data Synthesis-Driven Constraint-Aware COBOL Section Summarization for Legacy System Modernization", 2026 | https://arxiv.org/abs/2609.11332 |
| T. Hatano, T. Ishio, J. Okada, Y. Sakata, K. Inoue, "Extraction of Conditional Statements for Understanding Business Rules", IWESEP 2014 | |
| K. Pei, D. Bieber, K. Shi, C. Sutton, P. Yin, "Can Large Language Models Reason about Program Invariants?", ICML 2023 | https://proceedings.mlr.press/v202/pei23a.html |

### C verification and rigorous development

| Reference | Open version |
| --- | --- |
| F. Kirchner, N. Kosmatov, V. Prevosto, J. Signoles, B. Yakobowski, "Frama-C: A software analysis perspective", Formal Aspects of Computing 27, 2015 | https://doi.org/10.1007/s00165-014-0326-7 (preprint also held) |
| P. Baudin et al., "The dogged pursuit of bug-free C programs: the Frama-C software analysis platform", CACM 64(8), 2021 | https://doi.org/10.1145/3470569 |
| R. A. Busquim e Silva et al., "Formal Verification With Frama-C: A Case Study in the Space Software Domain", IEEE Trans. Reliability, 2016 (year to confirm) | |
| O. Nguena Timo, G. Langelier, "Test Data Generation for Cyclic Executives with CBMC and Frama-C: A Case Study", ENTCS 320, 2016 | |
| N. K. Singh, M. Lawford, T. S. E. Maibaum, A. Wassyng, "A formal approach to rigorous development of critical systems", JSEP 33, 2021 | https://doi.org/10.1002/smr.2334 |
| P. Arcaini et al., "Rigorous development process of a safety-critical system: from ASM models to Java code", STTT 19, 2017 | https://doi.org/10.1007/s10009-015-0394-x |
| A. Zündorf, "From Use Cases to Code: Rigorous Software Development with UML", tutorial abstract, ESEC/FSE 2001 (2 pages) | |
| I. D. Cottam, "The Rigorous Development of a System Version Control Program", IEEE TSE 10(2), 1984 | |

### Benchmarks and spec-driven tools (step 16)

| Reference | Open version |
| --- | --- |
| S. E. Farrag, "The Productivity-Reliability Paradox: Specification-Driven Governance for AI-Augmented Software Development", 2026 | https://arxiv.org/abs/2605.01160 |
| R. Just, D. Jalali, M. D. Ernst, "Defects4J: A Database of Existing Faults to Enable Controlled Testing Studies for Java Programs", ISSTA 2014 | https://doi.org/10.1145/2610384.2628055 |
| B. Hill, "Specification Artifacts in Open-Source Pull Request Workflows Do Not Reduce Defects", ESEM 2026 (LIPIcs) | LIPIcs.ESEM.2026.84 |
| B. Böckeler, "Understanding Spec-Driven-Development: Kiro, spec-kit, and Tessl", martinfowler.com, 2025 | https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html |
| Tessl, documentation for agents (`llms.txt`, `llms-full.txt`), 2026 | https://docs.tessl.io/llms.txt |
| S. Maple, *Navigating AI Native Development*, Tessl white paper (year to confirm) | |
| Enact, "Spec Kit vs Kiro vs Tessl", 2026; CodeMySpec, "Tessl Review 2026"; EasySpecs, "EasySpecs vs Tessl", 2026 (vendor blog posts) | |

