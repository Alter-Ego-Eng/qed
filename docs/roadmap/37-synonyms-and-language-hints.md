# Declared synonyms, and natural-language hints (step 37)

Asked by the maintainer on 2026-12-13. Real projects call one thing by
several names ("client" and "customer"); and people write phrases that the
grammar does not take. Decision, recorded in the paper notes: **the grammar
stays the only way into a model; natural-language analysis is a fallback
that proposes rewrites, never a second parser.** The gate proves what the
parser produced, outputs must stay the same for the same text, and
patches written by LLMs are cheapest when constrained by a grammar; a
"most probable meaning" would make all three uncertain.

This revises step 29's "not planned: synonyms of a model's own names":
synonyms are now declared in the model, with the element's own name kept
as the canonical one.

Plan:

- **37a. Declared synonyms.** An annotation on an element: `A Customer,
  also called client, has: …`, `- email, also called mail address: text`.
  A synonym reads as the element wherever its name would (in rules,
  effects, patches, queries, transformations), in the singular and plural
  the language already forms. Refused by the gate: a synonym equal to
  another name or another element's synonym, in the model or the models it
  uses. `qed fmt --canonical` and the review show the element's own name;
  the text keeps what was written (step 29).
- **37b. Duplicates found.** A hint, never an error: two classes or
  attributes whose names are synonyms in WordNet (same synset), with
  similar attributes, are likely the same thing: "Client and Customer may
  be one class: merge them with a Move, or declare one as a synonym".
- **37c. Hints for phrases the grammar refuses.** When a sentence does not
  parse, a lexical analysis (WordNet lemmas and synsets for nouns and
  adjectives, VerbNet frames for verbs) maps its words onto the model's
  names, synonyms and declared verbs, and proposes rewrites in the
  language. A rewrite is offered only if it parses and type-checks in the
  model; one surviving rewrite can be applied by `qed fmt --fix` or the
  repair loop, and is written into the patch for review; several are
  listed, as spelling corrections are today. Nothing is ever accepted
  without being written in the language.
- **37d. Verbs.** VerbNet frames propose the reading of associations as
  verbs (step 31, `the orders that the customer places`); the author
  declares the verb, which then is part of the vocabulary like a synonym.
- **37e. Measures.** The fault and gate benchmarks: first-time acceptance
  of naturally phrased patches, repairs saved by hints, and wrong
  rewrites (a hint that changes the meaning), which must stay at zero on
  the seeded set.

Constraints: the lexical data is versioned and pinned, used offline, and
its licences are checked before it is packaged (checked 2026-12-18: Open
English WordNet is CC BY 4.0, VerbNet 3.x allows redistribution with its
notice; [lexical data](../research/notes/lexical_data.md)); it is never committed
to this repository but fetched by the install script. Hints are
deterministic for a given data version.

## Progress

- 2026-12-18: 37d started, ahead of 37a-c for step 49: verbs are declared
  with an association (`- the house contains the spaces`) and read in
  relative clauses (`the spaces that the house contains`, `the house that
  contains the space`); no lexical data yet, the author writes the verb
  ([Language](../guide/language.md#associations-read-as-verbs)).
- 2026-12-18: licences checked: Open English WordNet (CC BY 4.0) for nouns
  and adjectives, VerbNet 3.x (its own licence: notice and disclaimer kept,
  a citation asked) for verb frames; both may be redistributed, modified or
  not, commercial use included
  ([lexical data](../research/notes/lexical_data.md)).
