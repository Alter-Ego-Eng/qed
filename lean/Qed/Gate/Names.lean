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

/-- Type, value, state, state machine and association names: `Order`, `EUR`. -/
def isUpperName (s : String) : Bool :=
  match s.toList with
  | c :: cs => c.isUpper && cs.all Char.isAlphanum
  | [] => false

/-- Attribute, rule, event, parameter and end names: `itemCount`. -/
def isLowerName (s : String) : Bool :=
  match s.toList with
  | c :: cs => c.isLower && cs.all Char.isAlphanum
  | [] => false

/-- A named element: its id, its name, and whether the name is capitalised. -/
structure Named where
  id : Id
  name : String
  upper : Bool

def ValidName (n : Named) : Prop :=
  (if n.upper then isUpperName n.name else isLowerName n.name) = true

instance (n : Named) : Decidable (ValidName n) := by unfold ValidName; infer_instance

def named (m : Model) : List Named :=
  m.enums.toList.flatMap (fun e =>
    ⟨e.id, e.name, true⟩ :: e.literals.toList.map fun l => ⟨l.id, l.name, true⟩)
  ++ m.classes.toList.flatMap (fun c =>
    ⟨c.id, c.name, true⟩
    :: c.attrs.toList.map (fun a => ⟨a.id, a.name, false⟩)
    ++ c.invariants.toList.map (fun i => ⟨i.id, i.name, false⟩))
  ++ (machines m).flatMap (fun sm =>
    ⟨sm.id, sm.name, true⟩
    :: sm.states.toList.map (fun s => ⟨s.id, s.name, true⟩)
    ++ sm.transitions.toList.flatMap (fun t =>
      ⟨t.id, t.event.name, false⟩ :: t.event.params.toList.map fun p => ⟨t.id, p.name, false⟩))
  ++ m.associations.toList.flatMap (fun a =>
    ⟨a.id, a.name, true⟩ :: a.ends.toList.map fun e => ⟨e.id, e.name, false⟩)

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
