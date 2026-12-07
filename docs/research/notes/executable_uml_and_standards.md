# Executable UML, Alf/fUML and the standards behind qed

Notes from the local reference library (standards, books and papers listed in
[the library](../library.md)). Section numbers refer to the cited documents.
Nothing here is copied beyond short quotations.

## Where qed sits in the Alf/fUML landscape

- **Alf conformance (Alf 1.1, §2.2).** Alf defines three syntactic levels:
  *Minimum* (procedural snippets inside a graphical model), *Full* (a complete
  action language) and *Extended* (adds structural modeling, Clause 10).
  qed's model language today covers the structural part (classes, attributes,
  enumerations, associations, state machines) plus a much smaller expression
  subset than Alf Minimum. **Stage S2 target:** a controlled-natural-language
  rendering of a sub-set of Alf Minimum: local values, conditionals,
  collection expressions, `for each`, and operation calls.
- **Alf semantic conformance (§2.3)** allows three execution strategies:
  interpretive, compilative (to fUML) and *translational* (to a non-UML
  platform, with effect equivalent to the fUML mapping). **qed cartridges are
  translational execution in the Alf sense.** This gives a precise statement of
  what "qed semantics stay a subset of fUML/Alf" must mean: every generated
  artifact has the effect of the fUML mapping of the model's behaviour.
- **fUML 1.5** (formal/21-03-01) is the semantic base. A future Lean
  formalisation of qed's action subset should follow its execution model
  (objects, links, values; run-to-completion), not invent one.

## UML state machines (UML 2.5.1, formal/17-12-05, Clause 14)

- **FinalState constraint `no_outgoing_transitions`:** "A FinalState cannot have
  any outgoing Transitions." qed's `SM.FinalNoExit` is exactly this constraint.
- **Initial vertex constraint `initial_vertex`:** "An initial Vertex can have at
  most one outgoing Transition." qed marks an initial *state* instead of an
  initial pseudostate; `SM.Initial` is the corresponding check.
- **Conflicting transitions (§14.2.3.9.3):** UML *allows* two transitions from
  the same state on the same event; when both guards are true, at most one fires
  and the choice is left open. **qed is deliberately stricter**: `SM.Deterministic`
  rejects an unguarded transition that has a rival. The next step is to require
  guards of rival transitions to be provably disjoint (decidable for the linear
  arithmetic in qed's guards), so that generated code never depends on an
  arbitrary choice. Record as a design decision in the paper.
- **Run-to-completion (§14.2.3.9.1):** events are processed one at a time; an
  event with no enabled transition is discarded. Generated code must reproduce
  this; the `local` and `cloud` profiles then decide queues and delivery.

## Verification of executable models

- **Planas, Cabot, Gómez (2016), CLSS 46.** Static, lightweight check of Alf
  operations: *strongly executable* (always yields a consistent state), *weakly
  executable* (sometimes), *non-executable* (never), with feedback that points
  to the source of the error and proposes corrections. **For qed:** a gate rule
  family "effects preserve rules": every transition effect, under its guard,
  must preserve the class's rules (`Rule … for a …`). In Lean this is a proof
  obligation per transition; for linear arithmetic it is decidable. This is
  the strongest evidence that the gate should go beyond structure.
- **Hansen et al. (2010), ISSE 6:83–90** translate executable UML to mCRL2 for
  model checking; **Graw & Herrmann (2004), ENTCS 101** transform and verify
  executable UML with temporal logic; **Posse & Dingel (2014), SoSyM** give an
  executable formal semantics for UML-RT. All three verify by translating to an
  external formalism. qed instead keeps specifications and checkers in one
  proof assistant, with checker soundness proved, which none of them provide.
- **Lu, Yang et al. (2014)** apply executable UML to verify a vehicle information
  system model: an industrial use of executable models for verification by
  simulation, not proof.

## Executable UML books

- **Mellor & Balcer (2002), *Executable UML*.** Domains, classes, state
  machines and an action language, translated by *model compilers*. qed's
  cartridges are model compilers; qed's difference is the verified gate and an
  LLM-facing controlled natural language.
- **Milićev (2009), *Model-Driven Development with Executable UML*.** Detailed
  executable semantics for information systems with OOIS UML; useful for
  association and multiplicity semantics in generated persistence code.
- **Kleppe, Warmer & Bast (2003), *MDA Explained*.** Defines transformation
  definitions and the PIM/PSM vocabulary used in qed's docs and paper.
- **Brambilla, Cabot & Wimmer (2017), *MDSE in Practice*.** Reference textbook
  for related work: model transformations, DSLs, model management.

## Real-time, embedded and systems profiles

- **MARTE 1.3** (formal/24-06-03, 2024) and **Selic & Gérard (2014)** confirm
  the method noted earlier: domain metamodel first, then a profile mapping. The
  book's NFP (non-functional properties) and allocation chapters are the model
  for qed's profile packs and for its PIM→PSM allocation.
- **Peñil et al. (2010), ISSE 6:65–71** generate SystemC executable
  specifications from UML/MARTE: a precedent for a qed hardware cartridge.
- **SysML 2.0** (formal/26-03-02, March 2026) is now a formal standard with a
  textual notation. A SysML v2 cartridge should target this textual syntax.
- **Risco-Martín et al. (2009), eUDEVS** map executable UML to DEVS for
  simulation: a precedent for a simulation cartridge.

## Controlled natural language

- **Fuchs & Schwitter (1996)** introduce Attempto Controlled English;
  **Fuchs, Kaljurand & Kuhn (2008)** describe ACE 6: a small set of
  *interpretation rules* resolves constructs that would be ambiguous in English,
  and the parser shows a *paraphrase* so that users can check the reading.
  **For qed:** (1) qed avoids interpretation rules altogether by refusing
  ambiguous forms (`and`/`or` without parentheses), which is stricter than ACE;
  (2) a paraphrase command (`qed explain`) that restates a rule in
  fully-bracketed form would help non-developer review at no cost.

## Types and DSL engineering

- **Pierce (2002), *TAPL*** and **Pierce (ed., 2005), *ATTAPL*.** The
  `HasType` relation and the soundness proof of `infer` follow TAPL's
  presentation (typing relation, algorithmic typing, soundness of the
  algorithm). A future *progress/preservation* result for the action language
  would follow the same book.
- **Voelter et al. (2013), *DSL Engineering*.** Language design guidance
  (expressivity, notation, modularity, IDE support); relevant to the patch
  language and to editor support (a language server for `.tuml`).
- **de Moura & Ullrich (2021)** describe Lean 4 as both prover and programming
  language: the reason the gate's checkers and their proofs live in one system.
