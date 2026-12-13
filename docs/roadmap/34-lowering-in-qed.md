# Lowering written in qed (step 34)

Asked by the maintainer on 2026-12-13, after step 32. The lowering from
the platform-independent model to the platform model (`crates/mda`, about
1000 lines of Rust: tables, API, security, observability, scaling,
deployment) becomes a qed transformation,
`model/transformations/lowering.tuml`, as the procedure transformation of
step 21 did. It is the largest piece of qed's own behaviour that fits the
transformation language once the language grows, and step 30c (deployment
models as transformations) builds on it.

The recipe of step 21:

1. Write the transformation; run it with `qed-transform`.
2. Keep `crates/mda` as the oracle: both must give the same platform model,
   byte for byte, on every domain model and profile of the repository, and
   the same refusal (element and reason) on fixtures that must be refused.
   Seeded faults in the transformation must each change a result.
3. Switch `qed gen` to the transformation once generated services are
   unchanged byte for byte; keep the Rust as the oracle in tests.

What the language lacks today, each added with its own tests,
documentation and the spelling the model language already uses where it
has one (the two languages are meant to converge, step 35):

- **34a. Profiles as input.** A metamodel of profiles
  (`model/self/profile.tuml`, generated like the other self models); the
  TOML profile is read into it and passed as a second input.
  Done (2026-12-13): `model/self/profile.tuml`, created by a patch (a patch
  for a model file that does not exist now creates the model), generates
  `qed_model::profile` and `QedSelf.Profile`; `qed profile NAME` prints a
  profile as canonical JSON (`docs/reference/profile.v1.schema.json`).
- **34b. Texts.** Joining texts (`"/api/" followed by …`), and the naming
  conventions of the platform as functions of the language (`the snake
  case of …`, `the kebab case of …`, `the plural of …`), with the rules of
  `docs/guide/lowering.md`.
- **34c. Conditional values** `(A if C, otherwise B)`, as in models, and
  lists joined (`… followed by …`).
- (34b to 34d done 2026-12-13: `followed by`, `the snake case of`, `the
  kebab case of`, `the plural of`, conditional values, and recursive
  derived attributes with a depth limit of 64; the naming conventions moved
  to `qed_model::naming`, shared with `crates/mda`.)
- **34d. Recursion with a proof of termination or a bound.** Derived
  attributes that call themselves (`The chain of a Class is …`): the
  superclass chain, ancestors first. The interpreter stops with an error
  after a stated depth; the gate's acyclic inheritance makes the chain
  finite.
- **34e. Refusals.** `Refuse a Table if …: "column … would store both …"`,
  with the element and a message built from texts, so the platform's
  refusals (two columns with one name, two operations on one path, a list
  without a maximum, a query of an abstract class, a bad profile) are in
  the transformation too.
- **34f. Order.** `… sorted by the name of …` where the Rust sorts.
  (Done 2026-12-13, with what the first draft of the lowering asked for:
  the entry taking every input, names for sources of one class, labelled
  mappings, values in parentheses, and objects already made read like
  inputs.)
- **34g.** `lowering.tuml`, back to back with `crates/mda`, then the switch.
  (34e and the back-to-back part of 34g done 2026-12-13:
  `model/transformations/lowering.tuml` agrees with `qed_mda::lower` on
  every model of the repository and both service profiles, refusals
  included, and on seeded faults; it asked for `the last of`, `the number
  of`, `for each … of …, …`, `is a CLASS`, and the inputs named
  everywhere. Switched the same day: `qed_mda::lower` runs it, the Rust
  is `qed_mda::oracle`, and every refusal is reported at its element.
  Step 34 is complete.)
