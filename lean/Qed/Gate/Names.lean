/-
Name rules: every name in the IR has the shape of an identifier, so no markup
or other stray character can reach generated code (table names, types,
functions). The `.tuml` lexer already guarantees this; the rule also covers IR
written by other tools.
-/
import Qed.Report
import Qed.Model

namespace Qed.Names
open Qed.Diagnostics (ModelRule)
open Qed Qed.IR

/-- A named element: its id, its name, whether the name is capitalised (for
the hint), and whether it meets the rule "the name of … is an identifier" of
its class in `model/self/qed.tuml` (a capital or a lowercase first letter,
then letters and digits; generated). -/
structure Named where
  id : Id
  name : String
  upper : Bool
  ok : Bool

def ValidName (n : Named) : Prop := n.ok = true

instance (n : Named) : Decidable (ValidName n) := by unfold ValidName; infer_instance

def named (m : Model) : List Named :=
  m.enums.toList.flatMap (fun e =>
    ⟨e.id, e.name, true, decide (Enum.theNameOfAnEnumerationIsAnIdentifier e)⟩
    :: e.literals.toList.map fun l =>
      ⟨l.id, l.name, true, decide (EnumLiteral.theNameOfAValueOfAnEnumerationIsAnIdentifier l)⟩)
  ++ m.classes.toList.flatMap (fun c =>
    ⟨c.id, c.name, true, decide (Class.theNameOfAClassIsAnIdentifier c)⟩
    :: c.attrs.toList.map (fun a =>
      ⟨a.id, a.name, false, decide (Attribute.theNameOfAnAttributeIsAnIdentifier a)⟩)
    ++ c.invariants.toList.map (fun i =>
      ⟨i.id, i.name, false, decide (Invariant.theNameOfARuleIsAnIdentifier i)⟩))
  ++ (machines m).flatMap (fun sm =>
    ⟨sm.id, sm.name, true, decide (StateMachine.theNameOfAStateMachineIsAnIdentifier sm)⟩
    :: sm.states.toList.map (fun s =>
      ⟨s.id, s.name, true, decide (State.theNameOfAStateIsAnIdentifier s)⟩)
    ++ sm.transitions.toList.flatMap (fun t =>
      ⟨t.id, t.event.name, false, decide (Event.theNameOfAnEventIsAnIdentifier t.event)⟩
      :: t.event.params.toList.map fun p =>
        ⟨t.id, p.name, false, decide (Parameter.theNameOfAParameterIsAnIdentifier p)⟩))
  ++ m.associations.toList.flatMap (fun a =>
    ⟨a.id, a.name, true, decide (Association.theNameOfAnAssociationIsAnIdentifier a)⟩
    :: a.ends.toList.map fun e =>
      ⟨e.id, e.name, false, decide (AssociationEnd.theNameOfAnAssociationEndIsAnIdentifier e)⟩)

def Spec (m : Model) : Prop := ∀ n ∈ named m, ValidName n

def nameOk (n : Named) : Option Diagnostic :=
  require (ValidName n)
    (err n.id ModelRule.SIdentifier
      s!"the name \"{n.name}\" is not an identifier"
      (if n.upper then "use a capital letter followed by letters and digits, such as Order"
       else "use lowercase words, such as item count"))

def check (m : Model) : List Diagnostic := report (named m) nameOk

theorem sound (m : Model) (h : check m = []) : Spec m :=
  fun n hn => require_sound (report_sound h n hn)

end Qed.Names
