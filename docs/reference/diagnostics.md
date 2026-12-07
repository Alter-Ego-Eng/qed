# Diagnostics

## Parser errors

`line L, column C: message`, for example
`line 12, column 7: Order has no attribute "discount"`.
The parser stops at the first error.

## Gate diagnostics

The Lean gate (`qed check FILE`) reports **every** problem of a model in one
pass. Each diagnostic names the element by its qualified ID, a stable rule ID, a
message and a deterministic fix hint:

```json
{
  "element": "Order.Lifecycle.Archived",
  "hint": "add a transition that ends in Archived, or remove the state",
  "message": "state Archived cannot be reached from the initial state",
  "rule": "SM.Reachable",
  "severity": "Error"
}
```

`qed check FILE --json` prints the list as JSON; without `--json` it prints:

```text
error[SM.Reachable] Order.Lifecycle.Archived: state Archived cannot be reached from the initial state
  hint: add a transition that ends in Archived, or remove the state
```

Ordering and cascades:

- Name rules come first, then structural rules, then state machines, then expressions. Root
  causes come before what they may cause.
- Duplicates are removed.
- Known cascades are suppressed: while a state machine has no valid initial
  state (`SM.Initial`), its states are not also reported as unreachable.

**Soundness.** For each rule family there is a theorem in `lean/Qed/Gate/`
stating that an empty report implies the family's specification (a Lean `Prop`).
`Qed.gate_sound` combines them: if `qed check` reports nothing, the model meets
`Qed.Spec`. CI fails if any proof uses `sorry`.

## Rules

| Rule | Element | Specification |
| --- | --- | --- |
| `S.Identifier` | any named element | the name is an identifier: `Order` (capital, letters and digits) or `itemCount` (lowercase first) |
| `S.UniqueId` | any element | every id is used by exactly one element |
| `S.Superclass` | class | `is a kind of` names a declared class |
| `S.TypeResolves` | attribute | the type is a primitive or a declared enumeration or class |
| `S.Multiplicity` | attribute | `0 ≤ lower`, and `1 ≤ upper` and `lower ≤ upper` when bounded |
| `S.AssociationEnds` | association | at least two ends |
| `S.AssociationEnd` | association end | refers to a declared class, valid multiplicity |
| `SM.Initial` | state machine | the initial state is one of its states |
| `SM.Endpoints` | transition | source and target are states of the machine |
| `SM.Reachable` | state | reachable from the initial state through transitions |
| `SM.FinalNoExit` | transition | does not leave a final state |
| `SM.Deterministic` | transition | an unguarded transition has no rival with the same source and event |
| `E.RuleType` | rule | the rule is a well-typed true/false condition |
| `E.GuardType` | transition | the `if` condition is a well-typed true/false condition |
| `E.AssignTarget` | transition | `set` targets a single-valued attribute of the class |
| `E.AssignType` | transition | the value's type fits the attribute (an integer fits a decimal) |

Typing rules for expressions (`HasType` in `lean/Qed/Gate/Expressions.lean`):

- `plus`, `minus`, `times`: numbers; integer with integer gives integer,
  otherwise decimal.
- `is less than`, `is at most`, `is greater than`, `is at least`: numbers;
  the result is true/false.
- `is equal to`, `is not equal to`: the same type, or two numbers.
- `and`, `or`, `not`: true/false.
- `negative`: a number.
- Only single-valued attributes (upper bound 1) can be used in expressions.

## Planned

- `expected` / `actual` fields and a `cause` link from follow-on errors to
  their root cause.
- Source positions: mapping element IDs back to `.tuml` lines.
- Markdown rendering for review.
