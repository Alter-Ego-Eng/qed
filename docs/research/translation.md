# Trusted translation between languages (step 20, design)

qed translates code from one language into another through the model. Code is
lifted into a model, the Lean gate checks the model, and a cartridge writes the
target. Nothing on that path is trusted by itself: the translation is accepted
because the same tests, derived from the model, give the same results on the
source, on the model and on the target.

```
source code ──lift──▶ model ──gate──▶ model ──generate──▶ target code
     ▲                  │                                    ▲
     └──── conform ─────┴────────────── conform ─────────────┘
```

The design stays generic. What differs between languages is data — a
**language model** per language — not code paths in the translator.

## What a language model says

`model/targets/` already describes each target language: its storage types,
reserved words, statuses and refused constructs. Step 20 extends these into
language models that the lifter reads as well as the generators. The facts
that decide a translation:

| Fact | Examples |
| --- | --- |
| Typing | static or dynamic; nominal, structural or duck; type hints checked or advisory |
| Absence | null allowed everywhere, optional types, or no null |
| Integers | fixed width or unbounded; overflow wraps, traps, saturates or is undefined |
| Errors | status codes, exceptions, panics, result types; partial or all-or-nothing |
| Values | owned, shared or copied; aliasing; evaluation order |
| Equality and text | identity or value equality; the text encoding |
| Idioms | constructs and library calls with a known meaning in model terms (below) |
| Emulations | how a model construct is written when the language lacks it (below) |

## Lifting makes the implicit explicit

A model says what a language may leave unsaid: every integer has a range,
every value an initial value, every event its outcome. Where the source leaves
one of these open, the lifter does not guess. It proposes a value from the
evidence it has — declared types, type hints, comparisons and clamps in the
code, call sites, tests, recorded runs — and marks it as an **assumption**.
The assumption is then checked: by conformance on the source, and by the gate
on the model.

This makes translation asymmetric, and the language models say which way it
goes:

- **Strong to weak typing** is easy. The model's types become checks the
  generator writes (the C cartridge already returns `OUT_OF_RANGE`).
- **Weak to strong typing** needs evidence for each type. What the evidence
  cannot decide is refused, pointing at the code element, the way cartridges
  refuse constructs their target cannot hold.

The gate's refusals become findings about the source. When a C counter has no
guard, the lifted model is refused (`R.EffectRange`): the C wraps there, and
the model cannot. That is either a defect in the source, or a behaviour that
has to be stated in the model (wrap-around is not yet a construct of the
language). Either way it is a
**choice** a person makes, and qed keeps the record of it.

## Translation means choices

Going from one language into another often means choosing. The choices fall
into three kinds, and each has its place in qed.

**1. Splitting what the source reused.** A variable reused for two meanings
(a countdown in one state, an error code in another) cannot be given one type.
The lifter splits it by live range: each assignment starts a range, and
ranges that meet at a read are joined. Ranges that never meet become separate
attributes. This is the renaming compilers do to reach static single
assignment, applied to the fields of an object and the states of its machine.
Where ranges meet but the types differ, the split is refused with both sites.
The split is a domain fact, so it goes **into the model**, as two named
attributes, and is reviewed like any patch.

**2. Using what the target does better (idioms).** One native construct or
library call can say what took several lines: a loop that sums becomes
`iter().sum()`, a compare-and-clamp becomes `saturating_add`, a hand-written
bit set becomes a flags type. The model holds the meaning, not the spelling.
So these choices belong **to the generator**, driven by an idiom catalogue in
the target's language model. Each entry pairs a model pattern with a native
form and states that they mean the same, within the ranges the model gives.
The choice is deterministic: the same model and profile always give the same
code. A profile can turn an idiom off.

The same catalogue, read the other way, is the lifter's: a recognised idiom
or library call in the source becomes its model meaning. An unrecognised call
stays an operation defined in code (a port), not a guess.

**3. Emulating what the target lacks.** When the target has no native form
for a model construct, the generator writes an emulation, listed in the
language model: an optional value in C becomes a status and an out
parameter; a list in SystemVerilog becomes a fixed array with a count; an
exception in Rust becomes a `Result`. Where no emulation is listed, the
construct is refused, as now. The reverse case also occurs: the source
emulates what the model says directly, such as a C state enum with a
`switch`, or a Python dictionary of handlers. These emulations are the
lifter's idioms.

So choices land at one of two levels:

- **The model** gets domain facts: split attributes, ranges, and stated
  wrap-around. Review sees them.
- **The profile and the language models** get platform facts: idioms and
  emulations. They stay out of the model, the way the PIM stays apart from the
  PSM.

## Trust

A translation report lists:

- the assumptions made, and how each was checked;
- the choices made, and at which level;
- the code left outside the model (ports), which is listed and not translated;
- the conformance results: the derived tests, the transitions fired, and the
  mutation score on the source and on the target.

qed translates the part of a program that fits a model: state, rules, data and
protocols. It does not translate arbitrary algorithms. The rest stays behind
ports, and the report lists it.

## Steps

The transformation layer comes first ([step 21](transformations.md)): lifting,
rewrites and generation are transformations between validated metamodels, so
translation is that chain run from code back to the model and forward again.


- **20a.** Behaviour lift of hand-written embedded C: the `switch`-on-state
  idiom, attributes from struct fields, ranges from C types as assumptions.
  Then `qed conform` on foreign C through a mapping (events to functions,
  attributes to fields, states to enum constants), and translation to `no_std`
  Rust.
  Done 2026-12-11 (`qed translate`, [guide](../guide/translation.md)).
  Found while doing it: a model identifies a transition by its source,
  target and event, so two C paths between the same states must do the
  same to merge (their conditions joined by `or`); where they differ, the
  model needs conditional effects, and the lift is refused at the `if`
  where they part. A value its C parameter type cannot hold cannot reach
  the function, so the conformance driver answers for the type system.
  The `no_std` Rust target is generated from the same model but not yet
  run back to back with the source.
- **20b.** Language models: the facts above in `model/targets/`, checked by
  the target gate, read by the lifters and the cartridges.
  Done 2026-12-11 for the facts that decide a fixed-size lift: typing,
  absent values, unsigned and signed overflow, errors (`Language:`), and
  the other spellings of each type (`also written "int"`). The target gate
  checks them (`T.Fact`, `T.Overflow`, `T.Spelling`; `lookup_sound`). The
  C lifter reads C's types and overflow from the C language model instead
  of its own table. Left for later: values (ownership, aliasing), equality
  and text, which no lifter reads yet; and a cartridge that reads the
  facts (the generators already read the types, words and statuses).
- **20c.** Live-range splitting of reused fields; idiom and emulation
  catalogues.
  Splitting done 2026-12-11 ([guide](../guide/translation.md#reused-fields)).
  Live ranges alone over-split: on the charger, a flag set and cleared in
  the Fault phase and again in the Locked phase made two ranges that never
  meet, yet it is one meaning. Ranges are therefore told apart by evidence,
  the values the C gives them: ranges that share a value are joined, and
  booleans are never split. Joining is always sound (where every
  assignment that reaches a state belongs to one attribute, it equals the
  field), so the evidence only decides what the reviewer sees.
  Catalogues done 2026-12-11: target models list their idioms (`Idioms:`,
  each with its meaning), checked by `T.Idiom`. The C lifter reads compound
  assignments and named constants (`#define`) only as listed; the Rust
  printer writes iterator quantifiers and sums only as listed. The emulation
  catalogue is the `Emulated:` section of step 21d (lists unrolled,
  quantifiers as loops); an idiom and an emulation never write the same
  construct. Not done: turning an idiom off in a profile (Rust has no
  emulation to fall back on yet), and idioms written by C generators.
- **20d.** Python to Rust: duck typing to static typing, with types from
  evidence.
  Done 2026-12-11 ([guide](../guide/translation.md#python)). The C lifter
  was split into a front end per language and a shared back end (paths,
  merging, splitting, the model); the Python front end reads the state
  idiom and lowers each event to the dispatch the C lifter reads from a
  `switch`, by deciding its tests of the state for each state in turn
  (partial evaluation), so `if`/`elif` chains, guard clauses, `in` tuples
  and `match` need no rule of their own. Types come from annotations,
  initial values and use; ranges from the values the code gives and
  compares, which is often all a Python program says about them. Found
  while doing it: a parameter bounded on one side (`if n > 0`) gives no
  range a fixed-size model can use, so it is refused with the hint to
  assert both limits; a range that the code does not keep is refused by
  the gate (`R.EffectRange`); an `assert` that gives a parameter its
  range is redundant in the guards and is dropped there (sound because
  the gate keeps every value in its range). Words the model language
  reserves (`on`, `add`) are frequent in method names and still refused.
  The generated `no_std` Rust is now run back to back as well (a driver
  compiled with rustc alone, events and refusals by their names), for C
  sources too.
- **20e.** A benchmark on open-source state-machine code: the share lifted,
  the assumptions, and conformance of source and target.
  First round 2026-12-11 ([results](../benchmarks/translate.md)). Found
  while tuning on the development split: the first lifter refused every
  file. The reasons were rarely the state machine. They were the code
  around it: other classes and structures, decorated classes, `async`
  methods, string literals, pointer fields, `__init__` parameters, helper
  methods. Making those stay outside the model, listed with their reason,
  is the main change. Setting aside an event function the lifter cannot
  read is a choice: the model then describes the object under its other
  events, which conformance checks, and the report says what is left out.
  The gate keeps this honest: when the event that moves the object along
  is set aside, the states it alone reaches are unreachable, and
  `SM.Reachable` refuses the model. A third of the corpus were copies of
  the same files in forks (one Python file 128 times), so the corpus keeps
  one copy per content.
