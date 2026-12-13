# Accept many, keep what was written (step 29)

Decided on 2026-12-12 with the maintainer, revised on 2026-12-13: people
and LLMs write the way that comes naturally, and find their own wording when
they come back. Every accepted variant has one meaning, so the IR, the gate,
determinism and the generated code do not depend on the spelling; the
spelling lives in the text only. The language stays deterministic: each
variant is listed in the language model with its preferred form, and the
Lean language gate checks that it is listed once, is made of words of the
language, and that no two forms start alike (one word of lookahead, no
backtracking).

- 29a. `qed apply` splices instead of reprinting: declarations a patch does
  not touch stay byte for byte; added and replaced declarations keep the
  patch's wording. Done (2026-12-13): blocks are matched by their
  canonical print, the result is read back and must mean the patched model.
- 29b. Meaning-based diffs: the review compares the IR before and after
  each changed declaration and marks a rewording "meaning unchanged". Done
  (2026-12-13): `qed diff` (markdown, terminal, JSON `reworded`) and the
  review pages of `qed apply` and `qed change`.
- 29c. Variants accepted directly: the tolerated phrases (`is greater than
  or equal to`, `is different from`, …) read as their meaning instead of
  being refused; the gate and the editor give a hint where a preferred form
  is shorter (a hint, never an error). Done (2026-12-13): twenty phrases,
  read by the lexer; hints in `qed check` and the language server;
  `L.Accepted` in the language gate.
- 29d. Canonical form as an option: `qed fmt` normalises layout only by
  default; `qed fmt --canonical` rewrites to the preferred forms, and a
  project setting lets CI require them. Done (2026-12-13): the setting is
  `qed fmt --check --canonical` in CI, as qed's own CI does.
- 29e. Shortcuts: `every state is reachable`, `some transition …`, `no
  transition …`, `each transition's source` (when the singular names
  exactly one list of the class; otherwise an error listing the lists);
  pronouns with a fixed rule (`its source` is the element of the innermost
  `for each` or `there is`, else the object); compact comparisons (`is
  between 1 and 10`, `is one of Open, Closed`, `is positive`, `is empty`).
  Compact comparisons done (2026-12-13): `is between`, `is one of` and
  their negations; `qed fmt` keeps declarations written with shortcuts.
  Quantifier shortcuts and pronouns done (2026-12-13), as `for each place,
  its name …`, `there is no road such that its length …` (an inferred list
  instead of `every place …`, whose subject would be the element itself,
  rarely what a rule compares). `is positive` and `is empty` done; `has no
  doses` dropped (a rule has no subject for `has`; `the doses is empty`
  says it). Step 29 is complete.

Text qed writes itself (translation, repairs, rendered pages) uses the
preferred forms. Not planned: dropping `the`, free word order, synonyms of a
model's own names (revised 2026-12-13: declared synonyms are step 37). Measured by the fault and gate benchmarks: first-time
acceptance of naturally phrased patches, and tokens spent on repairs.
