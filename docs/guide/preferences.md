# Preferences

A **rule** must always hold: the gate proves it and the generated services
enforce it. A **preference** is softer. It says what a good design is
likely to have, how much it matters, and where the idea comes from. A
design may break it, and two preferences may pull in opposite directions.
qed checks that preferences are well formed and evaluates them on
[instances](instances.md); the program that uses the model decides what to
do with the results, for example by scoring alternatives (step 49).

```tuml
Model Flats, version 1.

A Flat has:
> A flat in a building.
  - rooms: integer from 1 to 9, initially 2
  - floor: measure in square metres from 20 to 300, initially 60

Preference "roomy flats" for a Flat:
  the floor is at least 50.
  - weight 2
  - applies if the rooms is at least 2
  - conflicts with "small flats"
  - source "Housing practice: a room per person, with space between"
  - fix: set the floor to 50
> A flat of several rooms has space between them.

Preference "small flats" for a Flat:
  the floor is at most 40.
  - weight 1
  - source "A client's brief"

The Flat Corner has:
  - rooms: 3
  - floor: 45
```

## Writing a preference

`Preference "NAME" for a CLASS:`, a condition on one object of the class,
then these items, in this order:
- `- weight N`, from 1 to 100: how much it matters against the others.
  Required.
- `- applies if CONDITION`: when it applies. Without it, it applies to
  every object of the class.
- `- conflicts with "A" and "B"`: other preferences it may contradict.
- `- source "TEXT"`: where it comes from (a reference, a standard, a
  person). Required: a preference nobody can trace is an opinion.
- `- fix: set the X to V and set …`: values, written as they are, that
  would make it hold.

A description (`>`) follows. The name is lowercase words, as for rules.

A preference may be written for a class of a model the model uses, so a
**catalogue** of preferences is a model of its own (`Model Patterns,
version 1, uses House.`). A design that uses both the house model and the
catalogue is evaluated against it. See `model/domain/patterns.tuml`, used
by `model/domain/home.tuml`.

## What the gate checks

Catalogue entries P.*:
- P.Name: no two preferences have the same name.
- P.Condition: the condition, and when it applies, are true/false
  conditions on the class, with values of one unit ([measures](measures.md)).
- P.Weight: from 1 to 100.
- P.Source: written.
- P.Conflict: it conflicts only with other preferences of the model.
- P.Fix: each value is of its attribute's type and range.

## Evaluation

When the model passes, `qed check` evaluates every preference on every
instance of its class (and of its subclasses):

```
qed: the model passes the gate
preferences: 2 hold, 3 fail, 11 not applicable, 0 unevaluated
  Room Galley does not meet "kitchens with a view" (weight 1)
  Room Lounge does not meet "daylight where people stay" (weight 2)
  Room Den does not meet "generous bedrooms" (weight 2); a fix is in `--format json`
```

A result is `holds`, `fails`, `not applicable` (its `applies if` is false)
or `unevaluated` (the evaluator cannot evaluate it on instances yet, as
for rules). The evaluation is the Lean gate's (`qed-check --evaluate`),
the same evaluator that checks the rules of instances.

`qed check --format json` lists them under `evaluations`
([JSON contract](../reference/json-contract.md)). For an instance that
fails a preference with a fix, `fix` is the patch that applies it to the
model that writes the instance:

```
Patch for Home, version 1.

Replace:
  The Room Den has:
    - name: "Bedroom"
    - use: Bedroom
    - area: 12
    - openings: Shutter
```

`qed apply` rewrites only the changed value, and the patch goes through the
gate like any other: a fix that breaks a rule is refused.

Weighing preferences against each other, resolving conflicts and searching
for better designs are left to the program that uses the model.
