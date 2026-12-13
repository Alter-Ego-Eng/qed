/-
State-machine rules: the initial state and transition endpoints exist, every
state is reachable, final states have no way out, and transitions are
deterministic. Reachability is specified inductively and checked by a bounded
closure computation that is proved sound.
-/
import Qed.Report
import Qed.Model

namespace Qed.StateMachines
open Qed.Diagnostics (ModelRule)
open Qed Qed.IR

/-! ## Specifications -/

/-- States that some sequence of transitions leads to from the initial state. -/
inductive Reachable (sm : StateMachine) : Id → Prop
  | initial : Reachable sm sm.initial
  | step (t : Transition) : t ∈ sm.transitions.toList →
      Reachable sm t.source → Reachable sm t.target

/-- Generated from the rule "the initial state is a state" of
`model/self/qed.tuml`. -/
abbrev InitialOk := StateMachine.theInitialStateIsAState

theorem initial_mem {sm : StateMachine} (h : InitialOk sm) : sm.initial ∈ stateIds sm := by
  obtain ⟨s, hs, he⟩ := h
  exact List.mem_map.mpr ⟨s, hs, he⟩

/-- Generated from the rule "transition ends are states" of
`model/self/qed.tuml`. -/
abbrev EndpointsOk := StateMachine.transitionEndsAreStates

/-- Generated from the rule "no exit from a final state" of
`model/self/qed.tuml`. -/
abbrev NoExitFromFinal := StateMachine.noExitFromAFinalState

/-- No two transitions without a condition have the same source and event.
Generated from the rule "transitions are deterministic" of
`model/self/qed.tuml` (`no two transitions such that … have the same …`). -/
abbrev Deterministic := StateMachine.transitionsAreDeterministic

def Spec (m : Model) : Prop :=
  (∀ sm ∈ machines m, InitialOk sm)
  ∧ (∀ p ∈ smTransitions m, EndpointsOk p.1 p.2)
  ∧ (∀ p ∈ smStates m, Reachable p.1 p.2.id)
  ∧ (∀ p ∈ smTransitions m, NoExitFromFinal p.1 p.2)
  ∧ (∀ sm ∈ machines m, Deterministic sm)

/-! ## Reachability -/

/-- The states reached from the initial state, by the search of `QedRules`
(proved sound and complete there). -/
def reachableIds (sm : StateMachine) : List Id :=
  QedRules.reach (sm.transitions.toList.map fun t => (t.source, t.target)) sm.initial

/-! ## Checker -/

def initialExists (sm : StateMachine) : Option Diagnostic :=
  require (InitialOk sm)
    (err sm.id ModelRule.SMInitial s!"the initial state {sm.initial} is not a state of {sm.name}"
      "mark one of the listed states as (initial)")

def endpoints (p : StateMachine × Transition) : Option Diagnostic :=
  require (EndpointsOk p.1 p.2)
    (err p.2.id ModelRule.SMEndpoints s!"{sentence p.2} uses a state that is not in the states line"
      "add the state to the states line, or fix the state name")

/-- Silent while the initial state is missing: `SM.Initial` is the root cause.
Generated from the rule "every state is reachable" of `model/self/qed.tuml`. -/
def reachable (p : StateMachine × State) : Option Diagnostic :=
  if p.1.initial ∉ stateIds p.1 then none
  else require (StateMachine.everyStateIsReachable p.1 p.2) (err p.2.id ModelRule.SMReachable
    s!"state {p.2.name} cannot be reached from the initial state"
    s!"add a transition that ends in {p.2.name}, or remove the state")

def noExitFromFinal (p : StateMachine × Transition) : Option Diagnostic :=
  require (NoExitFromFinal p.1 p.2)
    (err p.2.id ModelRule.SMFinalNoExit s!"{sentence p.2} leaves the final state {lastSegment p.2.source}"
      "remove the transition, or make its source state not final")

/-- The transitions without a condition that another one without a condition
competes with (same source, same event), in order: what the diagnostics name.
Only their text depends on it; `deterministic_sound` needs none of it. -/
def rivals (sm : StateMachine) : List Transition :=
  let ts := sm.transitions.toList.zipIdx
  let alone (t : Transition) := t.guard.isNone
  (ts.filter fun (t, i) => alone t && ts.any fun (u, j) =>
    i != j && alone u && u.source == t.source && u.event.name == t.event.name).map (·.1)

/-- One error per competing transition; at the machine if none is found. -/
def deterministic (sm : StateMachine) : List Diagnostic :=
  if Deterministic sm then []
  else
    let hint := "add an \"if\" condition to one of them, or merge them"
    match rivals sm with
    | [] => [err sm.id ModelRule.SMDeterministic
        s!"two transitions of {sm.name} without an \"if\" condition leave one state on one event" hint]
    | u :: us => (u :: us).map fun u => err u.id ModelRule.SMDeterministic
        s!"{sentence u} has no \"if\" condition, but another transition from {lastSegment u.source} on {u.event.name} competes with it" hint

theorem deterministic_sound {sm : StateMachine} (h : deterministic sm = []) : Deterministic sm := by
  unfold deterministic at h
  split at h
  next hd => exact hd
  next =>
    split at h <;> simp at h

def check (m : Model) : List Diagnostic :=
  report (machines m) initialExists
  ++ report (smTransitions m) endpoints
  ++ report (smStates m) reachable
  ++ report (smTransitions m) noExitFromFinal
  ++ (machines m).flatMap deterministic

/-! ## Soundness -/

/-- Reaching a state through the transitions' edges is reaching it. -/
theorem reaches_reachable {sm : StateMachine} {b : Id}
    (h : QedRules.Reaches (sm.transitions.toList.map fun t => (t.source, t.target)) sm.initial b) :
    Reachable sm b := by
  induction h with
  | refl => exact .initial
  | step he _ ih =>
    obtain ⟨t, ht, rfl⟩ := List.mem_map.mp he
    exact .step t ht ih

theorem reachableIds_sound {sm : StateMachine} {x : Id} (h : x ∈ reachableIds sm) :
    Reachable sm x :=
  reaches_reachable (QedRules.reach_sound h)

theorem reachable_sound {p : StateMachine × State} (hi : p.1.initial ∈ stateIds p.1)
    (h : reachable p = none) : Reachable p.1 p.2.id := by
  unfold reachable at h
  simp only [hi, not_true_eq_false, ↓reduceIte] at h
  exact reaches_reachable (require_sound h)

theorem smStates_machine {m : Model} {p : StateMachine × State} (hp : p ∈ smStates m) :
    p.1 ∈ machines m := by
  unfold smStates at hp
  obtain ⟨sm, hsm, hmap⟩ := List.mem_flatMap.mp hp
  obtain ⟨s, _, rfl⟩ := List.mem_map.mp hmap
  exact hsm

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  have h5 := append_eq_nil_right h
  have h4 := append_eq_nil_right (append_eq_nil_left h)
  have h3 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left h))
  have h2 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h)))
  have h1 := append_eq_nil_left (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h)))
  exact ⟨fun sm hs => require_sound (report_sound h1 sm hs),
    fun p hp => require_sound (report_sound h2 p hp),
    fun p hp => reachable_sound
      (initial_mem (require_sound (report_sound h1 p.1 (smStates_machine hp))))
      (report_sound h3 p hp),
    fun p hp => require_sound (report_sound h4 p hp),
    fun sm hs => deterministic_sound (List.flatMap_eq_nil_iff.mp h5 sm hs)⟩

end Qed.StateMachines
