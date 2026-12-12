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

/-- An unguarded transition has no rival with the same source and event. -/
def Deterministic (sm : StateMachine) (t : Transition) : Prop :=
  t.guard = none → ∀ u ∈ sm.transitions.toList,
    u.id ≠ t.id → u.source = t.source → u.event.name = t.event.name → u.guard ≠ none

instance (sm : StateMachine) (t : Transition) : Decidable (Deterministic sm t) := by
  unfold Deterministic; infer_instance

def Spec (m : Model) : Prop :=
  (∀ sm ∈ machines m, InitialOk sm)
  ∧ (∀ p ∈ smTransitions m, EndpointsOk p.1 p.2)
  ∧ (∀ p ∈ smStates m, Reachable p.1 p.2.id)
  ∧ (∀ p ∈ smTransitions m, NoExitFromFinal p.1 p.2)
  ∧ (∀ p ∈ smTransitions m, Deterministic p.1 p.2)

/-! ## Reachability by closure -/

def closeStep (sm : StateMachine) (S : List Id) : List Id :=
  S ++ (sm.transitions.toList.filter (fun t => S.contains t.source)).map (·.target)

def closure (sm : StateMachine) : Nat → List Id
  | 0 => [sm.initial]
  | n + 1 => closeStep sm (closure sm n)

/-- Enough rounds: every round adds at least one state or changes nothing. -/
def reachableIds (sm : StateMachine) : List Id := closure sm sm.states.size

theorem closure_sound (sm : StateMachine) :
    ∀ n, ∀ x ∈ closure sm n, Reachable sm x := by
  intro n
  induction n with
  | zero =>
    intro x hx
    simp [closure] at hx
    subst hx
    exact .initial
  | succ n ih =>
    intro x hx
    simp only [closure, closeStep, List.mem_append, List.mem_map, List.mem_filter] at hx
    rcases hx with hx | ⟨t, ⟨ht, hs⟩, rfl⟩
    · exact ih x hx
    · exact .step t ht (ih t.source (List.elem_iff.mp hs))

/-! ## Checker -/

def initialExists (sm : StateMachine) : Option Diagnostic :=
  require (InitialOk sm)
    (err sm.id ModelRule.SMInitial s!"the initial state {sm.initial} is not a state of {sm.name}"
      "mark one of the listed states as (initial)")

def endpoints (p : StateMachine × Transition) : Option Diagnostic :=
  require (EndpointsOk p.1 p.2)
    (err p.2.id ModelRule.SMEndpoints s!"{sentence p.2} uses a state that is not in the states line"
      "add the state to the states line, or fix the state name")

/-- Silent while the initial state is missing: `SM.Initial` is the root cause. -/
def reachable (p : StateMachine × State) : Option Diagnostic :=
  if p.1.initial ∉ stateIds p.1 then none
  else if p.2.id ∈ reachableIds p.1 then none
  else some (err p.2.id ModelRule.SMReachable
    s!"state {p.2.name} cannot be reached from the initial state"
    s!"add a transition that ends in {p.2.name}, or remove the state")

def noExitFromFinal (p : StateMachine × Transition) : Option Diagnostic :=
  require (NoExitFromFinal p.1 p.2)
    (err p.2.id ModelRule.SMFinalNoExit s!"{sentence p.2} leaves the final state {lastSegment p.2.source}"
      "remove the transition, or make its source state not final")

def deterministic (p : StateMachine × Transition) : Option Diagnostic :=
  require (Deterministic p.1 p.2)
    (err p.2.id ModelRule.SMDeterministic
      s!"{sentence p.2} has no \"if\" condition, but another transition from {lastSegment p.2.source} on {p.2.event.name} competes with it"
      "add an \"if\" condition to one of them, or merge them")

def check (m : Model) : List Diagnostic :=
  report (machines m) initialExists
  ++ report (smTransitions m) endpoints
  ++ report (smStates m) reachable
  ++ report (smTransitions m) noExitFromFinal
  ++ report (smTransitions m) deterministic

/-! ## Soundness -/

theorem reachable_sound {p : StateMachine × State} (hi : p.1.initial ∈ stateIds p.1)
    (h : reachable p = none) : Reachable p.1 p.2.id := by
  unfold reachable at h
  by_cases hm : p.2.id ∈ reachableIds p.1
  · exact closure_sound p.1 _ _ hm
  · simp [hi, hm] at h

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
    fun p hp => require_sound (report_sound h5 p hp)⟩

end Qed.StateMachines
