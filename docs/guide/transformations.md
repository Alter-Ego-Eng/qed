# Model transformations

qed writes its own model transformations in qed. A transformation says how
instances of a **target metamodel** are made from instances of **source
metamodels**. It is written in the same controlled natural language as
models: a deterministic parser reads it, and an interpreter written in Rust
(`qed-transform`) runs it. The parser is hand-written and never backtracks,
and `qed fmt` prints the one canonical form.

The first transformation written this way is the one every fixed-size
cartridge relies on: what each event of a state machine does, from the
bounded view of a model
([`model/transformations/procedures.tuml`](../../model/transformations/procedures.tuml)).

## A first look

```tuml
Transformation Branches, version 1, from Qed to Procedure.
> One branch per transition of a state machine.

Make a Branch from a Transition:
  - transition: the id of the transition
  - source: the source of the transition
  - target: the target of the transition
  - guarded: whether the transition has a guard
```

- The header names the source metamodels, in order, and the target
  metamodel. Metamodels are models such as
  [`model/self/qed.tuml`](../../model/self/qed.tuml), found by their model
  name: next to the transformation, then in `model/self/`.
- `Make a Branch from a Transition:` is a **mapping**. It has one item per
  attribute of the made class, in any order. `qed check` refuses a mapping
  that leaves an attribute unset, sets one twice, or names one the class does
  not have.
- Inside a mapping, the source object is named by its class in words:
  `BoundedClass` is `the bounded class`. When two source metamodels define a
  class of the same name, the first one wins; write `a Range of Qed` to name
  the other.
- The first mapping is the entry: it makes the output from the first input,
  or from every input when it has a source for each (`Make a Platform from
  a Model and a Profile:`).
- Two sources of one class need names: `Make a Pair from a Kind (the child)
  and a Kind (the parent):` reads them as `the child` and `the parent`.
- Several mappings may make one class from the same sources when each has a
  label: `Make a Secret, the token, from a Settings:` is chosen by `a
  Secret, the token, from the settings`.

## Values

| Written | Means |
| --- | --- |
| `the source of the transition` | an attribute; over a list, the attribute of each element, flattened |
| `the distinct source of ...` | the same, keeping the first of equal values |
| `the first of ...` | the first element of a list, or nothing |
| `each move of the moves of the event such that ...` | the elements of a list that meet a condition |
| `the Transition identified by ...`, `each Transition identified by ...` | the objects of that class with these ids, from any input |
| `a Branch from each move of ..., and the event` | the mapping that makes a `Branch` from these sources, once per element of the first; nothing gives nothing |
| `a Value from the guard of the transition` | when `Value` is abstract, the mapping that makes one of its kinds from an object of this kind (below) |
| `whether ...` | a condition as a truth value |
| `12`, `negative 3`, `"text"`, `true`, `false` | literals |
| `nothing` | no value, for an optional attribute; no element, for a list |
| `"/api/" followed by the plural of the table` | texts joined into one text (a number among texts is written in digits); otherwise a list of the parts, where a list adds its elements and nothing adds none |
| `the snake case of ...`, `the kebab case of ...`, `the plural of ...` | the naming conventions of the platform: `itemCount` is `item_count`, `item-count`; the plural of `order_line` is `order_lines` ([lowering](lowering.md)) |
| `("large" if the size of the kind is greater than 10, otherwise "small")` | the value of the first case whose condition holds, otherwise the last; as in models |
| `(a Secret, the url, from the settings followed by ...)` | a value in parentheses, where a single value is read |
| `each kind of the kinds of the shapes sorted by the name of the kind` | the elements in the order of a value of each (texts or numbers); equal ones stay in the list's order |

Objects already made by a mapping are read like the inputs' objects: `the
name of the secret`, where the secret was made a moment before, gives the
name the mapping wrote.

Inside a value, `followed by` joins whole values: `the name of the class
followed by "_id"` is the name, then `_id`. The object of `the ... of`, the
list of `each ... of`, the ids of `identified by` and the sources of `a ...
from` are single values, so they never take a `followed by` that comes
after them; parentheses make one value of a join.

**Derived attributes** add a name to a source class for the whole
transformation:

```text
The moves of an Event are each Transition identified by the transitions of the event.
```

One written with `are` is a list: a single value is a list of one, nothing
an empty list. A derived attribute may use itself, as the chain of a
class's ancestors does:

```text
The chain of a Kind are (the chain of the Kind identified by the parent of the kind followed by the kind if the kind has a parent, otherwise the kind).
```

A cycle (a kind that is its own ancestor) stops with an error after 64
derived attributes computed within one another, rather than running
forever.

## Kinds

A mapping may make an abstract class. `a Value from the guard of the
transition` then picks, among the mappings that make a kind of `Value`, the
one whose source is closest to the object's own class, as ATL's rules do.
The procedure transformation turns each kind of expression into a value
this way:

```text
Make a Constant from an IntLit:
  - value: the value of the int lit

Make a Binary from a Binary:
  - operator: the op of the binary
  - left: a Value from the lhs of the binary
  - right: a Value from the rhs of the binary
```

Two mappings equally close to an object are an error, and so is an object
of a kind no mapping makes.

## Conditions

These forms are the model language's own:
- comparisons: `is equal to`, `is not equal to`, `is less than`,
  `is greater than`, `is at least`, `is at most`;
- `there is an other of ... such that ...`;
- `not (...)`.

As in models, `and` and `or` are never mixed without parentheses.

Two forms belong to transformations:
- `the move has a guard` and `the other has no guard`: an optional value is
  present, or a list has an element;
- `there is a Call within ... such that ...`: any object of that class
  contained in the value, at any depth.

## Running and checking

```text
qed check model/transformations/procedures.tuml
qed fmt --check model/transformations/procedures.tuml
qed view model/domain/pump.tuml --target c > view.json
qed parse model/domain/pump.tuml > pump.json
qed transform model/transformations/procedures.tuml --input view.json --input pump.json
```

Inputs and output are canonical JSON, so the output is the same, byte for
byte, as the output of `qed view MODEL --target c --procedures`, which runs
the same transformation inside qed.

## How a transformation is trusted

Five checks keep the procedure transformation honest:

- **A hand-written Rust oracle**
  (`qed_cartridge_api::procedure::oracle`). It must give the same procedures
  on every model of the repository, for both the C and the Rust targets.
  Seven edits of the transformation (a guard test reversed, `distinct`
  dropped, the wrong attribute read) must each give a wrong result on some
  model.
- **An interpreter of procedures** (`qed-sim`). It agrees with the
  interpreter of models at every step of the tests derived from every model.
- **A Lean gate** (`lean/Qed/Procedures.lean`, rule `P.Refines`). The
  transformation is written a third time, in Lean (`ofView`), and the
  procedures qed makes, before the target's rewrites, must equal its
  result on every model and target the fixed-size targets accept
  (`scripts/check-gate.sh`; `qed view MODEL --target T --procedures
  --transformed` prints them, `qed-check --procedures VIEW IR PROCEDURES`
  compares). `Qed.Procedures.sound` proves that no diagnostic means
  equality; wrong refused states, branch order, guards, writes and ranges
  are each refused.
- **A refinement proof** (`lean/Qed/Refinement.lean`). Two semantics of an
  event, on an object and its arguments: the model's (the first transition
  from the object's state whose guard holds, in the machine's order;
  otherwise refused when every transition from that state has a guard, not
  allowed when none leaves it) and the procedure's (the first branch whose
  condition holds; otherwise refused in its refused states).
  `Qed.Refinement.refines` proves they agree for every object, every
  argument and every outside world (the results of operations, the room in
  lists, the rules checked on the result); `ofView_refines` applies it to
  every procedure the Lean transformation makes, so procedures that pass
  the gate above do what the model says. Values are integers, booleans,
  enumeration values, texts and lists: decimals are left out of this
  semantics, and so are the target's rewrites, which `qed-sim` checks.
- **A fixture** (`model/fixtures/transform/switch.tuml`). It holds the cases
  the domain models lack: parameters without a range, read or not.

## Limits

- No arithmetic yet, and texts are only joined and named (step 34b):
  transformations mostly build objects from objects. The rewrites that target models choose (step 21d,
  [targets](targets.md)) need positions and arithmetic, so they are written
  in Rust (`qed_cartridge_api::rewrite`) and checked back to back by
  `qed-sim`.
- Recursion is bounded by depth (64), not proved to terminate: step 35b
  plans structural recursion checked by the gate.
- Printers are Rust: they translate procedures, values included, to C,
  Rust and SystemVerilog (steps 21b and 21c), and decide nothing about what
  an event does.
