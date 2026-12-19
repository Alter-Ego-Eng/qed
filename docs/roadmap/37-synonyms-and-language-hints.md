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
- **37f. Verb synonyms from frames** (maintainer, 2026-12-18). An
  undeclared verb in a relative clause (`the parcel that the house sits
  on`) is matched with the declared ones: a candidate is a declared reading
  whose verb shares a WordNet synset with it (or is its direct hypernym or
  troponym) *and* whose VerbNet class has the clause's frame (`NP V PP.on
  NP`). Same frame alone is not enough: a VerbNet class groups verbs by
  behaviour, not meaning (`give`, `lend`, `sell`; `increase`,
  `decrease`), so a WordNet antonym or a different class removes the
  candidate. One candidate left: a hint with the rewrite (`the parcel that
  the house stands on`), applied by `qed fmt --fix` or the repair loop and
  written into the text for review; the author can then declare it as a
  second reading. Never resolved silently: a verb is part of what a rule
  means, and the model's text says it.
- **37g. Phrases outside the grammar, fitted to frames.** For a sentence
  that does not parse, the words are tagged with the parts of speech
  WordNet allows them (no statistical tagger: the model's names, keywords
  and declared verbs decide first), and the sequence is fitted to the
  VerbNet frames of its verbs (`NP V NP`, `NP V PP NP`, `NP V NP PP NP`),
  each noun phrase mapped onto a class, an end or an attribute. Each fit
  that maps onto a declared reading gives a candidate sentence in the
  grammar; only candidates that parse and type-check are proposed, as in
  37c. Deterministic for a given data version; several fits are listed,
  never chosen.
- **37h. Frames in the grammar.** The readings of 37d are the frame
  `NP V NP` with a preposition allowed in the verb (`NP V PP NP`). Next,
  still model-independent: the passive (`the spaces that are contained
  by the house`, generated from a transitive reading, which needs `are`
  out of the verb's banned words only after `that`), agreement for
  plural subjects (`the houses that contain the space`), and VerbNet's
  thematic roles on ends (`Agent`, `Theme`, `Location`) as hints for
  diagrams and for checking that an end's class suits its role
  (selectional restrictions such as `+concrete`). Frames with three
  participants (`NP V NP to NP`: the seller sells the goods to the buyer)
  read association classes. Taking all of VerbNet's frames is not
  planned: each frame added is a shape the gate and the printer must
  know, and a model declares few verbs.
- **37i. qed's own verb lexicon** (maintainer, 2026-12-19). VerbNet
  lacks verbs and frames that engineering models need (`debounces`,
  `actuates`, `deploys`, `throttles`, `subscribes to`, `is wired to`), and
  its classes were built for general English, not for models. The lexicon
  must never limit what a model can say:
  - **No refusal comes from the lexicon.** A verb absent from it is read
    as any declared verb is (37d, 37h); the lexicon only adds hints and
    proposals. A missing entry costs a hint, never a model.
  - **Our own format, practical for qed.** Verb classes written in the
    controlled language as instances (step 38a) of a small metamodel
    (`model/self/lexicon.tuml`: a verb class has members, frames with
    prepositions and roles, irregular forms, and a source), one file per
    domain (`model/lexicon/control.tuml`, `deployment.tuml`,
    `buildings.tuml`). People and LLMs read and patch them like any
    model; the gate checks them (a frame names roles its class declares,
    a member is in one class per sense, forms are not reserved words).
  - **VerbNet and WordNet as one source among others.** The fetch script
    converts the pinned releases into the same format, outside the
    repository; qed's own classes are committed and add members, frames
    and classes, or mark an imported entry as wrong for models. The
    table qed reads is the union, built deterministically, ours first;
    each entry keeps its source, so a hint says where it comes from.
  - **Missing verbs found by measurement.** Refused clauses in sessions,
    benchmarks (37e) and ink's use are counted by verb; the most frequent
    verbs without an entry become proposals for the lexicon, as patches,
    reviewed like any other.
  - **Given back.** Additions general enough for English are offered
    upstream to VerbNet and Open English WordNet (their licences allow
    it; their review decides).
  - The irregular participles of 37h move into this lexicon (as forms
    of its verbs) once the lexicon is committed, still read without the
    fetched data.
- **37e. Measures.** The fault and gate benchmarks: first-time acceptance
  of naturally phrased patches, repairs saved by hints, and wrong
  rewrites (a hint that changes the meaning), which must stay at zero on
  the seeded set.

Constraints: the lexical data is versioned and pinned, used offline, and
its licences are checked before it is packaged (checked 2026-12-18: Open
English WordNet is CC BY 4.0, VerbNet 3.x allows redistribution with its
notice; [lexical data](../research/notes/lexical_data.md)); it is never committed
to this repository but fetched by the install script (qed's own entries of
37i are committed: they are not derived from the data). Hints are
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
- 2026-12-18: 37a done for classes and attributes: `also called` after the
  name, several joined by `or`; class names written as synonyms are
  replaced by the class's name before resolution, attributes are found by
  their synonyms; the Lean names gate checks S.Synonym; IR `synonyms` on
  Class and Attribute. Not yet: synonyms of association ends, states and
  enumeration values, and patches that name an element by a synonym
  ([Language](../guide/language.md#other-names)).
- 2026-12-18: 37h started: agreement in number (by spelling, the noun
  plural rule reused for the third person) and the passive from the
  object's side (`that is contained by the house`), regular participles
  only; irregular ones (`held`) wait for WordNet's exception lists with
  37f-g. Not yet: thematic roles on ends, frames with three participants.
- 2026-12-19: the word table: `scripts/fetch-lexicon.sh` fetches Open
  English WordNet 2026 and VerbNet 3.4 (commit `ae8e9cf`) with their
  checksums, `scripts/build-lexicon.py` reduces them to a sorted table
  (senses, irregular verb forms, hypernyms, antonyms, VerbNet classes and
  frames; 6.5 MB, the same bytes on each run) with the notices beside it;
  `qed_model::lexicon` reads it. 37f started: a verb that matches no
  reading gets a hint naming the declared verb it may mean (same VerbNet
  class, a common WordNet sense or a troponym, not antonyms), in every
  report of a refused text. 37h: irregular participles (`held`,
  `written`) from a list written in qed, so acceptance never depends on
  the table. Not yet: 37g, thematic roles, frames with three participants.
- 2026-12-19: 37g done for clauses about two objects of one association:
  a refused sentence's part (between commas) is searched for the names
  of two ends and a form of a verb (third person, participle, `-ing`);
  the hint writes the clause the language reads with the declared
  reading (`the parcel on which the house stands` → `the parcel that the
  house stands on`, `for each space contained in the house` → `for each
  space that the house contains, …`), with no word table needed. With
  the table: verbs of the same class and sense, and readings to declare
  for verbs of a VerbNet class with a transitive frame. Not yet: frames
  with prepositions taken from VerbNet when declaring, and phrases that
  name no association (attributes, states).
- 2026-12-19: 37b done: with the word table, `qed check` hints at two
  classes whose names share a WordNet sense (noun or adjective) and share
  at least half of the smaller class's attributes (by name, declared
  other name or shared sense), and at two attributes of one class with
  names sharing a sense and the same type; declared other names and
  inheritance are excluded. No hint on qed's domain models.
- 2026-12-19: 37c done for the phrases 37g fits: the fitted clause,
  written in place of the refused words, is offered as a fix when the
  model then reads with no problem on that line (checked by parsing and
  resolving the edited text); listed first in reports, JSON and editor
  quick fixes, never applied unasked. Not yet: rewrites in patches, and
  rewrites that also add the reading to declare.
- 2026-12-19: 37a extended to association ends (`- spaces, also called
  rooms: list of Space`, read in navigation, readings, queries and
  objects), states (`Running (also called Active)`, `Idle (initial, also
  called Waiting)`) and enumeration values (`Eco (also called Economy)`);
  IR `synonyms` on AssociationEnd, State and EnumLiteral; S.Synonym checks
  each in its scope (machine, enumeration, the near class's attributes
  and far ends). Patches may name the classes, attributes, states and
  values they change by other names; 37a is done.
- 2026-12-19: 37h closed for now. Three-participant frames (`the seller
  sells the goods to the buyer`) need association classes, which qed does
  not have yet (step 42): they come with them. VerbNet's role
  restrictions are not used as checks: most Agents must be `+animate` or
  organizations (332 and 178 restrictions in VerbNet 3.4), while in
  engineering models machines are the subjects (`the pump controls the
  valve`), so the check would mostly flag correct models. Roles move to
  qed's own lexicon (37i), where classes of verbs for models define
  roles that suit them.
- 2026-12-19: 37i started: `model/lexicon/verbs.tuml`, a model of
  instances (VerbClass with members and frames, IrregularVerb with base
  and participle), compiled into qed and merged before the fetched table;
  21 classes for models (control, monitor, connect, supply, deploy,
  store, face, …) and the 133 irregular participles moved from Rust. Its
  classes relate their members without WordNet, so verb hints and fitted
  rewrites work with no data installed. The fetched VerbNet stays in the
  table form (converting it to `.tuml` would only slow loading). Not yet:
  roles for models, rejections of VerbNet entries, missing verbs counted
  from refusals, contributions upstream.
- 2026-12-19: 37e measured: `qed-bench phrases` (`bench/phrases/`)
  writes lines of a model as people write them (23 cases: relative
  clauses without `that`, `which`, `in which`, `where`, participles,
  synonyms of the verb, `every`) and applies qed's rewrite. With qed's own
  lexicon only: 15 rewrites give back the same IR, 0 rewrites change the
  meaning, 6 cases get a hint only (relative clauses ending in a
  preposition, a tense, a verb outside the readings), 2 get nothing (`in
  the house`, `under the house`: no verb). Results in
  `docs/benchmarks/results/phrases.json`; a test keeps wrong rewrites at
  zero.
- 2026-12-19: 37g and 37c completed for clauses ending in a preposition
  (`the parcel the house stands on`), `there is a … such that`, other
  tenses, and a preposition alone (`each space in the house`, read through
  the only reading whose verb ends with `in`). `qed-bench phrases`: 25
  cases, 22 rewritten to the same IR, 0 wrong, 3 left alone (`under the
  house`, `of the house`, `the house in the space`: no reading says so).
