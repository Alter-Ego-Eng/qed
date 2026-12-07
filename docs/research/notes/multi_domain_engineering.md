# LLMs Producing Engineering Artifacts Beyond Software (2020–2026), and UML Profiles as a Multi-Domain Extension Mechanism

Scope note: every source tagged **[opened]** had its arXiv abstract page, HTML full text, conference page, or PDF fetched during this research (December 2026). Sources tagged **[NOT opened, search snippet only]** were seen only in search-result summaries; treat their claims as unverified leads. Where only the abstract was opened, the notes say so, and figures not in the abstract are not reported.

---

## Q1. Hardware (HDL): VerilogEval, RTLLM, RTLCoder, VeriGen, AutoChip, assertion generation, HLS/Chisel intermediate languages. Do LLMs do better through a higher-level IR than raw HDL? What error types appear?

### Takeaway
Raw Verilog is the language LLMs handle best today, mainly because it has the most training data. A 2026 cross-IR study found that the choice of representation matters more than the choice of model: simulation pass rates ranged from 3% to 88% across IRs but varied less than 1.25x across models within one IR. "Higher-level" IRs help only when (a) the model has enough data for them, or (b) a deterministic tool (an HLS compiler, a Chisel elaborator) does the lowering and a compile/simulate feedback loop repairs errors. The consistent lever across papers is a tool-in-the-loop feedback cycle (compiler, simulator, or formal checker), which matches qed's "LLM proposes, deterministic checker gates, deterministic generator lowers" design.

### Cited Findings

**Benchmarks and models (primary papers, all [opened] at abstract level)**
- **VerilogEval: Evaluating Large Language Models for Verilog Code Generation.** Mingjie Liu, Nathaniel Pinckney, Brucek Khailany, Haoxing Ren (NVIDIA). 2023, ICCAD 2023 (invited). 156 problems from HDLBits, ranging from combinational circuits to complex FSMs. Functional correctness is checked by comparing transient simulation outputs with a golden reference. Supervised fine-tuning on LLM-generated synthetic problem/code pairs improved Verilog generation. The page notes that the GPT-4 numbers in Table II of an earlier version were wrong. — [arXiv 2309.07544](https://arxiv.org/abs/2309.07544)
- **RTLLM: An Open-Source Benchmark for Design RTL Generation with Large Language Model.** Yao Lu, Shang Liu, Qijun Zhang, Zhiyao Xie. ASP-DAC 2024. It evaluates three progressive goals: syntax, functionality, and design quality. It also criticizes prior work for using small, author-chosen designs and for checking only correctness. A "self-planning" prompting technique significantly boosts GPT-3.5. — [arXiv 2308.05345](https://arxiv.org/abs/2308.05345)
- **RTLCoder: Outperforming GPT-3.5 in Design RTL Generation with Our Open-Source Dataset and Lightweight Solution.** Shang Liu, Wenji Fang, Yao Lu, Qijun Zhang, Hongce Zhang, Zhiyao Xie. LAD 2024 (arXiv revised to v5 in 2025). A 7B model with an open RTL dataset beats GPT-3.5 on all representative RTL benchmarks and beats GPT-4 on VerilogEval-Machine. — [arXiv 2312.08617](https://arxiv.org/abs/2312.08617)
- **VeriGen: A Large Language Model for Verilog Code Generation.** Shailja Thakur, Baleegh Ahmad, Hammond Pearce, Benjamin Tan, Brendan Dolan-Gavitt, Ramesh Karri, Siddharth Garg. 2023, arXiv preprint (later in ACM TODAES per community knowledge; not confirmed on the page). A fine-tuned CodeGen-16B scores 1.1% higher overall than GPT-3.5-turbo and produces 41% more syntactically correct Verilog than its pre-trained base. Training data came from GitHub and Verilog textbooks. — [arXiv 2308.00708](https://arxiv.org/abs/2308.00708)
- **AutoChip: Automating HDL Generation Using LLM Feedback.** Shailja Thakur, Jason Blocklove, Hammond Pearce, Benjamin Tan, Siddharth Garg, Ramesh Karri. 2023/2024, arXiv. Compiler errors and simulation/debug messages from Icarus Verilog are fed back to the LLM without a human in the loop. Adding compiler-tool context yielded "24.20% more accurate Verilog" on HDLBits. — [arXiv 2311.04887](https://arxiv.org/abs/2311.04887)

**Assertion generation and formal verification**
- **AssertLLM: Generating and Evaluating Hardware Verification Assertions from Design Specifications via Multi-LLMs.** Wenji Fang, Mengming Li, Min Li, Zhiyuan Yan, Shang Liu, Hongce Zhang, Zhiyao Xie. 2024 (v4 dated February 2026), arXiv cs.AR. It takes whole specification documents as input and runs three phases, each with a customized LLM: structural-spec extraction, signal-definition mapping, and assertion generation. On a design with 23 I/O signals, 89% of generated assertions were syntactically and functionally correct. The abstract does not name the formal tool used. — [arXiv 2402.00386](https://arxiv.org/abs/2402.00386)
- **(Security) Assertions by Large Language Models.** Rahul Kande, Hammond Pearce, Benjamin Tan, Brendan Dolan-Gavitt, Shailja Thakur, Ramesh Karri, Jeyavijayan Rajendran. IEEE Transactions on Information Forensics and Security, 2024. It studies LLM generation of SystemVerilog security assertions from natural-language prompts and code comments, with a benchmark of real designs and golden reference assertions. Quantitative results were not on the abstract page. — [arXiv 2306.14027](https://arxiv.org/abs/2306.14027)

**Higher-level IRs (HLS, Chisel) vs raw HDL**
- **From Natural Language to Silicon: The Representation Bottleneck in LLM Hardware Design.** Weimin Fu, Zeng Wang, Minghao Shao, Johann Knechtel, Ozgur Sinanoglu, Ramesh Karri, Muhammad Shafique, Xiaolong Guo. April 2026, arXiv cs.AR. [opened, HTML full text]. — [arXiv 2604.17097](https://arxiv.org/abs/2604.17097), [HTML](https://arxiv.org/html/2604.17097v1)
  - Simulation pass rates range from 3% to 88% across IRs and vary less than 1.25x across models within an IR. The authors call this the "representation bottleneck."
  - Per-IR simulation pass rates after lowering (Claude / Gemini / GPT): Verilog 87.6/82.7/85.6; VHDL 77.2/78.0/70.9; Chisel 85.4/81.1/69.5; Bluespec 66.1/80.3/70.2; PyMTL3 73.2/68.4/69.6; HLS C 10.0/3.1/3.5.
  - The "accessibility–competence paradox": the IRs easiest for non-experts (HLS C, PyMTL3) give the worst LLM results. The authors attribute this to training-data scarcity, not to abstraction level.
  - HLS C's poor result is attributed mainly to interface mismatch: HLS-generated start/done handshakes and memory-bus protocols don't fit standard RTL testbenches.
  - Failures by pipeline stage, rather than a syntax/semantic taxonomy. Retention at IR lowering: Verilog 100%, HLS C 98.7%, VHDL 81.5%, Bluespec 73.6%, Chisel 68.3%, PyMTL3 60.6%. Simulation retention after lowering: 70–85%. FPGA synthesis retention: 83–100%.
  - Repair rescue rates (up to two rounds): PyMTL3 41%, Verilog 33%, VHDL/Chisel/Bluespec 10–22%, HLS C under 2%.
  - On iCE40, LLM designs pass FPGA flows at 86.5% versus 68.7% for reference solutions. The authors attribute this to a simplicity bias, not better quality. Chisel reaches 92.5% iCE40 pass for designs that survive simulation.
- **Evaluating Large Language Models for Automatic Register Transfer Logic Generation via High-Level Synthesis.** Sneha Swaroopa, Rijoy Mukherjee, Anushka Debnath, Rajat Subhra Chakraborty. 2024, arXiv cs.AR. The LLM writes annotated C++, then Vitis HLS deterministically lowers it to Verilog. The authors report pass@1 up to 0.86 on VerilogEval-derived problems and say this "substantially outperforms" direct Verilog generation. Baseline numbers were not on the abstract page. — [arXiv 2408.02793](https://arxiv.org/abs/2408.02793)
- **ReChisel: Effective Automatic Chisel Code Generation by LLM with Reflection.** Juxin Niu, Xiangfeng Liu, Dan Niu, Xi Wang, Zhe Jiang, Nan Guan. DAC 2025. It iteratively reflects on Chisel compile and simulation feedback, with an "escape mechanism" for non-progress loops. The authors report a significantly higher success rate, comparable to state-of-the-art Verilog agentic systems. — [arXiv 2505.19734](https://arxiv.org/abs/2505.19734)
  - [NOT opened, search snippet only] The search summary says ReChisel reports baseline Chisel performance clearly below Verilog and estimates GitHub Chisel code at about 1/20 of Verilog. This was not on the abstract page. — [arXiv HTML 2505.19734v1](https://arxiv.org/html/2505.19734v1)
- [NOT opened, search snippet only] **Exploring Code Language Models for Automated HLS-based Hardware Generation.** Claims HDL needs about 3–4x more tokens than HLS for the same designs, which makes HLS more economical. — [arXiv 2502.13921](https://arxiv.org/html/2502.13921v1)
- [NOT opened, search snippet only] **Are LLMs Any Good for High-Level Synthesis?** Reportedly finds that a human in the loop is consistently needed. — [arXiv 2408.10428](https://arxiv.org/html/2408.10428v1)
- [NOT opened, search snippet only] **ChiseLLM**, reasoning LLMs for Chisel. — [arXiv 2504.19144](https://arxiv.org/pdf/2504.19144)

### Inferences
- For qed, a hardware "profile" should lower deterministically to the target the downstream tools trust (Verilog), with the LLM editing a model that captures intent (FSMs, ports, timing). The 2604.17097 data shows that an LLM-unfamiliar IR costs accuracy unless the IR is small and constrained. A BNF-constrained textual model is exactly such a small, constrained IR, but no paper tests a grammar-constrained, UML-profile-style hardware IR directly.
- HLS's dominant failure mode, interface/protocol mismatch, argues for making interfaces and handshakes explicit model elements generated deterministically by the Rust lowering, rather than leaving them to the LLM.
- Every successful pipeline (AutoChip, ReChisel, HLS) adds deterministic tool feedback. This supports the Lean gate plus structured diagnostics as the right repair signal. AutoChip's +24% from compiler context is a concrete data point for "structured diagnostics improve repair."
- Assertion generation (AssertLLM at 89%) suggests that LLMs can propose formal properties from specs, but these still need checking. In qed terms, LLM-proposed invariants should be gated like any other patch.

### Gaps
- No paper found compares LLM generation of a grammar-constrained, verified textual hardware *model* (as opposed to a programming-language IR) against raw HDL.
- Per-model pass@k for VerilogEval, RTLLM, and RTLCoder were not extracted, because only abstracts were opened. VerilogEval v2 (2024) was not opened.
- No unified syntax/semantic/functional error taxonomy was found in the opened sources. 2604.17097 reports stage attrition, not error classes.

---

## Q2. Electronics/PCB: LLMs generating netlists, schematics, and circuit descriptions (SKiDL, KiCad), and their evaluation

### Takeaway
This area went from nearly empty to active in 2026. The clearest result is that the representation dominates. SchGen shows that a semantic, code-like intermediate representation (pin-name wiring, relative placement) gets 82% valid circuits and 60.5% functional correctness, against 32.45% and 3% when the model learns raw KiCad files. PCBSchemaGen shows that a deterministic multi-layer verifier with pin-level error localization, wrapped around a frozen LLM, reaches 81.3% task pass. Both are strong precedents for an "intermediate textual model plus deterministic verifier plus generator" architecture.

### Cited Findings
- **SchGen: PCB Schematic Generation with Semantic-Grounded Code Representations.** Qinpei Luo, Ruichun Ma, Xinyu Zhang, Lili Qiu. 2026 (v2 November 2026), arXiv cs.AI. [opened, abstract and HTML full text]. — [arXiv 2605.30345](https://arxiv.org/abs/2605.30345), [HTML](https://arxiv.org/html/2605.30345v1)
  - Existing schematic formats are "dominated by verbose, tool-specific syntax and geometry-heavy descriptions." SchGen's representation encodes editing primitives with relative placement and pin-name-based wiring.
  - Fine-tuned GPT-oss-20b results, as valid circuits / functional correctness:

    | Representation | Valid circuits | Functional correctness |
    |---|---|---|
    | SchGen Code-L1 | 82.00% | 60.5% |
    | Without chain-of-thought | 53.40% | 14.0% |
    | Without relative coordinates (L2) | 78.16% | 33.0% |
    | Without pin-name wiring (L3) | 76.40% | 6.0% |
    | Raw KiCad file | 32.45% | 3.0% |

  - Frontier models: GPT-5.2 gets 67.89% valid in L1 versus 10.53% in raw KiCad, and 50.0% functional in L1.
- **PCBSchemaGen: Reward-Guided LLM Code Synthesis for PCB Schematic Design with Structured Verification.** Huanghaohe Zou, Peng Han, Emad Nazerian, Mafu Zhang, Zhicheng Guo, Alex Q. Huang. 2026 (v2 June 2026), arXiv. — [arXiv 2602.00510](https://arxiv.org/abs/2602.00510)
  - It is training-free and induces a domain schema from IC datasheets to ground decoding.
  - A deterministic 5-layer verifier with continuous rewards and pin-level error localization drives refinement, guided by a Thompson-sampling bandit.
  - Results cover 227 real-IC tasks across 22 circuit domains on 2 benchmarks. Gemma-4-31B passes 81.3% of PCBBench tasks. The same verifier code transfers across benchmarks.
  - The authors note that SPICE simulation does not validate schematic-level correctness.
  - [Search snippet, NOT confirmed on the abstract page] The search summary says it generates SKiDL Python that compiles into KiCad schematics and netlists. — [arXiv HTML](https://arxiv.org/html/2602.00510v2)
- [NOT opened, search snippet only] **Schemato: An LLM for Netlist-to-Schematic Conversion** (targets LTSpice .asc and CircuiTikZ; reports up to 93% compilation success) — [arXiv 2411.13899](https://arxiv.org/pdf/2411.13899)
- [NOT opened, search snippet only] **pcbGPT** (natural-language requirements to KiCad schematic drafts using a local library and datasheets) — [arXiv 2606.01188](https://arxiv.org/html/2606.01188v1)

### Inferences
- The SchGen ablation is the strongest evidence in this survey for qed's core bet. Removing semantic naming (pin-name wiring) collapses functional correctness from 60.5% to 6%. LLMs should therefore edit a semantic textual model, with a deterministic generator emitting the tool-specific format (KiCad), rather than emitting that format directly.
- PCBSchemaGen's pin-level error localization is the electronics analogue of qed's "element ID, rule violated, reason" diagnostics.
- An electronics UML profile in qed (components, pins, nets, power domains as stereotypes) could lower deterministically to SKiDL or KiCad. The datasheet-derived schema in PCBSchemaGen suggests that profile constraints, such as pin types and voltage ranges, could be imported from part libraries.

### Gaps
- No evaluation of ERC/DRC-in-the-loop or formal electrical-rule verification was confirmed from opened pages.
- No papers were found on LLM-generated PCB *layout* (placement and routing), as opposed to schematics, within this search budget.

---

## Q3. Systems: LLMs generating SysML v2 textual models, AADL, and real-time/timing models, and verifying them

### Takeaway
LLMs alone are poor at producing valid SysML v2. On SysMBench, 151 scenarios and 17 LLMs gave a best SysMEval-F1 of 62%, and single-shot production conformance is about 51%. However, a generate-check-repair loop driven by a deterministic conformance checker reached **100% conformance** on all 604 prompt-model cases (ASME IDETC 2026). This is the closest published analogue to qed's Lean gate loop, though it checks conformance, not semantic or timing properties. AADL+LLM work exists but is thin and mostly not open access. No open paper was found on LLMs generating MARTE timing models or verifying real-time properties of generated models.

### Cited Findings
- **A System Model Generation Benchmark from Natural Language Requirements (SysMBench).** Dongming Jin, Zhi Jin, Linyu Li, Zheng Fang, Jia Li, Xiaohong Chen. 2025, arXiv cs.SE. — [arXiv 2508.03215](https://arxiv.org/abs/2508.03215)
  - 151 human-curated scenarios, each with requirements, a system model, and a diagram. 17 LLMs were evaluated with direct prompting plus 3 enhancement strategies.
  - Best results were BLEU 4% and SysMEval-F1 62%. The authors conclude that LLMs "perform poorly."
  - The abstract says "model description language" rather than naming SysML. The follow-up paper below treats SysMBench as a SysMLv2 prompt set.
- **Natural-Language to SysMLv2 Translation via Conformance-Driven Iterative Refinement.** Chance LaVoie, Eladio Andujar Lugo, Taylan G. Topcu, Levent Burak Kara. July 2026, accepted to ASME IDETC/CIE 2026. — [arXiv 2607.14162](https://arxiv.org/abs/2607.14162)
  - A production SysMLv2 conformance checker acts as the oracle in a generate-check-repair loop, and its deterministic diagnostics guide revision.
  - The authors stress "deployability rather than grammar validity."
  - Single-shot acceptance was 51.16%. With the iterative loop, conformance reached 100.00% across 151 prompts and 4 LLM backends (604 cases).
- **SysTemp: A Multi-Agent System for Template-Based Generation of SysML v2.** Yasmine Bouamra, Bruno Yun, Alexandre Poisson, Frédéric Armetta. 2025, arXiv. A template generator structures multi-agent SysML v2 generation. The abstract gives no numbers. [Search snippet, not confirmed on the abstract page] It notes that public SysML v2 examples total fewer than 150 scenarios. — [arXiv 2506.21608](https://arxiv.org/abs/2506.21608)
- **Model-Driven Automation of Cyber-Physical Systems via AADL and LLMs.** Abdul Wahab, Akramul Azim (Ontario Tech). PROMISE 2026, co-located with FSE 2026. [opened: conference listing only; no open-access full text found]. — [researchr page](https://conf.researchr.org/details/promise-2026/promise-2026-promise-2026/1/Model-Driven-Automation-of-Cyber-Physical-Systems-via-AADL-and-LLMs)
  - Phase 1 uses domain-specific LLMs to turn NL requirements into AADL. Phase 2 uses chain-of-thought code synthesis with error correction, plus formal verification and runtime assurance.
  - Reported results: 70% shorter development time, AADL syntax accuracy above 88%, and 25% lower energy use. These are case studies on a UAV and a smart building.
- **Discovering the Relation Between Architectural Models and Reference Architectures (RAMD).** Thi Dinh Tran, Maria Teresa Rossi, Ludovico Iovino, Leonardo Mariani. Accepted at ICSE 2027. — [arXiv 2611.14606](https://arxiv.org/abs/2611.14606)
  - An LLM workflow with an iterative compliance-checking loop against reference architectures, evaluated on 64 open-source architectural models (IoT, self-driving, smart parking).
  - It reaches 85.8% mapping accuracy with GPT-4o and domain knowledge, 44.6 percentage points above the best baseline.
  - The abstract does not name AADL. A search snippet claimed the 64 models are AADL; unconfirmed.
- [NOT opened, search snippet only] An automotive tool-interoperability study reportedly found SysML v2-to-SysML v2 syntax correctness of 60% (Gemma) and 40% (Qwen). — [arXiv 2607.14659](https://arxiv.org/pdf/2607.14659)
- [NOT opened, search snippet only] An MDPI *AI* 2026 paper proposes a five-phase prompt method for SysML v2 with syntax validation. — [MDPI PDF](https://mdpi-res.com/d_attachment/ai/ai-07-00274/article_deploy/ai-07-00274.pdf)

### Inferences
- The jump from 51% to 100% with a checker-in-the-loop is the strongest systems-engineering evidence for qed's gate-and-repair architecture. qed goes further by checking semantics (state-machine soundness, invariants) in Lean, not just conformance. The SysML v2 paper shows the loop converges even with a purely syntactic and well-formedness oracle.
- SysML v2 is defined on KerML with its own textual notation, unlike SysML v1, which was a UML profile. This is from background knowledge, not an opened source. qed's choice of "UML profile plus textual HUTN" is therefore closer to the SysML v1/MARTE lineage, and interop with SysML v2 would need a mapping.
- Training-data scarcity (SysTemp's under-150 public examples) mirrors the hardware finding: niche modeling languages need grammar constraints and checkers, because few-shot competence is low.

### Gaps
- No open paper found on LLMs generating MARTE-annotated timing/schedulability models, or on running schedulability analysis (RMA, response-time analysis) on LLM-generated models.
- The AADL+LLM paper (PROMISE 2026) has no open full text found, so its method and metrics are unverifiable beyond the abstract.
- EAST-ADL + LLM work was not searched due to the budget.

---

## Q4. Civil/building: LLMs generating IFC/BIM or layouts via intermediate DSLs/text-to-BIM; LLM code-compliance checking

### Takeaway
The leading open text-to-BIM work, Text2BIM (Journal of Computing in Civil Engineering), has LLM agents emit imperative code against a BIM authoring tool's API (Vectorworks), with a rule-based model checker in the loop. That is the same "LLM writes an intermediate artifact, deterministic tool builds and checks the model" pattern. LLM compliance checking (Revit plus generated Python) is promising but reported only qualitatively. Floor-plan work increasingly uses structured text or DSL representations; those papers were seen only in search snippets.

### Cited Findings
- **Text2BIM: Generating Building Models Using a Large Language Model-based Multi-Agent Framework.** Changyu Du, Sebastian Esser, Stavros Nousias, André Borrmann (TUM). 2024 (v2 2025), Journal of Computing in Civil Engineering; arXiv. — [arXiv 2408.08054](https://arxiv.org/abs/2408.08054)
  - Multiple agents turn text into imperative code that calls the BIM authoring tool's APIs, and a rule-based model checker with domain knowledge guides iterative fixes.
  - Three LLMs were compared, and an interactive Vectorworks prototype was built.
  - The authors report "high-quality, structurally rational building models," with no quantitative metrics in the abstract. IFC export is not mentioned in the abstract.
- **Large Language Model-Driven Code Compliance Checking in Building Information Modeling.** Soumya Madireddy, Lu Gao, Zia Din, Kinam Kim, Ahmed Senouci, Zhe Han, Yunpeng Zhang. 2025, arXiv cs.SE. — [arXiv 2506.20551](https://arxiv.org/abs/2506.20551)
  - GPT, Claude, Gemini, and Llama interpret building codes, generate Python scripts, and run semi-automated checks inside Revit.
  - Case studies (a residence and an office) report reduced effort and flagged room-dimension, material, and placement violations. No quantitative metrics were given.
  - [Search snippet] Also appeared in MDPI *Electronics* 2025.
- **Text-to-Layout: A Generative Workflow for Drafting Architectural Floor Plans Using LLMs.** Jayakrishna Duggempudi, Lu Gao, Ahmed Senouci, Zhe Han, Yunpeng Zhang. 2025, arXiv. The LLM, with a furniture-placement refinement algorithm and Python scripting, produces walls, doors, windows, and furniture that keep Revit-native parametric attributes. Results come from a single residential case study, with no metrics. — [arXiv 2509.00543](https://arxiv.org/abs/2509.00543)
- [NOT opened, search snippets only]
  - **DStruct2Design**: floor plans as text data structures, Llama3 fine-tuned with NL constraints. — [arXiv 2407.15723](https://arxiv.org/html/2407.15723v1)
  - **LayoutDSL**: LLM interior layout policy in a DSL action space. — [arXiv 2608.07547](https://arxiv.org/pdf/2608.07547)
  - **FLOORA**: domain-specific LM over DSL building descriptions. — [arXiv 2609.36064](https://arxiv.org/pdf/2609.36064)
  - **Constraint-based RLVR** for JSON floor plans. — [ACL Findings 2026](https://aclanthology.org/2026.findings-acl.1326.pdf)
  - **ARCHER: Agentic Rule and Compliance Harness for Executable Regulations**. — [arXiv 2607.25566](https://arxiv.org/pdf/2607.25566)
  - **TUM thesis** on a regulation agent with knowledge graph plus IFC parsing via RAG. — [mediaTUM](https://mediatum.ub.tum.de/download/1858909/1858909.pdf)
  - **Gen-AI in building research review**, which names LLMs for BIM code-compliance as a future direction. — [arXiv 2410.01098](https://arxiv.org/pdf/2410.01098)

### Inferences
- In the opened civil-domain papers, the LLM output is an imperative script against a proprietary API (Revit, Vectorworks). A declarative, verified textual model (a "BIM profile") lowered deterministically to IFC would be a differentiator for qed. No opened paper does this.
- Compliance checking maps naturally to qed's Lean invariants: building-code rules expressed as domain invariants over the model, instead of LLM-generated Python checks that are themselves unverified.

### Gaps
- No opened paper generates IFC directly or through a formal intermediate DSL with verification. The DSL-based floor-plan papers were not opened.
- No quantitative accuracy data was found for LLM compliance checking in opened sources.
- Automation in Construction and ITcon were not searched directly due to the budget.

---

## Q5. UML profiles and multi-domain modeling frameworks (MARTE, SysML as profile, EAST-ADL) as precedent

### Takeaway
MARTE is the canonical precedent for qed's "one domain = one UML profile" idea. It was built by first defining a precise domain metamodel, then mapping it onto UML2 as stereotypes with properties and OCL constraints. It includes a textual expression language (VSL) for typed non-functional and time values, and an explicit model-processing schema for code generation and quantitative analysis. MARTE was designed to be combined with SysML (also a UML profile, in v1) and aligned with AADL and EAST-ADL2. No open 2020–2026 paper was found combining LLMs with UML-profile-based multi-domain generation.

### Cited Findings
- **The UML – MARTE Standardized Profile.** Sébastien Gérard (CEA LIST), Bran Selic (Malina Software). Proceedings of the 17th IFAC World Congress, 2008, DOI 10.3182/20080706-5-KR-1001.4186. Pre-2020 but foundational. [opened: PDF full text extracted] — [PDF](https://skoge.folk.ntnu.no/prost/proceedings/ifac2008/data/papers/4186.pdf)
  - MARTE replaces the UML 1.x SPT profile and supports specification, design, and verification/validation of real-time and embedded systems. For analysis it annotates models for existing techniques (performance, schedulability) rather than defining new ones, with a general analysis framework that can be specialized.
  - Design method: a domain metamodel ("domain model") is defined first, "unfettered by concerns related to the pragmatic mechanisms of profile definition." It is then mapped onto UML2, so concepts become "UML stereotypes with domain-specific properties and, possibly, OCL constraints."
  - The foundations are:
    - **NFP**: declares, qualifies, and applies well-formed non-functional properties.
    - **VSL**: "a textual language for specifying algebraic and time expressions" over an extended type system.
    - **Time**: chronometric, logical, and synchronous logical time.
    - **GCM**: a general component model on UML structured classes with SysML block support, aligned with Lightweight-CCM, AADL, and EAST-ADL2.
    - **Alloc**: allocation of application elements to platform elements, a restricted form of SysML allocation.
    - **GRM**: general resource modelling.
  - Analysis sub-profiles: GQAM (generic quantitative analysis), SAM (schedulability), and PAM (performance). HRM and SRM cover hardware and software resource modeling.
  - The authors expect methodologies combining "both UML profiles, MARTE and SysML." MARTE "fosters model processing" by adding semantics to UML models "for code production or quantitative analysis purposes."
- [NOT opened: the server returned HTTP 522] The OMG MARTE specification page. A search snippet reports the latest formal version dated October 2023. — [OMG MARTE](https://www.omg.org/spec/MARTE)

### Inferences
- MARTE's "domain metamodel first, then profile mapping" maps directly to qed. Each domain (hardware, PCB, systems, building) gets a Lean-formalized domain model, mapped to a UML profile with a textual HUTN/BNF syntax. VSL is a precedent for qed's bounded, typed expression sublanguage.
- MARTE's NFP/VSL/Time split suggests that qed's cross-cutting policies (security, monitoring, scaling) could be modeled like MARTE NFPs: typed, annotated properties consumed by deterministic MDA passes.
- MARTE's Alloc (application-to-platform) is a direct precedent for qed's PIM-to-PSM split.
- Across all four domains surveyed, the empirical pattern is the same:
  - LLMs do poorly on verbose or tool-specific formats (raw KiCad, raw SysML v2 single-shot, HLS interfaces).
  - They do much better on semantic, compact representations with a deterministic checker in the loop (SchGen, PCBSchemaGen, SysMLv2 conformance loop, AutoChip, Text2BIM checker).
  - This supports, but does not prove, qed's architecture. No paper combines a formal (proof-assistant) gate with profile-based multi-domain lowering.

### Gaps
- The OMG MARTE spec page and SysML v1 (profile) and EAST-ADL specs could not be opened. EAST-ADL claims rest only on the MARTE paper's mention of alignment.
- No 2020–2026 open-access paper was found on LLMs generating or applying UML profiles or stereotypes, or on MARTE plus LLMs. A targeted search of MODELS companion and CEUR-WS proceedings is recommended.
- No paper was found that uses a proof assistant (Lean, Coq, Isabelle) as the gate for LLM-generated engineering models in any of these four domains.
