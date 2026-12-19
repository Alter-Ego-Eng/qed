# Fault injection: one pass and deterministic fixes

`qed-bench faults` measures, without any LLM, how well qed's reports and fixes
serve whoever repairs a model. It injects known faults into the example models
(`model/domain/*.tuml`) and checks what qed reports and repairs. It is
deterministic (a seeded generator); CI checks that the committed results
(`results/faults.json`) are reproduced exactly.

```sh
cargo build -p qedra-bench
target/debug/qed-bench faults --per 40 --out docs/benchmarks/results/faults.json
```

## Faults

Each fault is on its own line, at a place where a name is *used* (never
declared):

| Kind | Fault |
| --- | --- |
| state, attribute, value, type, operation | the name misspelled: a letter dropped, doubled, swapped with the next, or replaced |
| keyword | `becomes`, `then`, `initially` or `for` dropped |

A sample with a fault that, alone, still gives a valid model (a misspelling
that hits another name) is discarded. Each model gets 40 samples of 1, 2, 3
and 5 faults: 160 samples per fault count.

## Measures

- **Shown in the first report**: the share of the faults that the first report
  points at (by line).
- **Noise**: problems in the first report on no faulty line.
- **`qed fix` restores**: `qed fix` alone gives back the original model (the
  same IR). **Wrong**: it gives a valid model that differs from the original.
- **Rounds**: the rounds a perfect repairer needs. The repairer is an oracle
  that repairs exactly the faulty lines a report points at, so the rounds
  measure the reports, not a model's skill. *First only* shows it the first
  problem of each report, as a reader that stops at the first error.

## Results (seed 1, 640 samples)

| Faults | Shown in first report | Noise | `qed fix` restores | Faults `qed fix` repairs | Wrong fixes | Rounds, first only | Rounds, all at once | Rounds after `qed fix` |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 100% | 0 | 100% | 100% | 0% | 1.00 | 1.00 | 0.00 |
| 2 | 99% | 0 | 100% | 100% | 0% | 2.00 | 1.01 | 0.00 |
| 3 | 99% | 0 | 100% | 100% | 0% | 3.00 | 1.02 | 0.00 |
| 5 | 98% | 0 | 100% | 100% | 0% | 5.00 | 1.09 | 0.00 |

Since 2026-12-12 the pump has requirements (step 26), so faults also land on
requirement lines and the samples moved. Three changes kept or raised every
figure: a misspelled state in a requirement's transition is corrected like
any state; a requirement item naming an element skipped for its own problem
is not reported again, unless the item has its own misspelling; each item
of a requirement recovers on its own, and a header missing `for` is read as
if it were there. `qed fix` also corrects a misspelled event parameter where
it is declared (`with new ratu (…)`), when the other spelling is the one
used. One figure is lower: with five faults, rounds with every problem at
once are 1.07 (1.04 before), because a requirement whose class name is
misspelled hides the problems of its items until the class is corrected, as
a rule does.

On 2026-12-17 the shop gained three rules that read other objects (step
28d): a fault in a rule's header now lands on one of three rules, and a
misspelled class there hides the rule's condition until it is corrected,
as before. A rule header missing `for` is now read as if it were there,
like a requirement's, so its condition is checked too (22 samples hid a
fault before that change, 19 after). Shown in the first report fell to
99% with two and three faults and 98% with five; rounds with every
problem at once are 1.09 with five faults. `qed fix` still restores every
sample.

On 2026-12-14 the probe gained its drift (`the last of the samples minus
the first of the samples`), so the samples moved again; every share is
unchanged, and rounds with every problem at once are 1.04 with five
faults.

By kind, for single faults, `qed fix` restores attributes, enumeration
values, types (91% before), operations, dropped keywords (53% before) and
misspelled states in 100% of cases (states were at 98% on the previous
samples, where `oDne` for `Done` was ambiguous with `One` and `None`). A
dropped keyword is repaired only when exactly one single-token repair makes
the declaration parse (Burke and Fisher, TOPLAS 1987). It never restored a
model to a different valid one.

The keyword repairs rose because the parser now reports a missing `then` or
`initially` where it is missing. A comma after a transition's target or
condition can only begin `, then`, and a comma after an attribute's type
only `, initially`: the parser takes the comma and expects the word, so the
error says `expected "then", found "add"` and inserting `then` repairs it.
Before, it ended the transition at the comma and reported `expected a
declaration, found ","`, where no single insertion helps.

The last single-fault misses were names whose first two letters were
swapped (`lPaced` for `Placed`): the name then starts in lowercase, which is
a syntax error, not an unknown name. Where a capitalised name is expected,
the repair now also tries the capitalised names the model writes within two
edits; when several make the line parse (`dIle`: `Idle`, `Done`, `Rule`),
the one strictly nearest, counting two swapped letters as one edit, is
applied, and none when two are as near.

**Reading.** With five faults, a repairer that sees only the first problem
needs five rounds. With every problem at once it needs 1.04, and after
`qed fix` 0.01 (it was 1.44 and 1.02 before the two changes above). Two changes made the difference:

- **Per-item recovery:** the parser recovers per transition and per
  attribute, not only per declaration.
- **Names despite syntax errors:** names are resolved even where another
  declaration has a syntax error. A name written in the lines a syntax error
  skipped is not reported, since that error is the root cause.

Before these two changes, the first report showed 38% of five faults.

## How the fixes stay safe

- A misspelled name is replaced only when one name of the right kind is
  nearest, within two edits.
- It is not replaced when the misspelling is written more often than the name
  it would become. In that case the declaration is the likely typo: an
  earlier version "corrected" correct uses to match a misspelled event
  parameter in 1% of samples, and this rule removed those cases.
- A syntax repair is kept only when it removes the error and leaves none on
  its line, and applied only when it is the only such repair.

## Limits and next steps

These faults are reading faults; faults the Lean gate finds are measured
below. The same measurement on patches written by LLMs needs a budget. The oracle repairer is an upper bound on what a good repairer
gains, not a prediction of an LLM's rounds.

## Gate faults: concrete hints

`qed-bench gate` (results: `results/gate.json`, reproduced by CI with the real
Lean gate) injects faults the gate finds, at **every** site of the domain
models (no sampling; requirements are removed first, since a change to an
element a requirement names is refused before the gate), and gives the report to a *literal* repairer: it
applies each hint exactly as written (bounds, an initial value, a condition)
and checks again, up to three rounds. A hint that only names a kind of change
("add a condition such as "if the ... is less than ..."") cannot be applied
as written: a repairer has to reason, which costs an LLM a round or more.
Each fault is run twice: with qed's concrete hints, and with the Lean gate's
own generic hints (`QED_HINTS=generic`).

Each round, the repairer sees the whole report, as `qed check` prints it:
errors and warnings. A fault counts as **repaired** only when the model
passes the gate *with no warning*: a repair that lets two transitions both
happen (`SM.Exclusive`) is not a repair.

| Fault | Sites | Repaired, concrete hints | Repaired, generic hints | Rounds | Hints concrete |
| --- | --- | --- | --- | --- | --- |
| range written backwards (`from 1200 to 0`), attributes, parameters, contracts | 24 | 100% | 0% | 1 | 100% |
| initial value just above its range | 9 | 100% | 0% | 1 | 100% |
| condition removed from a transition that adds or subtracts | 4 | 100% | 0% | 1 | 100% |
| **all** | **37** | **37 (100%)** | **0** | **1** | |

`results/gate.json` also gives, per fault kind, the share **restored**
(the repaired model is the original, text for text): 100% for ranges
written backwards. An initial value is set to the nearest value that fits,
not the original; a removed condition is replaced by the conditions the
gate needs, not the original words; both are expected.

Two changes of 2026-12-08 raised these numbers. Problems that only follow
from a range written backwards (a value set outside the empty range, an
initial value) now say so and name the bounds to put in order, instead of
proposing a condition no value meets: concrete hints for that fault went
from 52% to 100% of the errors. A value set from a calculation in which the
attribute itself does not appear (`the sum of the readings plus the value`)
gets the bound on the whole calculation: guard faults went from 71% to
100%. And the gate warns when two transitions from
the same state on the same event may both happen (`SM.Exclusive`), with
the opposite of a part of the other condition as its hint. Without the
warning, all four repairs of a removed condition passed the gate but left
the machine nondeterministic.

Until 2026-12-08 one fault was left over: removing the guard of `then set
the delivered to the delivered plus the remaining`, a sum of two attributes.
No condition on one value is right, and the gate did not narrow a
calculation as a whole. It now does (a condition such as `if the delivered
plus the remaining is at most 5000` bounds that sum, proved sound in Lean),
and the hint proposes exactly that condition. With generic hints, the
gate's own exact hint for a full list (`R.ListFull`: "if the number of the
readings is less than 8") passed the gate twice, but left rival transitions
that may both happen.

## Faults that still make sense

The faults above are mistakes the gate must reject. A change can also be
wrong and still well formed: a comparison reversed, a bound moved by one, a
transition to the wrong state, a case or a transition left out. `qed-bench
gate` injects five such faults at every site:

| Fault | Sites | Rejected by the gate | Hints concrete | Repaired as written | Passing the gate | Warned | Hazard says what changed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| comparison reversed (`is at most` into `is greater than`) | 15 | 9 | 62% | 2 of 9 | 6 | 4 | 6 of 6 |
| bound moved one step the weak way (`is less than 7` into `8`) | 13 | 5 | 83% | 2 of 5 | 8 | 4 | 8 of 8 |
| transition to another state of its machine | 30 | 12 | 71% | 3 of 12 | 18 | 0 | 18 of 18 |
| `otherwise` case removed | 2 | 2 | 0% | 0 of 2 | 0 | | |
| transition removed | 30 | 10 | 71% | 0 of 10 | 20 | 4 | 20 of 20 |

The probe's drift (2026-12-14, `the last of the samples minus the first of
the samples if the number of the samples is greater than 0`) added one site
of each: both faults are rejected (`R.ListEnd`: the samples may be empty),
but the hint says what the condition must show rather than the text to
write, so the literal repairer does not apply it.

**Rejected** faults are measured as above. A transition to the wrong state is
rejected when another state can no longer be reached (`SM.Reachable`); the
hint names the transition to send back there when exactly one transition has
an event named after the state (`deliver` and `Delivered`), and every state
that is unreachable only because an unreachable state leads to it says
"change nothing here", as follow-on range problems do. A removed transition
or `otherwise` case cannot be restored from the model alone: which event,
which value, is the author's decision.

**Passing the gate**, a fault is the reviewer's to catch, so for these the
benchmark asks the review page (`qed diff`): does a hazard say *what*
changed (`… instead of …`, `no longer …`), not only that something did? All
53 do. A hazard that only said "check that it is not weaker" now says
whether the condition is reversed, weaker or stronger, with both texts, for
transitions and for cases of an operation (inside `for each` and `there is`
too), and a transition replaced by one on the same event from the same
state is a change of target ("on pause, Running now becomes Idle instead
of Paused"), not "the event pause is no longer accepted", which was false.
That states never deadlock (a state with no way out) and every state can
still reach a final one are now gate warnings (`SM.Stuck`, `SM.Progress`,
2026-12-09): they catch 4 of the 20 silent removed transitions, each a true
finding.

**Repaired as written** counts repairs that leave no warning. Since
2026-12-09 the gate also warns when a condition can never hold (`SM.Never`),
and this showed that most repairs of a reversed comparison or a moved bound
that passed before were not repairs: applying both the range hint and the
`SM.Exclusive` hint as written gave a transition whose condition contradicts
itself (`the remaining is at most 100 and … greater than 100`), so it never
happens. The `SM.Exclusive` hint no longer proposes a part that contradicts
the transition's own condition; when every part would, it says that the two
conditions overlap and one of them is probably wrong. Comparison faults went
from "6 of 8" to 2 of 8, bound faults from 3 of 3 to 1 of 3: lower, and
true. A new object that breaks a rule is now an error (`R.InitialRule`), with
the initial value that meets the rule as its hint; it caught 3 of the 8
initial-value faults a second time, and all 8 are still repaired in one
round.

**2026-12-11, queries (step 24).** The shop and the sampler gained queries,
so the samples changed. Faults in the new lines showed three gaps, now
closed: a misspelled projection (`the distinct currenc of each Order`) had
no fix; `each rOder` was read as an element name and failed at the end of
the line; a missing `for` before `a Sampler` in a query's header was not
offered. Faults in older lines, now sampled, showed a fourth: when two fixes
repair a line (`set the level to oNrmal`: insert `the`, or `Normal`), the
one after which the line's names also resolve is applied. With these, every
figure is the same as before or better.
The gate benchmark gained a site, a query parameter's range written
backwards: the gate did not check query parameters' ranges, so it passed
silently (with a hazard on the review page). The gate now checks them as it
checks an event's (`R.RangeEmpty`), and the site is repaired in one round.

**2026-12-11, postconditions over changed lists (step 23b).** The sampler
states the size of its window after each event (`afterwards the number of
the readings is at most 7`), so the samples changed. The postconditions
catch a fault that passed before: the bound of `is less than 7` moved to 8
now leaves the postcondition unproved (`P.Unproved`), and is repaired in
one round. At first they also cost repairs: with a condition removed, the
range hints as written give `if the number of the readings is less than 8`,
which the postcondition refuses, and its hint was generic. `P.Unproved` now
gets the condition the postcondition needs before the event (the number of
a list one value is added to is one less), so every removed condition is
repaired in one round again. When what it needs contradicts the condition
(`is at least 7` for `is less than 7`, a comparison reversed), the hint
names both parts and says one is wrong: that cannot be applied as written,
so concrete hints for reversed comparisons went from 73% to 67%, and the
one reversed comparison that was "repaired" with a warning left before is
now an error that says what is wrong.
