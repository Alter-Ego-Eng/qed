/-
Requirements: what a model must meet, in words, each traced to the model
elements that meet it and to the requirements it details (a software
requirement refining a system requirement).

Errors (part of the gate's specification):
- `T.Name`: a requirement's name is letters, digits, hyphens and single
  spaces, so it can reach comments and reports in generated code safely.
- `T.Unique`: no two requirements share a name.
- `T.Element`: every element a requirement names exists in the model.
- `T.Order`: a requirement refines only requirements written before it, so
  refinement never goes round in a circle.

Warning (advice, not part of the specification, so requirements can be
written before the model meets them):
- `T.Unmet`: no element meets the requirement and no requirement details it.
-/
import Qed.Report
import Qed.Model

namespace Qed.Requirements
open Qed Qed.IR

/-- The identifiers of every element a requirement may name. -/
def elementIds (m : Model) : List Id :=
  m.enums.toList.map (·.id)
  ++ m.associations.toList.map (·.id)
  ++ m.operations.toList.map (·.id)
  ++ (m.declared.toList.filter (·.kind == .Operation)).map (·.id)
  ++ m.queries.toList.map (·.id)
  ++ m.classes.toList.flatMap (fun c =>
    c.id :: c.attrs.toList.map (·.id) ++ c.invariants.toList.map (·.id)
    ++ match c.statemachine with
      | none => []
      | some sm => sm.id :: sm.states.toList.map (·.id) ++ sm.transitions.toList.map (·.id))

/-- Each requirement with the requirements written before it. -/
def withEarlier : List Requirement → List Requirement → List (List Requirement × Requirement)
  | _, [] => []
  | before, r :: rs => (before, r) :: withEarlier (before ++ [r]) rs

def earlier (m : Model) : List (List Requirement × Requirement) :=
  withEarlier [] m.requirements.toList

/-- Every element named by every requirement, with its requirement. -/
def named (m : Model) : List (Requirement × Id) :=
  m.requirements.toList.flatMap fun r => r.satisfiedBy.toList.map (r, ·)

/-- Every refinement, with the requirements written before the refining one. -/
def refinements (m : Model) : List (List Requirement × Requirement × Id) :=
  (earlier m).flatMap fun p => p.2.refines.toList.map (p.1, p.2, ·)

def nameChar (c : Char) : Bool := c.isAlphanum || c == '-'

/-- Words of letters, digits and hyphens, separated by single spaces. -/
def ValidName (s : String) : Prop :=
  (s.splitOn " ").all (fun w => !w.isEmpty && w.all nameChar) = true

instance (s : String) : Decidable (ValidName s) := by unfold ValidName; infer_instance

def Spec (m : Model) : Prop :=
  (∀ r ∈ m.requirements.toList, ValidName r.name)
  ∧ (∀ p ∈ earlier m, p.2.id ∉ p.1.map (·.id))
  ∧ (∀ x ∈ named m, x.2 ∈ elementIds m)
  ∧ (∀ x ∈ refinements m, x.2.2 ∈ x.1.map (·.id))

def nameOk (r : Requirement) : Option Diagnostic :=
  require (ValidName r.name)
    (err r.id "T.Name"
      s!"the requirement name \"{r.name}\" is not words of letters, digits and hyphens"
      "name it with words such as \"SRS-12 never overdose\"")

def uniqueOk (p : List Requirement × Requirement) : Option Diagnostic :=
  require (p.2.id ∉ p.1.map (·.id))
    (err p.2.id "T.Unique"
      s!"there are two requirements \"{p.2.name}\""
      "give each requirement its own name")

def elementOk (m : Model) (x : Requirement × Id) : Option Diagnostic :=
  require (x.2 ∈ elementIds m)
    (err x.1.id "T.Element"
      s!"requirement \"{x.1.name}\" is met by \"{x.2}\", which is not an element of the model"
      "name an element that exists, or remove the item")

/-- A requirement's name from its identifier (`requirement.SYS-1` → `SYS-1`). -/
def label (id : Id) : String :=
  if id.startsWith "requirement." then (id.drop "requirement.".length).toString else id

def orderOk (x : List Requirement × Requirement × Id) : Option Diagnostic :=
  require (x.2.2 ∈ x.1.map (·.id))
    (err x.2.1.id "T.Order"
      s!"requirement \"{x.2.1.name}\" refines \"{label x.2.2}\", which is not written before it"
      "write the requirement it refines before it (and never refine in a circle)")

def check (m : Model) : List Diagnostic :=
  report m.requirements.toList nameOk ++ report (earlier m) uniqueOk
  ++ report (named m) (elementOk m) ++ report (refinements m) orderOk

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  have h123 := append_eq_nil_left h
  have h12 := append_eq_nil_left h123
  exact ⟨fun r hr => require_sound (report_sound (append_eq_nil_left h12) r hr),
    fun p hp => require_sound (report_sound (append_eq_nil_right h12) p hp),
    fun x hx => require_sound (report_sound (append_eq_nil_right h123) x hx),
    fun x hx => require_sound (report_sound (append_eq_nil_right h) x hx)⟩

/-! ## Refinement has no cycles

Requirements are ordered so that each refines only earlier ones: following
"refines" always goes back in the list, so it can never return to where it
started. -/

theorem withEarlier_prefix : ∀ (before rs : List Requirement) (p : List Requirement × Requirement),
    p ∈ withEarlier before rs → ∃ after, before ++ rs = p.1 ++ p.2 :: after
  | _, [], _, hp => by cases hp
  | before, r :: rs, p, hp => by
    unfold withEarlier at hp
    cases hp with
    | head => exact ⟨rs, rfl⟩
    | tail _ hm =>
      obtain ⟨after, h⟩ := withEarlier_prefix (before ++ [r]) rs p hm
      exact ⟨after, by simpa using h⟩

/-- Every requirement listed in `earlier` is preceded in the model's list by
exactly the requirements paired with it. -/
theorem earlier_prefix (m : Model) (p : List Requirement × Requirement) (hp : p ∈ earlier m) :
    ∃ after, m.requirements.toList = p.1 ++ p.2 :: after := by
  obtain ⟨after, h⟩ := withEarlier_prefix [] m.requirements.toList p hp
  exact ⟨after, by simpa using h⟩

/-! ## Warnings -/

def warn (element rule message hint : String) : Diagnostic :=
  { element, rule, severity := .Warning, message, hint := some hint }

/-- Some element meets the requirement, or some requirement details it. -/
def Met (m : Model) (r : Requirement) : Prop :=
  r.satisfiedBy.toList ≠ [] ∨ ∃ c ∈ m.requirements.toList, r.id ∈ c.refines.toList

instance (m : Model) (r : Requirement) : Decidable (Met m r) := by unfold Met; infer_instance

def unmet (m : Model) (r : Requirement) : Option Diagnostic :=
  if Met m r then none
  else some (warn r.id "T.Unmet"
    s!"no element of the model meets requirement \"{r.name}\", and no requirement details it"
    "end its first line with \":\" and list the elements that meet it, or write a requirement that refines it")

def advice (m : Model) : List Diagnostic := report m.requirements.toList (unmet m)

theorem advice_sound (m : Model) (h : advice m = []) : ∀ r ∈ m.requirements.toList, Met m r := by
  intro r hr
  have hn := report_sound h r hr
  unfold unmet at hn
  split at hn
  next hm => exact hm
  next => cases hn

end Qed.Requirements
