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

**29g, quoted names: the words of the language apart from the model's
concepts** (asked by the maintainer on 2026-12-15, while step 28c reserved
`are`). A reserved word ends a name today, so a model cannot name an
attribute `to do` or `has errors`, and every new reserved word can break
existing models. A name written between backticks is read as one name
whatever its words (`` the `to do` of the task ``, `` the `are open` of the
door ``):
- one escape only, the backtick: double quotes already write texts, single
  quotes clash with apostrophes, and Markdown descriptions already use
  backticks for names, so a description and a rule show a name the same
  way; other quotes (`'…'`, triple quotes) are accepted as variants with a
  hint (29c) and written back as backticks;
- the canonical form quotes a name only when it must (it contains a
  reserved word or would read as another construct), so a model keeps one
  spelling, and `qed fmt` adds the quotes a new reserved word makes
  necessary: a language change becomes a mechanical rewrite, offered as a
  patch, instead of a parse error;
- the IR is unchanged: names are already identifiers (`toDo`) apart from
  their spelling, as target names are escaped for target languages
  (`r#type`, `«class»`);
- the grammar for constrained decoding gains `` `…` `` as a name, the
  language model (`model/self/language.tuml`) states the escape, and the
  language gate checks that the canonical form quotes exactly the names
  that need it.
- backticks around whole words are already accepted today as Markdown
  decoration, removed by `qed fmt`; 29g keeps that reading and gives the
  quotes a meaning only where the words inside would otherwise not be one
  name, so no written model changes meaning.

Markdown, then, has three places, one per need (revised the same day, asked
by the maintainer):
- **descriptions** (`>` lines) are Markdown already, kept verbatim: links,
  lists, tables and fenced pseudocode (```` ```text ````) are written there
  today. The `>` on every line stays the one canonical form: each line says
  by itself that it is free text, so a model stays readable line by line,
  diffs stay small, and a decoder constrained by the grammar never has to
  count fences. To come: the review page and the generated comments render
  the Markdown (links, code blocks) instead of copying it, and a name in
  backticks in a description is checked against the model and linked to
  the element (a renamed attribute then shows up in the descriptions that
  mention it);
- **names**: a single backtick, as above;
- **multi-line texts** in values (a long message, a template): a fence of
  three backticks, the same mark as the single-line escape, written
  ```` ``` ```` alone on a line before and after, its text kept verbatim
  (with the language after the opening fence, as in Markdown, when the text
  is code). Single-line texts keep `"…"`.
Markdown around model text (headings, emphasis) stays decoration, as today.
