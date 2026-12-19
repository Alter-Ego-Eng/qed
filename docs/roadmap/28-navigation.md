# Navigation (step 28, from 2026-12-12)

Moved ahead of the rest of step 27 on 2026-12-12 by the maintainer's
decision: qed's own queries and structural checks need it, and they are what
removes hand-written Rust and Lean.

**28a, navigation down through containment.** `the source of the
transition`, `the lower of the multiplicity of the end`: an attribute of an
object reached from this one, either an element of a list in a quantifier
(`for each transition of the transitions, …`) or a single attribute of a
class type. IR: `Member { object, attr }`. The Lean gate types it (the
attribute belongs to the object's class or one of its superclasses); its
range analysis treats the value as unknown. Fixed-size targets have no class
types and never meet it; services and SQL refuse it with that reason until
28d; OCL writes it as `x.attr`.

**28b, rules of qed's metamodels generate checks.** A rule of a class of
`model/self/*.tuml` names the catalogue entry it reports
(`model/self/diagnostics.tuml`). The self cartridge generates, per rule, a
Lean `Prop`, a decidable `Bool` checker with its soundness theorem, and the
Rust check; a rule whose sentence is `for each X of the Ys, …` reports each
failing `X`, not the owner. The message and hint stay hand-written next to
the catalogue entry (they quote the element, which is why repairs work, and
the gate benchmark measures them).

Done on 2026-12-12: 28a; the Lean side of 28b (propositions with their
decidability, used by `SM.Endpoints` and `SM.FinalNoExit`). The Rust checks
follow when a Rust check consumes them. 28c in progress: eight checks
(`SM.Initial`, `SM.Endpoints`, `SM.FinalNoExit`, `S.AssociationEnds`,
`P.Auth`, `P.Tls`, `P.PrimaryKey`, `P.Replicas`). The `R.InitialRule` limit
met by `SM.Initial` (a new StateMachine has no states) is solved without a
special mode: a list declared `one or more` is undecided, not empty, in a new
object. Optional values done (`is present`, `is absent`; `S.Multiplicity`,
`S.Superclass`, `P.Column`): eleven checks. A limit seen on the way: the
gate's `and` and `or` are strict, so `false and (an undecided value)` is
undecided rather than false; short-circuit evaluation would let
`R.InitialRule` decide more rules. Lists of another object done (`for each
end of the ends of the association`), with rules on the model's root
(`S.AssociationEnd`): twelve checks. Next: kinds of an abstract class
(`S.TypeResolves`: `the type of the attribute is a class type whose target
…`), uniqueness (`S.UniqueId`, `the ids are
distinct`). Closures done (`… is reachable from … through …`, `SM.Reachable`
from a rule, `lean/QedRules.lean` proved once): thirteen checks. Text tests
done (`starts with a capital letter`, `has only letters and digits`;
`S.Identifier` from eleven rules): fourteen checks, and the language has the
closures and text operations step 28 aimed at. `SM.Deterministic` (`no two
transitions … have the same …`) and, in step 27, `S.TypeResolves` (an
operation of `qed.tuml`) followed. On 2026-12-15 the target gate's `T.Covers`, `T.Exact`, `T.Outcomes`,
`T.Escape`, `T.Refuses`, `T.Emulation`, `T.Overflow`, `T.Idiom` and the
type names of `T.Unique` are decided by fourteen rules of
`model/self/target.tuml`, each proved to imply the hand-written
specification (`covers_iff`, `exact_iff`, `escape_iff`, `types_once`,
`outcomes_of_rules`, `refuses_of_rules`, `emulations_of_rules`,
`overflows_of_rule`, `idioms_of_rules`), so `choose_sound` and
`choose_total` are unchanged; the hand-written code only names what is
wrong in the messages, which `check-gate.sh` compares byte for byte. The
self cartridge reads `(the X if the X is present, otherwise D)` as one
value (`getD`, `unwrap_or`). The language gate's `L.Unique`,
`L.Spelling`, `L.Tolerated` and `L.Accepted` are decided by five rules of
`model/self/language.tuml` (`L.Spelling` is the generated rule itself,
stated with the same text tests). On 2026-12-16 and 17, two new
constructs: `… are distinct` (lists collected through objects, joined by
`followed by`) decides `S.UniqueId` over ten kinds of elements
(`allIds_nodup`), the statuses and reserved words of `T.Unique` and
`T.Spelling`; `2 to the power of N` (its range derived from the
exponent's, `powIv_sound`) decides `T.TypeRange` (`typeOk_of_rule`).
Services and fixed-size targets refuse both for now. Still hand-written,
with what each needs: `T.Fact` (exactly one of five optional values:
`R.InitialRule` refuses it, since a new fact has none; the language needs
a way to say a value is given at creation), `L.Grammars`, `L.Types`,
`L.Values`, `L.Canonical`, and the requirement gate. Step 29 makes these
rules shorter to write.

**28c, hand-written checks replaced.** The structural checks of the Lean
gate (`Qed/Gate/Structure.lean`, `StateMachine.lean`, the target, language
and platform gates) move one by one to rules, each change checked by the
gate fixtures and the gate benchmark (identical diagnostics). On
2026-12-19 the platform gate became rules entirely (`P.Route`,
`P.ForeignKey`, `P.SecretRef`, `P.SecretValue` and the replicas of each
service added to `psm.tuml`; a credential's name ending in `_URL` is read
with a slice), with a Rust test that the generated rules and the gate
agree on the fixtures. Then the target gate (`T.Fact`, `T.Values`), three
checks of the language gate (`L.Grammars`, `L.Types`, `L.Values`, with a
broken-language fixture checked against the earlier gate) and `X.Lines`:
generated rules learnt sums over lists and comparisons of two optional
values. Left, each needing words the language did not have: `L.Canonical`
(the words of a text), `X.Order` (the next element of a list), `X.Model`
and `X.Element` (rules across two models). The same day the language
learnt them: `for each word w of TEXT, …` and `there is a word w of TEXT
such that …`, `for each span and the next span of the spans, …`, rules with
parameters (`with source (Model)`, refused by every cartridge but `self`)
and `V is one of PARTS` with parts collected from an object; an identifier
now compares with a text. The four checks are rules, with a broken-trace
fixture whose diagnostics are those of the earlier gate, and a Rust test
that the generated language and trace rules agree with both gates.

**28d, navigation through associations.** `the country of the customer of
the order` in services: the Lean semantics over a population of objects, the
repository read before the check in generated handlers. Only ends with at
most one object; lists through associations with the collection operations.
Fixed-size targets refuse associations, as today. Started on 2026-12-17:
`the customer` and `the blocked of the customer` (an end holding exactly
one object, chained as `the code of the country of the customer`; IR
`Linked`, `LinkedFrom`) are typed by the gate (`Ctx.links`) and read by
services in guards and effects: the handler loads the objects by their
foreign keys in the event's transaction and passes them to the event. The
shop's `place` refuses orders of blocked customers, checked end to end.
Then rules (checked again when the object they read changes, both rows
locked in one order), finders (a SQL subquery per association followed)
and postconditions (an event changes only its own object), with the
shop's credit limit checked end to end. Ends that may be empty are read as optional values
(`the assignee is present`; services refuse them, as optional values).
Lists through associations (`the number of the orders`, `for each order
of the orders, …`) are typed by the gate and read by services, which load
the list by its foreign key and check a rule that reads it again when one
of its objects is added, changed, moved (both owners, locked in the order
of their ids) or deleted; the shop limits each customer's orders. The
Lean semantics is over a population: an environment holds the objects at
each far end and the values of other objects, so `the customer`, `the
credit limit of the customer`, `the number of the orders` and `for each
order of the orders, …` evaluate, and every object keeps its values within
their ranges (the induction step of the gate's proof for its own class).
The range analysis bounds a value of another object by its attribute's
range, narrowed by conditions, and postconditions follow other objects
because an event leaves the population as it was (`eval_linkedChain_after`).
Sums over the objects of a list (`(the sum, for each order of the orders,
of the total of the order)`, IR `LinkedSum`, integers or decimals) are typed
and evaluated by the gate and read by services; the shop limits the total
of a customer's orders to the credit limit. Like the number of the
objects, they have no range: conditions compare them, effects cannot store
them. Rules that read through several associations are checked by
services: the handler of an object on the way walks the associations back,
one lookup by foreign key per association, and locks the objects the rule
reads beyond it, in the order of the path. Rules that read two objects of
one class (`the origin`, `the border`) or one of their own class (`the
sponsor` of a customer) are checked by services too: each object is found
again through its own association, and a handler locks the objects of one
class it needs together, in the order of their ids, once the objects they
are reached from are loaded. A change that still meets another in the
opposite order (an object of the rule's own class reached from one another)
is undone by the database's deadlock detection and answered `409 busy`, to
be sent again. Queries of a list read other
objects in services: the handler loads them from the object by their
foreign keys, outside a transaction since nothing is written, and passes
them to the class's method, as for an event. Optional values and ends
that may be empty are read by services: `is present` and `is absent`, and
comparisons that hold only when the value or the object is there
(`is_some_and`), as the self cartridge already reads them. A handler loads
an object that may be missing as an `Option`, and so every object reached
through it; an object with no owner has no owner's rules to check. With
this, services read everything the gate types through associations
(`model/fixtures/optional-ends.tuml`; the deliveries' sponsor is optional,
so a first customer can be created). Known issue, found on 2026-12-18: Rust cannot escape
`crate`, `self`, `super` and `Self` with `r#`, so an object, attribute or
parameter named exactly so gives code that does not compile; the target
model needs a second list of words, written with a suffix (`crate_`), with
`T.Escape` and `T.Unique` extended to it.
Still refused by services (found on 2026-12-18 with the house model):
comparing two objects reached through associations as wholes (`the first
is not equal to the second`, where both are rooms of a partition). The
gate evaluates it on instances; services would compare the objects' keys
(`first_id`, `second_id`) without loading them.
