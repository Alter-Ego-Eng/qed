# Reference library

Standards, books and papers that maintainers keep locally (in the git-ignored
`downloads/` folder, sorted into `standards/`, `books/`, `papers/`, `slides/` and `web/`).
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

