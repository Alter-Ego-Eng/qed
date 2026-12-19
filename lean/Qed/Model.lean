/-
Views over the IR used by the rules: all ids, all attributes, all state
machines. Pure functions of the model; the specifications are stated over them.
-/
import Qed.IR
import QedRules

namespace Qed
open Qed.IR

def classIds (m : Model) : List Id := m.classes.toList.map (·.id)
def enumIds (m : Model) : List Id := m.enums.toList.map (·.id)
/-- Types of other models named before they are known (step 32a). -/
def forwardIds (m : Model) : List Id :=
  (m.declared.toList.filter (·.model.isSome)).map (·.id)

def allAttrs (m : Model) : List Attribute := m.classes.toList.flatMap (·.attrs.toList)

def machines (m : Model) : List StateMachine := m.classes.toList.filterMap (·.statemachine)

def stateIds (sm : StateMachine) : List Id := sm.states.toList.map (·.id)

def smStates (m : Model) : List (StateMachine × State) :=
  (machines m).flatMap fun sm => sm.states.toList.map (sm, ·)

def smTransitions (m : Model) : List (StateMachine × Transition) :=
  (machines m).flatMap fun sm => sm.transitions.toList.map (sm, ·)

/-- Every element id in the model, in a fixed order. -/
def allIds (m : Model) : List Id :=
  enumIds m
  ++ m.enums.toList.flatMap (fun e => e.literals.toList.map (·.id))
  ++ classIds m
  ++ (allAttrs m).map (·.id)
  ++ m.classes.toList.flatMap (fun c => c.invariants.toList.map (·.id))
  ++ (machines m).map (·.id)
  ++ (smStates m).map (·.2.id)
  ++ (smTransitions m).map (·.2.id)
  ++ m.associations.toList.map (·.id)
  ++ m.associations.toList.flatMap (fun a => a.ends.toList.map (·.id))

/-- `none` when `P` holds, otherwise the diagnostic. -/
def require (P : Prop) [Decidable P] (d : Diagnostic) : Option Diagnostic :=
  if P then none else some d

theorem require_sound {P : Prop} [Decidable P] {d : Diagnostic}
    (h : require P d = none) : P := by
  unfold require at h
  by_cases hp : P
  · exact hp
  · simp [hp] at h

/-- A rule of a metamodel decides; the per-element checks only say where it
fails (step 28c). Nothing when the rule holds; otherwise what the checks
report, or `d` if they find nothing, so that an empty report always means
the rule holds. -/
def byRule (P : Prop) [Decidable P] (found : List Diagnostic) (d : Diagnostic) :
    List Diagnostic :=
  if P then [] else if found.isEmpty then [d] else found

theorem byRule_sound {P : Prop} [Decidable P] {found : List Diagnostic} {d : Diagnostic}
    (h : byRule P found d = []) : P := by
  unfold byRule at h
  by_cases hp : P
  · exact hp
  · simp only [hp, ite_false] at h
    split at h <;> simp_all

end Qed
