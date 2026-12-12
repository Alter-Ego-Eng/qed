/-
Queries (step 24): a question about the objects of a model, answered without
changing them. A finder (`each Order such that …`) reads its condition on each
stored object of a class, as a rule is read; a query for a class (`each
reading of the readings such that …`) reads it with the list's element named
like a parameter, as a quantifier's condition is.

The gate checks that the source exists, that the condition is a true/false
condition in that context, that a projection (`the currency of each Order`)
is a single-valued attribute of the selected class, and that the ranges of
the parameters are well formed, as an event's are.
-/
import Qed.Gate.Expressions
import Qed.Gate.Ranges

namespace Qed.Queries
open Qed.Diagnostics (ModelRule)
open Qed.IR Qed.Expressions

/-- The context a query's condition is read in, when its source exists. -/
def ctx (m : Model) (q : Query) : Option Ctx :=
  match q.selects, q.context, q.list, q.element with
  | some c, _, _, _ => (findClass m c).map fun k => classCtx m k q.params.toList
  | none, some c, some l, some v =>
    match findClass m c with
    | some k =>
      let Γ := classCtx m k q.params.toList
      (Γ.listAttr l).map fun x => Γ.bind v x
    | none => none
  | _, _, _, _ => none

/-- A projection names a single-valued attribute of the selected class. -/
def projectionOk (Γ : Ctx) (q : Query) : Bool :=
  match q.projection with
  | none => true
  | some p => q.selects.isSome && (Γ.attrType p).isSome

/-- Every parameter of every query, with its query. -/
def queryParams (m : Model) : List (Query × Parameter) :=
  m.queries.toList.flatMap fun q => q.params.toList.map (q, ·)

def Spec (m : Model) : Prop :=
  (∀ q ∈ m.queries.toList, ∃ Γ, ctx m q = some Γ
    ∧ (∀ g, q.condition = some g → HasType Γ g boolT) ∧ projectionOk Γ q = true)
  ∧ (∀ q ∈ queryParams m, ∀ r, q.2.range = some r → Ranges.WellFormed q.2.type r)

/-- A parameter's range is well formed (`R.RangeEmpty`, `R.RangeType`). -/
def paramOk (q : Query × Parameter) : Option Diagnostic :=
  match q.2.range with
  | none => none
  | some r => Ranges.wellFormedCheck q.1.id s!"the parameter {words q.2.name}" q.2.type r

def queryOk (m : Model) (q : Query) : Option Diagnostic :=
  match ctx m q with
  | none => some (err q.id ModelRule.QSource
      s!"query \"{words q.name}\" selects nothing that exists: a finder names a class, a query for a class one of its lists"
      "write \"each Order\" for the stored objects of a class, or \"each reading of the readings\" for a list of the class the query is for")
  | some Γ =>
    if projectionOk Γ q then
      match q.condition with
      | none => none
      | some g =>
        if infer Γ g = some boolT then none
        else some (err q.id ModelRule.QType
          s!"the condition of query \"{words q.name}\" is not a true/false condition: {describe Γ g boolT}"
          "write a comparison such as \"the total is at least the minimum\"")
    else some (err q.id ModelRule.QProjection
      s!"query \"{words q.name}\" gives an attribute the selected objects do not have as a single value"
      "name a single-valued attribute of the class the query selects")

theorem queryOk_sound {m : Model} {q : Query} (h : queryOk m q = none) :
    ∃ Γ, ctx m q = some Γ
      ∧ (∀ g, q.condition = some g → HasType Γ g boolT) ∧ projectionOk Γ q = true := by
  unfold queryOk at h
  split at h
  next => cases h
  next Γ hΓ =>
    refine ⟨Γ, hΓ, ?_⟩
    split at h
    next hp =>
      refine ⟨?_, hp⟩
      intro g hg
      rw [hg] at h
      simp only at h
      split at h
      next hi => exact infer_sound _ _ _ hi
      next => cases h
    next => cases h

def check (m : Model) : List Diagnostic :=
  report m.queries.toList (queryOk m) ++ report (queryParams m) paramOk

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  have h1 := append_eq_nil_left h
  have h2 := append_eq_nil_right h
  refine ⟨fun q hq => queryOk_sound (report_sound h1 q hq), ?_⟩
  intro q hq r hr
  have := report_sound h2 q hq
  unfold paramOk at this; rw [hr] at this
  exact Ranges.wellFormedCheck_sound this

end Qed.Queries
