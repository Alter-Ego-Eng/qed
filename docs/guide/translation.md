# Translating hand-written C

`qed translate` turns hand-written embedded C into a model, then generates
code for other targets from that model. Nothing on the way is trusted by
itself. The translation is accepted only when the tests derived from the
model give the same results on the source C, on the model and on the
generated C ([design](../research/translation.md), step 20a).

```sh
qed translate model/fixtures/translate/charger/charger.c --out translated
```

```text
lifted model/fixtures/translate/charger/charger.c into translated/charger.tuml (binding: translated/charger.binding.json)
qed: the model passes the gate
source C: 507 tests, 37371 steps, 11/11 transitions fired: agrees with the model on every step
generated C and no_std Rust into translated/generated
generated C: 507 tests, 37371 steps, 11/11 transitions fired: agrees with the model on every step
report: translated/report.md
the translation is accepted: the source, the model and the target agree
```

It runs five steps:

1. **Lift.** The C is read into a model ([below](#what-is-lifted)) and a
   **binding**: how the model maps onto the C (`model/self/binding.tuml`).
   The binding names the structure, the function that starts an object,
   the state field and its constants, the function of each event, the
   field of each attribute.
2. **Gate.** The Lean gate checks the model. A refusal here is a finding
   about the C. For example, an effect that can leave the range of its C
   type does what the C language model says (`unsigned overflow wraps;
   signed overflow is undefined`), and the model cannot.
3. **Conformance on the source.** The tests derived from the model run on
   the C itself, through the binding (`qed conform DIR --model MODEL
   --binding BINDING.json`). This checks the lift: a lifter that misread
   the C would be caught here.
4. **Generation.** The embedded profile writes C and `no_std` Rust from the
   model.
5. **Conformance on the target.** The same tests run on the generated C.

`report.md` lists the assumptions, the choices, what stayed outside the
model, and the conformance results.

## What is lifted

The C must use the switch-on-state idiom:

- **The object** is a structure with one field of an enumeration type: the
  state. Its other fields are attributes: integers of up to 32 signed bits
  and booleans.
- **The starting function** is the one whose first parameter points to the
  structure and whose name ends in `init`. It sets the state and fields to
  constants.
- **Each event** is another function taking the structure first. It returns
  `bool` (whether the event was taken) or `void`. Its body is a `switch` on
  the state, with one `case` per source state.
- **Idioms** of C are read as the C language model's catalogue says
  (`Idioms:` in `model/targets/c.tuml`): compound assignments (`x++`,
  `x += k`: x set to x plus k) and named constants (`#define NAME 12`, also
  `(-3)`, `5U` or `0x10`: the model writes the number). A function-like
  macro is not a constant, so a name that uses one is refused where it is
  read. An idiom missing from the catalogue is refused at its line.

Inside a case, every path through the `if`s is a transition:

- Its condition is the conjunction of the conditions met on the way. An
  `else` is the negation of its `if`.
- Its effects are the assignments made on the path. A model's effects read
  the values from before the event; C's read the values assigned earlier on
  the path. So the lifter substitutes the earlier value, as C does
  (`x = x + 1; y = x;` becomes `set the y to the x plus 1`).
- A path that returns `false` without changing anything is no transition.
  A path that changes the object and returns `false` is refused, because a
  model keeps an event's changes exactly when it is taken.
- Paths between the same two states that do the same thing become one
  transition, taken when any of their conditions holds.

The charger of `model/fixtures/translate/charger/` lifts to:

```tuml
Model Charger, version 1.
> Lifted from charger.c by `qed translate` (step 20a). Ranges and initial
> values the C leaves open are assumptions, marked as such below.

A Charger has:
  - level: integer from 0 to 255, initially 0
    > Assumed: the range of uint8_t (unsigned 8 bits in the C language model), the C type of the field level.
  - faults: integer from 0 to 255, initially 0
    > Assumed: the range of uint8_t (unsigned 8 bits in the C language model), the C type of the field faults.
  - cooling: boolean, initially false

State machine Behaviour for a Charger:
  - states: Idle (initial), Charging, Full, Fault, Locked
  - on plug, Idle becomes Charging if the level is less than 100
  - on tick with amount (integer from 0 to 255), Charging becomes Full if the level plus the amount is at least 100, then set the level to 100
  - on tick with amount (integer from 0 to 255), Charging becomes Charging if the level plus the amount is less than 100, then set the level to the level plus the amount
  - on unplug, Charging becomes Idle
  - on unplug, Full becomes Idle
  - on overheat with temperature (integer from negative 32768 to 32767), Charging becomes Fault if the temperature is greater than 60 and the faults is less than 2, then set the cooling to true and set the faults to the faults plus 1
  - on overheat with temperature (integer from negative 32768 to 32767), Charging becomes Locked if the temperature is greater than 60 and the faults is at least 2, then set the cooling to true and set the faults to 3
  - on cooled, Fault becomes Fault, then set the cooling to false
  - on cooled, Locked becomes Locked, then set the cooling to false
  - on serviced, Locked becomes Idle if the cooling is equal to false, then set the faults to 0
  - on serviced, Fault becomes Idle if the cooling is equal to false
```

## Assumptions

A model states what C may leave open. Where the C does, the lifter proposes
a value from evidence and marks it as an **assumption**, in the model (a
`>` line) and in the binding:

- **Ranges.** The range of an integer field or parameter is that of its C
  type (`uint8_t`: 0 to 255). C's types, and their other spellings
  (`unsigned char`, `int`), come from the C language model
  (`model/targets/c.tuml`), which the target gate checks; `int` is taken
  as 32 bits there. Narrow the range in the model if the code means less.
- **Initial values.** A field the starting function does not set starts at
  zero.

The gate and the tests then check each assumption. In the first version of
the charger, `charger_init` did not reset `cooling`. The lifter assumed it
starts at false. The tests refuted that assumption: they start objects that
were already used, and the C kept the old value. That was a real defect of
the C: an object started again keeps its old `cooling` value.

A value its C parameter type cannot hold never reaches the function. When
a test passes one (`tick -1` for a `uint8_t`), the driver answers for the
type system without calling: the event is refused and the object is
unchanged, as in the model.

## Reused fields

C code often reuses a field for unrelated values: a door's `timer` counts
down the ticks of travel while it opens, and keeps the error code after a
jam (`model/fixtures/translate/door/`). One attribute for both would be
correct, but it would hide that the reset reads a code, not a countdown.
The lifter splits such a field into one attribute per meaning (step 20c):

```text
A Door has:
  - opening timer: integer from 0 to 255, initially 0
    > Split from the C field timer, which the C reuses: this is its value in Opening and Open. ...
  - fault timer: integer from 0 to 255, initially 0
    > Split from the C field timer, which the C reuses: this is its value in Fault. ...
  ...
  - on jam with code (integer from 0 to 255), Opening becomes Fault, then set the fault timer to the code
  - on reset, Fault becomes Closed if the fault timer is not equal to 7
```

How a field is split:

1. **Live ranges.** Each assignment of the field, and its starting value,
   reaches the states it leads to, until the field is assigned again. The
   assignments that reach one read are one range. This is the renaming
   compilers do on the way to static single assignment, run over the state
   machine. Ranges that are never read join the first one that is.
2. **Evidence of meaning.** Ranges that never meet are not always two
   meanings: a counter reset in two phases is one. Ranges whose assignments
   share a value (the field itself read alike: `timer - 1` everywhere) are
   one meaning. Booleans are never split: two values are no evidence of two
   meanings. The door's ranges share nothing (`5` and `timer - 1` against
   `code`), so the field is split.
3. **Names.** Each meaning is named after the first state in which the
   field holds it (`opening timer`, `fault timer`). The report lists the
   split under "Choices". Review the names: the split is in the model and
   is reviewed like any change.

In the binding, a split attribute names the states in which the field holds
it. Conformance on the source compares it only there. A lift that read the
wrong meaning (the reset reading the countdown) is caught by the tests.

Joining ranges is always sound. If every assignment that reaches a state
belongs to one attribute, that attribute and the field hold the same value
there.

## Refusals

What the lifter does not read is refused, with its file and line:

- loops, `goto`, calls, local variables;
- division and bit operators;
- pointers and arrays in fields or parameters;
- a second enumeration field;
- integer types wider than 32 signed bits;
- a `case` that falls through to the next one;
- two paths between the same states that do different things. A
  transition's effects cannot depend on a condition yet. The refusal points
  at the `if` where the paths part.

Nothing is lifted by a guess.

## Limits

- One object type per source, with a state machine.
- Outcomes are compared as taken or not (`bool`) or not at all (`void`):
  the C does not say why an event was refused.
- The generated `no_std` Rust comes from the same model as the C, but it is
  not yet run back to back with the source.
- A named constant's name is not kept: the model writes its number.
