# Translating hand-written C, Python and Rust

`qed translate` turns hand-written embedded C (step 20a), Python (step
20d, [below](#python)) or Rust (step 18d, [below](#rust)) into a model, then generates C and `no_std` Rust from
that model. Nothing on the way is trusted by itself. The translation is
accepted only when the tests derived from the model give the same results
on the source, on the model and on both generated targets
([design](../research/translation.md)).

```sh
qed translate model/fixtures/translate/charger/charger.c --out translated
```

```text
lifted model/fixtures/translate/charger/charger.c into translated/charger.tuml (binding: translated/charger.binding.json)
qed: the model passes the gate
source C: 507 tests, 37371 steps, 11/11 transitions fired: agrees with the model on every step
generated C and no_std Rust into translated/generated
generated C: 507 tests, 37371 steps, 11/11 transitions fired: agrees with the model on every step
generated Rust: 507 tests, 37371 steps, 11/11 transitions fired: agrees with the model on every step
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
5. **Conformance on the targets.** The same tests run on the generated C
   (compiled with gcc) and on the generated `no_std` Rust (compiled with
   rustc and a driver; `qed conform DIR --model MODEL` on the crate's
   directory does the same alone).

`report.md` lists the assumptions, the choices, what stayed outside the
model, and the conformance results.

Conformance runs the source code: it imports the Python and compiles and
runs the C. Translate only code you would run anyway, or run `qed translate`
in a disposable sandbox; `--lift-only` lifts and gates without running
anything. A program under test is stopped after 10 s and a compiler after
60 s.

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

## Outside the model

Real files hold more than a state machine. What the lifter does not read
stays outside the model, and the report lists each item with its line and
the reason, under *Outside the model*:

- other structures, classes and functions, and fields of the object that
  are not plain values (pointers, arrays, nested types) or whose type is
  not lifted (`size_t`, `float`);
- in Python, what `__init__` sets to something other than a constant (a
  parameter of `__init__`, a call), what it sets under a condition, other
  statements of `__init__`, class attributes that are not constants, and
  methods whose names start with `_` or that are decorated;
- **event functions the lifter cannot read** (a loop, a `try`, a call in
  the body): they are set aside, and the model describes the object under
  its other events. Conformance drives those events only. A set-aside event
  may still change the state in the code, so the model is a view of the
  object, not all of it; the report says which events it leaves out. When
  most event functions return `bool` and some return nothing (or the other
  way round), the minority is set aside, as one binding shows every outcome
  alike.

An event that reads or sets a field outside the model is set aside, with
that field's reason. The parameters of `__init__` are passed `None` when
conformance runs the Python. A C object without a starting function starts
zeroed, as static storage does: in the state whose constant is 0. This is
an assumption in the report.

States that no transition read reaches from the initial state (only an
event set aside might reach them) stay outside the model too, with their
transitions: the tests drive the events read from the start, so the code is
never in those states during them.

If nothing is left, the file is refused: when no event remains, the
refusal gives the reason each was set aside, the first one first. An object known by its states
alone, with no other field lifted, gives a class that `has no attributes`.

`qed translate --lift-only` stops after the gate. It runs nothing from the
source, which suits code you have not read (the [translation
benchmark](../benchmarks/translate.md) uses it outside a sandbox).

## Refusals

What the lifter does not read in the object's own code is refused, with its
file and line:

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

## Python

```sh
qed translate model/fixtures/translate/coffee/coffee.py --out translated
```

```text
source Python: 385 tests, 37294 steps, 13/13 transitions fired: agrees with the model on every step
generated C: 385 tests, 37294 steps, 13/13 transitions fired: agrees with the model on every step
generated Rust: 385 tests, 37294 steps, 13/13 transitions fired: agrees with the model on every step
the translation is accepted: the source, the model and the target agree
```

The Python must keep its state in the **state idiom**:

- **The states** are an `Enum` (`IntEnum` and `StrEnum` too), whatever the
  values of its members (`auto()`, numbers, text).
- **The object** is the first class whose `__init__` sets a field to a
  member of that enumeration: that field is the state. `__init__` takes no
  parameter besides `self` and sets every other field to a constant
  (`self.cups = 0`, `self.temperature: int = COLD`); a field it does not
  set cannot be set elsewhere.
- **Each event** is a public method. It returns `True` or `False` (whether
  the event was taken) or nothing. It is refused by an exception: `raise`,
  or an `assert` that fails. Its body is made of `if`, `elif`, `else`,
  `match`, assignments to fields of `self` (also `+=` and `-=`), `return`,
  `raise`, `assert` and `pass`.
- **Tests of the state** may stand anywhere a condition does: an
  `if`/`elif` chain on the state, a guard clause (`if self.state is not
  Phase.OFF: raise ...`), `self.phase in (Phase.READY, Phase.TRAY_FULL)`,
  or `match self.phase:` with `case Phase.BREWING:`. The lifter decides
  them for each state in turn, so all of them become the same dispatch.
- **Constants** at the top of the module or of the class (`READY_TEMPERATURE
  = 92`, also `Class.NAME` and `self.NAME`) stand for their numbers; they
  are an idiom of the Python language model (`model/targets/python.tuml`).

Methods whose names start with `_`, decorated methods, functions, other
classes and `if __name__ == "__main__":` stay outside the model; the report
lists them.

**Types and ranges from evidence.** Python names have no types and its
integers no bounds (the Python language model says so), but a fixed-size
model needs both. The lifter proposes each from what the code shows, and
states it as an assumption with that evidence:

- the type of a field or parameter: its annotation (`int`, `bool`), else
  its initial value, else how it is used (compared with a number, used in
  a sum, tested as a condition), else the field it is stored in;
- the range of an integer: from the least to the greatest of the values the
  code gives it or compares it with (`assert 1 <= degrees <= 10` gives a
  parameter its range; `self.temperature + degrees >= READY_TEMPERATURE`
  bounds the field). A parameter must be compared with two values: one
  bounded on one side only is refused, with the hint to assert both
  limits.

A comparison that the range decides (the `assert` above, inside the range
it gives) is left out of the guards. The gate then checks the ranges: an
effect that can leave its range (a counter nothing bounds) is refused, and
the report says why. Conformance on the Python checks the rest, with
values at and beyond each bound.

A parameter named after the field it sets (`self.strong = strong`) is
named `new strong` in the model, and the report lists the choice.

A call made as a statement, whose value is not used, on something other
than `self` and not given `self` (`log.debug("start %s", self.mode)`,
`print(...)`) is an output the model does not describe. Its arguments may
read fields, but not call methods of `self`. The report lists each such
call as an assumption, that it does not change the object, and
conformance on the source checks it: the calls run, and what they print is
kept apart from the driver's results. A call to a method of `self` is not
read yet, and its event is set aside.

The coffee machine of `model/fixtures/translate/coffee/` lifts into:

```tuml
Model CoffeeMachine, version 1.
> Lifted from coffee.py by `qed translate` (step 20d). Ranges and initial
> values the Python leaves open are assumptions, marked as such below.

A CoffeeMachine has:
  - temperature: integer from 20 to 92, initially 20
    > Assumed: given 20 in __init__; Python integers have no bound, so the range is that of the values the code gives or compares it with (20, 92).
  - cups: integer from 0 to 8, initially 0
    > Assumed: given 0 in __init__; Python integers have no bound, so the range is that of the values the code gives or compares it with (0, 8).
  - strong: boolean, initially false
    > Assumed: given False in __init__.

State machine Behaviour for a CoffeeMachine:
  - states: Off (initial), Heating, Ready, Brewing, TrayFull
  - on power up, Off becomes Heating
  - on heat with degrees (integer from 1 to 10), Heating becomes Ready if the temperature plus the degrees is at least 92, then set the temperature to 92
  - on heat with degrees (integer from 1 to 10), Heating becomes Heating if the temperature plus the degrees is less than 92, then set the temperature to the temperature plus the degrees
  - on brew with new strong (boolean), Ready becomes Brewing if the cups is less than 8, then set the cups to the cups plus 1 and set the strong to the new strong
  - on done, Brewing becomes TrayFull if the cups is at least 8
  - on done, Brewing becomes Ready if the cups is less than 8
  - on empty tray, Ready becomes Ready, then set the cups to 0
  - on empty tray, TrayFull becomes Ready, then set the cups to 0
  - on shut down, Off becomes Off, then set the temperature to 20
  - on shut down, Heating becomes Off, then set the temperature to 20
  - on shut down, Ready becomes Off, then set the temperature to 20
  - on shut down, Brewing becomes Off, then set the temperature to 20
  - on shut down, TrayFull becomes Off, then set the temperature to 20
```

## Rust

```sh
qed translate model/fixtures/translate/kettle/kettle.rs --out translated
```

```text
source Rust: 457 tests, 36836 steps, 9/9 transitions fired: agrees with the model on every step
generated C: 457 tests, 36836 steps, 9/9 transitions fired: agrees with the model on every step
generated Rust: 457 tests, 36836 steps, 9/9 transitions fired: agrees with the model on every step
the translation is accepted: the source, the model and the target agree
```

The Rust must keep its state in the **state idiom**:

- **The states** are an `enum` of unit variants (`Empty`, `Filled`, …),
  with or without values.
- **The object** is the first `struct` with a field of that type: that
  field is the state. It is made by a constructor that takes nothing:
  `fn new() -> Self`, else `Default::default`, whose body is the structure
  literal (`Kettle { mode: Mode::Empty, water: 0, … }`) with a constant for
  each field.
- **Each event** is a `pub fn` taking `&mut self`. It returns `bool`,
  `Result<_, _>` (`Ok` is taken, `Err` is not) or nothing; a panic, from a
  failed `assert!` or `panic!`, means the event was not taken. Its body is
  made of `if`, `else`, `match`, assignments to fields (`self.water = …`,
  also `+=` and `-=`), `return`, tail values (`true`, `Ok(())`, `Err(…)`),
  `assert!`, `panic!` and output macros (`println!`, `log::info!`, …,
  which change nothing).
- **Bindings, queries and helpers** are read where they are used:
  `let hotter = self.temperature + degrees;` stands for its value
  wherever `hotter` appears; a query (`fn fits(&self, more: u8) -> bool`,
  `let` bindings then one value) stands for its value with the call's
  arguments; a helper (`fn cool(&mut self)`, returning nothing, without an
  early `return`) stands for its statements; `matches!(self.mode,
  Mode::Filled | Mode::KeepingWarm)` is the test it makes. A binding
  read after a field its value reads was assigned (`let m = self.n;
  self.n = 1; m < 3`) is refused rather than misread, as are `let mut`,
  and helpers that call themselves.
- **Tests of the state** may be a `match self.mode` (arms in order, `|` and
  guards included: `Mode::Heating if degrees <= 10 => …`), an `if` chain or
  a guard clause (`if self.mode != Mode::Filled { return Err(…); }`); each
  event is decided state by state, as for Python.
- **Constants** (`const BOILING: u8 = 100;`) stand for their numbers; they
  are an idiom of the Rust language model (`model/targets/rust.tuml`).
- **Types and ranges** come from the Rust types, as the Rust language model
  gives them (`u8` is 0 to 255), stated as assumptions; integers wider than
  32 signed bits (`u32`, `u64`, `usize`) are refused.

Queries and helpers are not events: they stay outside the model, as do
other private methods, trait implementations, free functions and other
types; the report lists them. Conformance copies the source and appends a driver as a child module,
so it reads private fields without changing the code, and builds it with
`rustc` in debug, where arithmetic that leaves its type panics. An
argument the parameter's type cannot hold (`-1` for a `u16`) is no call
the Rust can receive: the event is not taken, as the model says.

## Learning what the code does

Conformance runs tests the model chooses. `qed conform --learn` also
**learns** the code: active automata learning (L*, with Rivest and
Schapire's counterexample analysis) asks the code words of inputs and
builds the smallest machine that answers them as the code does, looking
only at what each step answers (the outcome) and the state the object is
then in, not at the values of its fields.

```sh
qed translate model/fixtures/translate/keypad/keypad.rs --out keypad --lift-only
qed conform model/fixtures/translate/keypad --model keypad/keypad.tuml \
  --binding keypad/keypad.binding.json --learn --machine keypad/learned.md
```

```text
Keypad: learned 6 states over 12 inputs from the Rust (898 queries, 3197 steps, 8 runs)
Keypad: the learned machine is the model's: the Rust answers every sequence of these inputs as the model does, if it has at most 6 states (the queries are a complete test suite for that many)
```

The model does the two parts learning usually needs by hand:

- **The inputs** (the mapper): each event, with the ends of each
  parameter's range and the values around each number its conditions
  compare it with (`enter(1233)`, `enter(1234)`, `enter(1235)`, `enter(0)`,
  `enter(65535)`), every value of an enumeration and both truth values.
- **The equivalence check**: each hypothesis is compared with the model
  itself, by a search over both together, which gives the shortest word
  they answer differently. If the code answers that word as the model
  does, learning goes on; if not, the code does not conform, and the word
  is the shortest test that shows it:

```text
Keypad: the Rust answers differently from the model after:
  enter(0)
  enter(0)
  enter(0)
  model: ok 3
  Rust:  ok 0
```

When the learned machine is the model's, the verdict is stated at its real
strength: every query of the final table, taken together, is a complete
test suite (the W-method) for implementations with at most that many
states. `--extra K` adds K inputs in the middle of each test, for K more
states. The learned machine is written as a diagram with `--machine
FILE.md`; a counter of the code is unrolled there (the keypad's wrong
codes are `Locked 1`, `Locked 2`, `Locked 3`), which is why counters belong
in the model as integer attributes, not states (the kettle learns as 1905
states, with 824,665 queries: minutes, not seconds). Learning works for
hand-written C, Python and Rust through their bindings.

## Limits

- One object type per source, with a state machine.
- Outcomes are compared as taken or not (`bool`, or an exception) or not at
  all (`void`): the source does not say why an event was refused.
- A named constant's name is not kept: the model writes its number.
- Words the model language reserves (`on`, `is`, `set`, `to`, ...) are left
  out of names, and the report lists each choice (`is_alive` is the event
  `alive`). A name made only of reserved words (`clear`), or one that then
  equals another name, is refused: rename it in the source.
- Rust: no `let mut`, loops, `if let`, calls other than of the object's
  queries and helpers, division, references or data-carrying variants in
  events (such events are set aside, with their line).
- Learning: the code is assumed to answer the same word the same way
  every time; a class that calls operations of the integrator is not
  learned yet; machines larger than the limits (5000 states) are reported
  as not learned in full.
- Python: no loops, calls whose value is used or that reach `self`, local
  variables, text, floats, `None` or collections in events (such events are set aside); the generated Rust
  is driven back to back without lists, queries or operations of the
  integrator.
