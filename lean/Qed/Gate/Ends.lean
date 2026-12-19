/-
The ends of lists (step 27): `the first of the readings` and `the last of the
readings` have no value on an empty list, so the gate accepts them only where
the bounds of the state show the list is not empty.

- R.ListEnd: at every place an expression reads the first or last element of
  a list, the number of its elements is at least 1. The bounds of that place
  are those of its site (a rule, a guard, a value set by an effect, a case of
  an operation, with its condition), narrowed by the conditions on the way:
  a chosen value sees its condition hold and the other value sees it fail;
  the right side of `and` sees the left side hold, that of `or` sees it fail,
  as generated code evaluates them. Quantifier bodies are sites of their own
  (`Ranges.bodies`).

Every end written in the model must be one the gate follows: as many places
as `EndOf` nodes in the model's JSON, or the gate says where it does not
follow them (in a postcondition, a query, a call's argument).
-/
import QedJson
import Qed.Report
import Qed.Model
import Qed.Gate.Ranges

namespace Qed.Ends
open QedJson Qed Qed.IR Qed.Expressions Qed.Ranges
open Qed.Diagnostics (ModelRule)

/-! ## Where the ends of lists are read -/

/-- The ends of lists in an expression, each with the bounds of the state it
is read in. -/
def ends (B : Bounds) : Expr → List (Bounds × Id)
  | .EndOf a _ => [(B, a)]
  | .Choice c a b => ends B c ++ ends (refine B c) a ++ ends (refineFalse B c) b
  | .Binary .And l r => ends B l ++ ends (refine B l) r
  | .Binary .Or l r => ends B l ++ ends (refineFalse B l) r
  | .Binary _ l r => ends B l ++ ends B r
  | .Unary _ x => ends B x
  | .Length t => ends B t
  | .Convert t _ _ => ends B t
  | .Contains t p => ends B t ++ ends B p
  | .Member o _ => ends B o
  | .Presence v _ => ends B v
  | .TextTest t _ => ends B t
  | .Concat a b => ends B a ++ ends B b
  | .Slice t s e => ends B t ++ ends B s ++ ends B e
  | .Lowercase t => ends B t
  | .Spell _ _ t _ => ends B t
  | .EachWord _ _ t _ => ends B t
  | .OneOf v o _ => ends B v ++ ends B o
  | .Repeat _ s _ _ _ => ends B s
  | _ => []

/-- Every end read in the model, with its element and its bounds. -/
def places (m : Model) : List (Id × Bounds × Id) :=
  (sites m).flatMap fun s =>
    (ends (refineOpt s.bounds s.guard) s.expr).map fun p => (s.element, p.1, p.2)

/-- The ends of lists as written: `EndOf` nodes in a JSON tree. -/
partial def written : Json → Nat
  | .obj kvs =>
    (match kvs.toList with
      | [("EndOf", _)] => 1
      | _ => 0) + (kvs.toList.map fun (_, v) => written v).sum
  | .arr items => (items.toList.map written).sum
  | _ => 0

/-! ## Specification -/

def Spec (m : Model) : Prop :=
  ∀ p ∈ places m, ∀ ρ, Fits p.2.1 ρ → ∀ xs, ρ.list p.2.2 = some xs → xs ≠ []

/-! ## Checks -/

def endOk (p : Id × Bounds × Id) : Option Diagnostic :=
  let what := s!"the {words (lastSegment p.2.2)}"
  let hint := s!"read it where a condition shows the list is not empty, such as \"if the number of {what} is greater than 0\""
  match p.2.1.count p.2.2 with
  | some i =>
    if 1 ≤ i.lo then none
    else some (err p.1 ModelRule.RListEnd s!"{what} may be empty here, and an empty list has no first or last element" hint)
  | none => some (err p.1 ModelRule.RListEnd s!"cannot show that {what} is not empty here" hint)

/-- Every end written is followed: as many places as ends written. -/
def followedCheck (m : Model) : List Diagnostic :=
  let n := written (toJson m)
  if (places m).length == n then []
  else [err m.name ModelRule.RListEnd
    s!"{n - (places m).length} first or last element(s) of lists are where the gate does not follow them yet"
    "read the first or last element of a list in rules, guards, effects and bodies; not in postconditions, queries or the arguments of calls"]

def check (m : Model) : List Diagnostic :=
  report (places m) endOk ++ followedCheck m

/-! ## Soundness -/

theorem endOk_sound {p : Id × Bounds × Id} (h : endOk p = none) :
    ∀ ρ, Fits p.2.1 ρ → ∀ xs, ρ.list p.2.2 = some xs → xs ≠ [] := by
  intro ρ hB xs hxs hnil
  unfold endOk at h
  split at h
  next i hi =>
    split at h
    next hlo =>
      have := hB.count _ i xs hi hxs
      rw [hnil] at this
      unfold Iv.has at this; simp at this; omega
    next => cases h
  next => cases h

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  intro p hp
  exact endOk_sound (report_sound (append_eq_nil_left h) p hp)

end Qed.Ends
