/-
The bounded-view gate (step 21e): the bounded view qed gives a fixed-size
cartridge (`qed view MODEL --target T`, `model/self/bounded.tuml`) is
exactly the view this file computes from the model.

`viewOf` is written here independently of the Rust (`bounded::view`): each
class in the model's order with its values (an integer needs a range
within 32 bits, a list a maximum, a single value an initial value) and its
events (each name once, in the order it first appears in the machine, with
all its transitions in the machine's order and the parameters they share).
It does not say why a target refuses a model: when it has no view, a view
given for the model is wrong. `check` reports which part of which class
differs; `sound` proves that no diagnostic means `viewOf m v.target = some
v`.

With the procedure gate (`Qed.Procedures`) and the refinement proof
(`Qed.Refinement`), this links each model to what its procedures do: the
view is the model's, the procedures are the view's, and they do what the
transitions do.
-/
import QedSelf.Bounded
import Qed.Report
import Qed.Model

namespace Qed.ViewGate
open Qed.Diagnostics (ViewRule)
open Qed Qed.IR
open Qed.Bounded (View BoundedClass Param Kind BoundedOperation)

/-- How a typed value is stored: integers with a range within 32 bits,
booleans and enumeration values. -/
def kind (t : TypeRef) (r : Option Range) : Option Kind :=
  match t, r with
  | .PrimTypeRef .Int, some r =>
    if -2147483648 ≤ r.min ∧ r.max ≤ 2147483647 then
      some (.IntKind { min := r.min, max := r.max })
    else none
  | .PrimTypeRef .Bool, _ => some .BoolKind
  | .EnumTypeRef e, _ => some (.EnumKind e)
  | _, _ => none

/-- `some none` for a single value, `some (some n)` for a list of at most
`n`; `none` when neither (an optional value, a list without a maximum). -/
def capacity (m : Multiplicity) : Option (Option Int) :=
  match m.lower, m.upper with
  | 1, some 1 => some none
  | 0, some n => if n == 1 then none else some (some n)
  | _, _ => none

def value (a : Attribute) : Option Qed.Bounded.Value := do
  if a.kind != .Value then none
  let cap ← capacity a.multiplicity
  if cap.isNone && a.initial.isNone then none
  let k ← kind a.type a.range
  some { «attribute» := a.id, kind := k, capacity := cap }

def param (p : Parameter) : Option Param :=
  (kind p.type p.range).map fun k => { name := p.name, kind := k, capacity := none }

/-- The event of a name: all the machine's transitions on it, which must
share their parameters. -/
def event (ts : List Transition) (name : String) : Option Qed.Bounded.Event := do
  let on := ts.filter (·.event.name == name)
  let first ← on.head?
  if !(on.all (·.event.params == first.event.params)) then none
  let params ← first.event.params.toList.mapM param
  some { name, params := params.toArray, transitions := (on.map (·.id)).toArray }

def events (sm : StateMachine) : Option (List Qed.Bounded.Event) :=
  let ts := sm.transitions.toList
  (ts.map (·.event.name)).eraseDups.mapM (event ts)

def boundedClass (c : Class) : Option BoundedClass := do
  if c.superclass.isSome || c.abstract then none
  let values ← c.attrs.toList.mapM value
  let evs ← match c.statemachine with
    | some sm => events sm
    | none => some []
  some { «class» := c.id, values := values.toArray, machine := c.statemachine.map (·.id),
         events := evs.toArray }

def operation (o : Operation) : Option BoundedOperation := do
  let params ← o.params.toList.mapM fun p =>
    (kind p.type p.range).map fun k => ({ name := p.name, kind := k, capacity := p.capacity } : Param)
  let result ← kind o.result.type o.result.range
  some { operation := o.id, params := params.toArray, result, refuses := o.refuses }

/-- The bounded view of a model, if it has one. -/
def viewOf (m : Model) (target : String) : Option View := do
  if !m.associations.isEmpty then none
  let classes ← m.classes.toList.mapM boundedClass
  let operations ← m.operations.toList.mapM operation
  some { model := m.name, target, classes := classes.toArray, operations := operations.toArray }

def Spec (v : View) (m : Model) : Prop := viewOf m v.target = some v

/-! ## Diagnostics -/

def fix : String := "regenerate the view from the model (`qed view`)"

def classDiagnostics (got : BoundedClass) (want : Option BoundedClass) (c : Class) : List Diagnostic :=
  match want with
  | none => [err c.id ViewRule.BFaithful
      s!"the class {c.name} has no bounded form, yet the view gives one" fix]
  | some w =>
    if got.«class» != w.«class» then
      [err c.id ViewRule.BFaithful s!"the view gives {got.«class»} where the model has {w.«class»}" fix]
    else
      (if got.values != w.values then
        [err c.id ViewRule.BFaithful s!"the values of {c.name} differ from its attributes" fix] else []) ++
      (if got.machine != w.machine then
        [err c.id ViewRule.BFaithful s!"the machine of {c.name} differs from the model's" fix] else []) ++
      (if got.events.map (·.name) != w.events.map (·.name) then
        [err c.id ViewRule.BFaithful
          s!"the events of {c.name} are {got.events.toList.map (·.name)}, the model's {w.events.toList.map (·.name)}" fix]
       else (got.events.toList.zip w.events.toList).filterMap fun (g, e) =>
        if g == e then none
        else some (err s!"{c.id}.{e.name}" ViewRule.BFaithful
          s!"the event {e.name} of {c.name} differs from the model: {if g.transitions != e.transitions then "its transitions" else "its parameters"}" fix))

/-- The differences between a view and the model's. -/
def differences (v : View) (m : Model) : List Diagnostic :=
  (if v.model != m.name then [err v.model ViewRule.BFaithful s!"the view is of {v.model}, not {m.name}" fix]
   else []) ++
  (if !m.associations.isEmpty then
    [err m.name ViewRule.BFaithful "a model with associations has no bounded view" fix] else []) ++
  (if v.classes.size != m.classes.size then
    [err m.name ViewRule.BFaithful s!"{v.classes.size} classes instead of {m.classes.size}" fix]
   else (v.classes.toList.zip m.classes.toList).flatMap fun (g, c) =>
    classDiagnostics g (boundedClass c) c) ++
  (if v.operations.toList.map some != m.operations.toList.map operation then
    [err m.name ViewRule.BFaithful "the operations differ from the model's" fix] else [])

/-- The differences, or one diagnostic for the whole: never nothing. -/
def orWhole (model : String) (found : List Diagnostic) : List Diagnostic :=
  if found.isEmpty then [err model ViewRule.BFaithful "the view differs from the model's" fix] else found

theorem orWhole_ne_nil (model : String) (found : List Diagnostic) : orWhole model found ≠ [] := by
  unfold orWhole
  split
  · exact List.cons_ne_nil _ _
  · rename_i hne
    intro h
    rw [h] at hne
    exact hne rfl

def check (v : View) (m : Model) : List Diagnostic :=
  if viewOf m v.target = some v then [] else orWhole m.name (differences v m)

theorem sound (v : View) (m : Model) (h : check v m = []) : Spec v m := by
  unfold check at h
  unfold Spec
  by_cases he : viewOf m v.target = some v
  · exact he
  · simp only [he, ↓reduceIte] at h
    exact absurd h (orWhole_ne_nil _ _)

end Qed.ViewGate
