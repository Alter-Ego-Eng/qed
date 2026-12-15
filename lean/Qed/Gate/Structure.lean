/-
Structural rules: unique ids, resolvable references, sane multiplicities.
Each rule: a specification (`Prop`), a checker reporting every violation with a
hint, and a soundness theorem (empty report → specification).
-/
import Qed.Report
import Qed.Model

namespace Qed.Structure
open Qed.Diagnostics (ModelRule)
open Qed Qed.IR

/-! ## Specifications -/

/-- A class of the model, or a type another model declares, named here
before it is known (`An Attribute is defined in Qed.`, step 32a); the
resolver allows only references to such a type. -/
def TypeRefResolves (m : Model) : TypeRef → Prop
  | .PrimTypeRef _ => True
  | .EnumTypeRef t => t ∈ enumIds m
  | .ClassTypeRef t => t ∈ classIds m ∨ t ∈ forwardIds m

/-- The operation "resolves" of `model/self/qed.tuml`, generated (step 27),
decides this specification: the checker calls the generated code
(QED-SRS-3 types and classes resolve). -/
theorem resolves_iff (m : Model) (t : TypeRef) : resolves m t = true ↔ TypeRefResolves m t := by
  cases t with
  | ClassTypeRef t =>
    simp only [resolves, TypeRefResolves, classIds, forwardIds, List.mem_map, List.mem_filter,
      Array.mem_toList_iff]
    constructor
    · intro h
      simp at h
      rcases h with ⟨c, hc, he⟩ | ⟨d, hd, he, hs⟩
      · exact Or.inl ⟨c, hc, he⟩
      · exact Or.inr ⟨d, ⟨hd, hs⟩, he⟩
    · rintro (⟨c, hc, he⟩ | ⟨d, ⟨hd, hs⟩, he⟩)
      · simp; exact Or.inl ⟨c, hc, he⟩
      · simp; exact Or.inr ⟨d, hd, he, hs⟩
  | _ => simp [resolves, TypeRefResolves, enumIds]

instance (m : Model) (t : TypeRef) : Decidable (TypeRefResolves m t) :=
  decidable_of_iff _ (resolves_iff m t)

/-- Generated from the rule "a multiplicity is a range" of `model/self/qed.tuml`. -/
abbrev MultiplicityOk := Multiplicity.aMultiplicityIsARange

def Spec (m : Model) : Prop :=
  (∀ x ∈ allIds m, (allIds m).count x = 1)
  ∧ (∀ c ∈ m.classes.toList, Model.aSuperclassIsAClass m c)
  ∧ (∀ a ∈ allAttrs m, TypeRefResolves m a.type ∧ MultiplicityOk a.multiplicity)
  ∧ (∀ x ∈ m.associations.toList, Association.anAssociationHasTwoEnds x)
  ∧ (∀ x ∈ m.associations.toList, ∀ e ∈ x.ends.toList,
       Model.associationEndsNameClasses m x e ∧ MultiplicityOk e.multiplicity)
  ∧ (∀ c ∈ m.classes.toList, Model.inheritanceHasNoCircles m c)

/-! ## Checker -/

/-- Keeping the present values is collecting each as a list of zero or one,
as generated rules walk an optional attribute. -/
theorem filterMap_toList {α β : Type} (f : α → Option β) (l : List α) :
    l.filterMap f = l.flatMap (fun a => (f a).toList) := by
  induction l with
  | nil => rfl
  | cons a t ih => cases h : f a <;> simp [h, ih]

/-- The rule "every element has its own id" of `model/self/qed.tuml`
(`… are distinct`, step 28c) collects the ids `allIds` lists, in its order. -/
theorem allIds_nodup {m : Model} (h : Model.everyElementHasItsOwnId m) : (allIds m).Nodup := by
  unfold Model.everyElementHasItsOwnId at h
  unfold allIds enumIds classIds allAttrs machines smStates smTransitions
  simpa [List.map_flatMap, List.flatMap_map, filterMap_toList, machines, Function.comp_def,
    List.map_append, List.append_assoc] using h

theorem ids_once {m : Model} (h : Model.everyElementHasItsOwnId m) :
    ∀ x ∈ allIds m, (allIds m).count x = 1 := by
  intro x hx
  rw [List.Nodup.count (allIds_nodup h)]
  simp [hx]

def uniqueId (m : Model) (x : Id) : Option Diagnostic :=
  require ((allIds m).count x = 1)
    (err x ModelRule.SUniqueId s!"the id {x} is used by more than one element"
      "rename one of the elements")

def superclassResolves (m : Model) (c : Class) : Option Diagnostic :=
  -- Generated from the rule "a superclass is a class" of model/self/qed.tuml.
  require (Model.aSuperclassIsAClass m c)
    (err c.id ModelRule.SSuperclass s!"{c.name} is a kind of {c.superclass.getD "?"}, which is not a class"
      "declare that class, or fix the name after \"is a kind of\"")

/-- Generated from the rule "inheritance has no circles" of
`model/self/qed.tuml` (step 35e); the Rust oracle is `qed_model::inheritance`. -/
def inheritanceOk (m : Model) (c : Class) : Option Diagnostic :=
  require (Model.inheritanceHasNoCircles m c)
    (err c.id ModelRule.SInheritance s!"{c.name} is a kind of itself, through {c.superclass.getD "?"}"
      "remove one \"is a kind of\" on the circle")

def attributeOk (m : Model) (a : Attribute) : Option Diagnostic :=
  match require (TypeRefResolves m a.type) (err a.id ModelRule.STypeResolves
      s!"the type of {words a.name} is not a declared enumeration or class"
      "declare the type, or use text, integer, decimal, boolean or identifier") with
  | some d => some d
  | none => require (MultiplicityOk a.multiplicity) (err a.id ModelRule.SMultiplicity
      s!"{words a.name} has an invalid multiplicity" "use exactly one, optional, list of, or one or more")

def associationEnds (x : Association) : Option Diagnostic :=
  -- Generated from the rule "an association has two ends" of model/self/qed.tuml.
  require (Association.anAssociationHasTwoEnds x)
    (err x.id ModelRule.SAssociationEnds s!"association {x.name} has fewer than two ends"
      "give the association at least two ends")

/-- The ends of the associations, each with its association. -/
def assocEnds (m : Model) : List (Association × AssociationEnd) :=
  m.associations.toList.flatMap fun x => x.ends.toList.map (x, ·)

/-- Generated from the rules "association ends name classes" and "a
multiplicity is a range" of `model/self/qed.tuml`. -/
def endOk (m : Model) (p : Association × AssociationEnd) : Option Diagnostic :=
  let e := p.2
  require (Model.associationEndsNameClasses m p.1 e ∧ MultiplicityOk e.multiplicity)
    (err e.id ModelRule.SAssociationEnd s!"end {e.id} refers to {e.participant}, which is not a class, or has an invalid multiplicity"
      "use a declared class and a valid multiplicity")

/-- The rule decides; the ids found twice are what the diagnostics name. -/
def uniqueIds (m : Model) : List Diagnostic :=
  if Model.everyElementHasItsOwnId m then [] else report (allIds m).eraseDups (uniqueId m)

def check (m : Model) : List Diagnostic :=
  uniqueIds m
  ++ report m.classes.toList (superclassResolves m)
  ++ report (allAttrs m) (attributeOk m)
  ++ report m.associations.toList associationEnds
  ++ report (assocEnds m) (endOk m)
  ++ report m.classes.toList (inheritanceOk m)

/-! ## Soundness -/

theorem attributeOk_sound {m : Model} {a : Attribute} (h : attributeOk m a = none) :
    TypeRefResolves m a.type ∧ MultiplicityOk a.multiplicity := by
  unfold attributeOk at h
  split at h
  next => cases h
  next h1 => exact ⟨require_sound h1, require_sound h⟩

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  have h6 := append_eq_nil_right h
  have h' := append_eq_nil_left h
  have h5 := append_eq_nil_right h'
  have h4 := append_eq_nil_right (append_eq_nil_left h')
  have h3 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left h'))
  have h2 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h')))
  have h1 := append_eq_nil_left (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h')))
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩
  · unfold uniqueIds at h1
    split at h1
    next hr => exact ids_once hr
    next => exact fun x hx => require_sound (report_sound h1 x (List.mem_eraseDups.mpr hx))
  · intro c hc
    exact require_sound (report_sound h2 c hc)
  · intro a ha
    exact attributeOk_sound (report_sound h3 a ha)
  · intro x hx
    exact require_sound (report_sound h4 x hx)
  · intro x hx e he
    exact require_sound (report_sound h5 (x, e)
      (List.mem_flatMap.mpr ⟨x, hx, List.mem_map.mpr ⟨e, he, rfl⟩⟩))
  · intro c hc
    exact require_sound (report_sound h6 c hc)

end Qed.Structure
