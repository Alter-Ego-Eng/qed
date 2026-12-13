# More natural language (step 31)

Asked by the maintainer on 2026-12-13, before step 30: finish the language
features the remaining hand-written checks need, and evaluate more natural
constructions, accepting only those with one reading. Every construction
below is read into the IR the gate already checks, is listed in the
language model, and is kept as written (step 29); `qed fmt --canonical`
writes its long form. What cannot be given one reading is refused with the
reason and the way to say it.

Missing features first:

- 31a. Pairs: `no two states have the same name`, `no two transitions such
  that its guard is absent have the same source and the same name of the
  event`. A new IR kind (distinct keys over a list, with a filter); Lean
  decides it with `List.Pairwise`, OCL has it as `isUnique`. Gives
  `SM.Deterministic` and per-list uniqueness of names from rules. Ids stay
  readable qualified names (`Pump.Life.Running`), never generated ones.
  Done (2026-12-13): `SM.Deterministic` is generated; `S.UniqueId` stays
  hand-written, as it ranges over the ids of every kind of element, not
  over one list.
- 31b. Kinds and relative clauses: `the type is a ClassTypeRef whose target
  is …`, `a transition whose source is Idle`, `the transitions that have a
  guard`. A kind test narrows the value, and the relative clause reads its
  attributes. Relatives need `that`, `which`, `who` or `whose`; there are
  no zero relatives (`the transitions Idle has`), no non-restrictive
  relatives (between commas), and a relative clause attaches to the noun
  right before it. Gives `S.TypeResolves`.

- 31c. Lists and ranges of values (proposed by the maintainer on
  2026-12-13). Each phrase is one IR value with a type rule:

  | Phrase | Meaning | Rule that keeps one reading |
  | --- | --- | --- |
  | `Monday to Thursday`, `from 2 to 5` | the values between, both included | only for integers and enumerations, whose order is the declaration order; both ends of the same type; `Friday to Monday` (lower end after the upper) is refused, unless the enumeration is declared `cyclic` (`A Day is one of, in a cycle: …`), where it wraps |
  | `every Day but Saturday`, `every Day except Saturday and Sunday` | all values of the type without those | `but`/`except` after `every TYPE` only; the excluded values of that type |
  | `Monday, Tuesday and Friday` | the set of those values | the list takes its one conjunction from its end: `A, B and C` (all of them) or `A, B or C` (one of them); the comma before the last item is optional (one canonical form, the other accepted); `A, B and C or D` is refused; items of one type |
  | `set the level to 0, then set the mode to Off` | an ordered sequence | `then` makes a sequence, a list makes a set: effects in a list are independent (refused if one reads what another writes), effects after `then` are ordered |
  | `every place except the closed ones`, `every place that is not closed` | the elements that do not meet a condition | `closed` must be an adjective defined in the model (`Definition: a Place is closed if its roads is empty.`, after Inform 7); `the X ones` refers to the noun of the quantifier and nothing else |

  The value sets are usable after `is one of` and `is not one of`, in
  quantifiers (`for each day from Monday to Friday, …`) and in transitions
  (`on Tick, from Monday to Friday become Open`); Lean checks the ends' order
  and types, and expands them to the values the gate already handles.

- 31d. From the survey of ACE, Inform 7, PENG, Gherkin and AppleScript
  ([controlled-languages](../research/controlled-languages.md), 2026-12-13), in
  this order:
  1. `qed explain` and a live paraphrase: the long form of a sentence with
     every reference resolved (`its` = the road's) and right-associated
     subordinates in parentheses; one printer for review, the editor's
     hover and hints that name the interpretation rule (ACE, PENG).
  2. Adjectives defined by a condition: `A Tank is full if the level is
     equal to the capacity.`, then `the tank is full`, `every place that
     is closed`, `the number of full tanks` (Inform 7); they give 31c its
     `except the closed ones`.
  3. Examples: `Example "refill": given the level is 0, when Fill with the
     amount 5, then the level is 5.` Steps are model sentences, the gate
     runs them on the transition function, and conformance replays them
     as tests; then outlines with a table of examples (Gherkin).
  4. `each of the readings is at most 1000`: distributes over a list
     (ACE), next to the count metonymy.
  5. Ordinals and index ranges over bounded lists: `the last reading`,
     `the readings from the 1st to the 3rd`, bounds proved (AppleScript).
  6. Completion that lists the referents in scope with their types (PENG).
  7. Variables in apposition, `for each road A, there is a road B such
     that …` (ACE), one capital letter scoped to its quantifier.
  8. Associations read as declared verbs (`the orders that the customer
     places`, Inform 7), two-valued properties (`open or closed`), keyed
     constant tables.

  Kept out, with the survey's reasons: synonyms without a canonical form
  and translated dialects (AppleScript became easy to read but hard to
  write), reference to "the most recent noun", defaults (`usually`) and
  rule order inferred from specificity (Inform 7).

Evaluated constructions, with the verdict:

| Construction | Verdict | Reading, and the rule that keeps it single |
| --- | --- | --- |
| Metonymy | a closed list | `the pump is Running` for the state of its machine (a state name after `is` where no enumeration value has that name); `the readings are fewer than 8` for the number of a list's elements (a list compared with a number). Each is decided by types; an open figure of speech is refused |
| Subordinate clauses | accepted, right-associated | `R unless C` is `C or R`; `when` is `if` in transitions; `A if B if C` is refused (one subordinate per clause; nest with parentheses). Right association is documented and the review shows the parentheses |
| Relative clauses | accepted (31b) | explicit `that`, `which`, `who`, `whose`; restrictive only; attached to the nearest noun |
| Contractions | accepted phrases | `isn't`, `aren't`, `doesn't`, `can't`, `won't` read as their full forms, like step 29c |
| Elision in coordination | accepted | `the level is at least 1 and at most 9`: a conjunct that starts with a comparison word keeps the subject before it; a conjunct cannot start that way otherwise, so it reads once |
| Discourse markers | accepted, without meaning | `However,`, `Furthermore,`, `Also,`, `Note that` at the start of a rule; never words with a meaning in the language (`otherwise`, `then`, `therefore` is refused as it suggests an inference the gate does not make) |
| Articles | a rule, mostly in place | `a`/`an` introduce (a quantified element, a new object), `the` refers to what exists; `an X` where nothing is introduced is an error with the hint `the X` |
| Ranges over values | accepted | `the day is from Monday to Friday`: between two values of an enumeration, in the declared order |
| `either … or`, `both … and`, `neither … nor` | accepted | `either A or B` is exactly one of them (plain `or` stays inclusive); `both A and B` is `A and B`; `neither A nor B` is `not A and not B` |
| Lists in effects | accepted | `set the a and the b to 0`, `add 1, 2 and 3 to the readings`: one verb distributed over its objects; a list is `A, B and C` (one `and`, before the last) |
| Passive voice | accepted for effects | `the level is set to 0`, `1 is added to the readings`, `the readings are cleared` after `then`; conditions keep the active voice, so `is set` never reads as a comparison |
| Dative shift | accepted, with the first verbs that take a recipient | `send a cancel to the order` and `send the order a cancel` read as one form (asked by the maintainer for a better experience, even before such verbs exist): the recipient is an object and the thing given a value, so types decide which noun phrase is which; two phrases of the same kind are refused with the hint to use `to` |
| Modality and tense | accepted, with meaning | rules: `must`/`shall` a constraint (error), `should` a recommendation (a warning); transitions: `may become` is the present `becomes`; postconditions: `was` is `… before the event` (`the level was 5`); `will` is an intention: a requirement, traced, not checked |
| Negation | accepted, double negation refused | `is never`, `no …`, `not (…)`; `not (… not …)` gets a hint, `is not not` is refused |

Determinism is checked where the language model is: each construction is
listed with its long form, and the Lean language gate checks that no two
forms start alike at a place where both may stand. Measured with the fault
and gate benchmarks (first-time acceptance of natural patches) and a
readability study of rules written both ways.
