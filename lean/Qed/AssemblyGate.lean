/-
The assembly gate: models that stand for the modules of one codebase (or of
one system), checked together.

- `A.Unique`: each model has its own name.
- `A.Uses`: `uses X` names another model of the assembly.
- `A.Library`: a library is not one of the assembly's own models (that one
  is written `uses X`).
- `A.Cycle` (warning): models that use each other, directly or through
  others. Modules meant to be loosely coupled should not; the warning is a
  true finding (`cycle_sound`).

Each error rule has a specification, a checker that reports every
violation, and a soundness theorem; `assembly_gate_sound` ties them together.
-/
import Std.Data.HashMap
import Std.Data.HashSet
import Qed.Report
import Qed.Model

namespace Qed.AssemblyGate
open Qed.Diagnostics (AssemblyRule)
open Qed Qed.IR

def names (ms : List Model) : List String := ms.map (·.name)

/-- Every pair of a model and a name it uses. -/
def usePairs (ms : List Model) : List (Model × String) :=
  ms.flatMap fun m => m.uses.toList.map (m, ·)

def libraryPairs (ms : List Model) : List (Model × String) :=
  ms.flatMap fun m => m.libraries.toList.map (m, ·)

/-! ## Specifications -/

def UniqueOk (ms : List Model) (m : Model) : Prop := ((names ms).filter (· == m.name)).length = 1
def UsesOk (ms : List Model) (p : Model × String) : Prop := p.2 ∈ names ms ∧ p.2 ≠ p.1.name
def LibraryOk (ms : List Model) (p : Model × String) : Prop := p.2 ∉ names ms

instance (ms : List Model) (m : Model) : Decidable (UniqueOk ms m) := by
  unfold UniqueOk; infer_instance
instance (ms : List Model) (p : Model × String) : Decidable (UsesOk ms p) := by
  unfold UsesOk; infer_instance
instance (ms : List Model) (p : Model × String) : Decidable (LibraryOk ms p) := by
  unfold LibraryOk; infer_instance

def Spec (ms : List Model) : Prop :=
  (∀ m ∈ ms, UniqueOk ms m) ∧ (∀ p ∈ usePairs ms, UsesOk ms p)
  ∧ (∀ p ∈ libraryPairs ms, LibraryOk ms p)

/-! ## Checker -/

def uniqueOk (ms : List Model) (m : Model) : Option Diagnostic :=
  require (UniqueOk ms m)
    (err m.name AssemblyRule.AUnique s!"more than one model is named {m.name}"
      "rename one of the models")

def usesOk (ms : List Model) (p : Model × String) : Option Diagnostic :=
  require (UsesOk ms p)
    (err p.1.name AssemblyRule.AUses
      (if p.2 = p.1.name then s!"{p.1.name} uses itself"
       else s!"{p.1.name} uses {p.2}, which is not a model of the assembly")
      (if p.2 = p.1.name then s!"remove {p.2} from the uses of {p.1.name}"
       else s!"add the model {p.2}, fix the name, or write it as a library"))

def libraryOk (ms : List Model) (p : Model × String) : Option Diagnostic :=
  require (LibraryOk ms p)
    (err p.1.name AssemblyRule.ALibrary s!"{p.1.name} uses the library {p.2}, which is a model of the assembly"
      s!"write \"uses {p.2}\" instead of \"the library {p.2}\"")

def check (ms : List Model) : List Diagnostic :=
  report ms (uniqueOk ms) ++ report (usePairs ms) (usesOk ms)
  ++ report (libraryPairs ms) (libraryOk ms)

theorem assembly_gate_sound (ms : List Model) (h : check ms = []) : Spec ms := by
  unfold check at h
  have h3 := append_eq_nil_right h
  have h2 := append_eq_nil_right (append_eq_nil_left h)
  have h1 := append_eq_nil_left (append_eq_nil_left h)
  exact ⟨fun m hm => require_sound (report_sound h1 m hm),
    fun p hp => require_sound (report_sound h2 p hp),
    fun p hp => require_sound (report_sound h3 p hp)⟩

/-! ## Cycles -/

/-- `b` can be reached from `a` through one or more `uses`. -/
inductive Reaches (ms : List Model) (a : String) : String → Prop
  | one (m : Model) (u : String) : m ∈ ms → m.name = a → u ∈ m.uses.toList → Reaches ms a u
  | step (m : Model) (u : String) : m ∈ ms → Reaches ms a m.name → u ∈ m.uses.toList →
      Reaches ms a u

/-- `m` uses `y`, for a model `m` named `x`. -/
def edge (ms : List Model) (x y : String) : Bool :=
  ms.any fun m => m.name == x && m.uses.toList.contains y

/-- Each name of the path uses the next. -/
def pathOk (ms : List Model) : List String → Bool
  | x :: y :: rest => edge ms x y && pathOk ms (y :: rest)
  | _ => true

theorem edge_sound {ms : List Model} {x y : String} (h : edge ms x y = true) :
    ∃ m ∈ ms, m.name = x ∧ y ∈ m.uses.toList := by
  unfold edge at h
  obtain ⟨m, hm, h⟩ := List.any_eq_true.mp h
  simp only [Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨m, hm, h.1, List.elem_iff.mp h.2⟩

theorem pathOk_sound {ms : List Model} {a : String} :
    ∀ (l : List String) (x : String), (x = a ∨ Reaches ms a x) → pathOk ms (x :: l) = true →
      ∀ z ∈ l, Reaches ms a z := by
  intro l
  induction l with
  | nil => intro x _ _ z hz; cases hz
  | cons y rest ih =>
    intro x hx hp z hz
    simp only [pathOk, Bool.and_eq_true] at hp
    obtain ⟨m, hm, hn, hu⟩ := edge_sound hp.1
    have hy : Reaches ms a y := by
      rcases hx with rfl | hr
      · exact .one m y hm hn hu
      · exact .step m y hm (hn ▸ hr) hu
    rcases List.mem_cons.mp hz with rfl | hz
    · exact hy
    · exact ih y (.inr hy) hp.2 z hz

/-! ### Search (not trusted: every path it finds is checked by `pathOk`) -/

abbrev Adj := Std.HashMap String (Array String)

def adjacency (ms : List Model) : Adj :=
  ms.foldl (fun g m => g.insert m.name ((g.getD m.name #[]) ++ m.uses)) {}

/-- Breadth-first search from `src`: the name each reached name was first
reached from. `src` itself has one only if it is on a cycle. -/
def parents (g : Adj) (src : String) : Nat → List String → Std.HashMap String String
    → Std.HashMap String String
  | 0, _, p => p
  | _ + 1, [], p => p
  | n + 1, frontier, p =>
    let (next, p) := frontier.foldl (fun (acc, p) x =>
      (g.getD x #[]).foldl (fun (acc, (p : Std.HashMap String String)) y =>
        if p.contains y then (acc, p) else (y :: acc, p.insert y x)) (acc, p)) ([], p)
    parents g src n next.reverse p

/-- The path from `src` to `x` the search found. -/
def back (p : Std.HashMap String String) (src : String) : Nat → String → List String
    → Option (List String)
  | 0, _, _ => none
  | n + 1, x, acc =>
    match p.get? x with
    | none => none
    | some y => if y = src then some (src :: x :: acc) else back p src n y (x :: acc)

def pathFrom (g : Adj) (fuel : Nat) (src dst : String) : Option (List String) :=
  back (parents g src fuel [src] {}) src fuel dst []

/-- A cycle through `a` and every model that shares one with it (a tangle),
each with checked paths both ways. -/
structure Tangle where
  name : String
  cycle : List String
  members : List String

def members (ms : List Model) (g : Adj) (fuel : Nat) (a : String) : List String :=
  let p := parents g a fuel [a] {}
  ((p.toList.map (·.1)).filter fun x =>
    x != a && match pathFrom g fuel a x, pathFrom g fuel x a with
      | some u, some v => pathOk ms u && pathOk ms v
      | _, _ => false).mergeSort (fun x y => decide (x ≤ y))

def tangle (ms : List Model) (g : Adj) (a : String) : Option Tangle :=
  match pathFrom g (ms.length + 1) a a with
  | some cyc => if pathOk ms cyc then some ⟨a, cyc, members ms g (ms.length + 1) a⟩ else none
  | none => none

def tangles (ms : List Model) : List Tangle :=
  let g := adjacency ms
  let names := (ms.map (·.name)).eraseDups.mergeSort (fun x y => decide (x ≤ y))
  (names.foldl (fun (out, (done : Std.HashSet String)) a =>
    if done.contains a then (out, done)
    else match tangle ms g a with
      | some t => (t :: out, t.members.foldl (·.insert ·) (done.insert a))
      | none => (out, done)) ([], {})).1.reverse

def cycleWarning (t : Tangle) : Diagnostic :=
  let shown := t.members.take 12
  let more := if t.members.length > 12 then s!" and {t.members.length - 12} more" else ""
  let others := if t.members.length ≤ 1 then ""
    else s!"; {t.members.length + 1} models depend on each other: {String.intercalate ", " (t.name :: shown)}{more}"
  { element := t.name, rule := Rule.code AssemblyRule.ACycle, severity := .Warning,
    message := t.name ++ " depends on itself: " ++ String.intercalate " → " t.cycle ++ others
      ++ ". Such modules cannot be understood, tested or replaced one at a time",
    hint := some "move what they share into a model they both use, or make one use a contract (an operation defined in code) instead of the other" }

/-- The tangle's cycle starts at its model, returns to it, and each name
uses the next: checked here, whatever the search did. -/
def certified (ms : List Model) (t : Tangle) : Bool :=
  match t.cycle with
  | x :: rest => x == t.name && rest.contains t.name && pathOk ms (x :: rest)
  | [] => false

def advice (ms : List Model) : List Diagnostic :=
  ((tangles ms).filter (certified ms)).map cycleWarning

theorem certified_sound {ms : List Model} {t : Tangle} (h : certified ms t = true) :
    Reaches ms t.name t.name := by
  unfold certified at h
  split at h
  next x rest hc =>
    simp only [Bool.and_eq_true, beq_iff_eq] at h
    obtain ⟨⟨hx, hm⟩, hp⟩ := h
    subst hx
    exact pathOk_sound rest _ (.inl rfl) hp _ (List.elem_iff.mp hm)
  next => cases h

/-- Every `A.Cycle` warning is about a model that depends on itself. -/
theorem advice_sound (ms : List Model) :
    ∀ d ∈ advice ms, ∃ t, d = cycleWarning t ∧ Reaches ms t.name t.name := by
  intro d hd
  unfold advice at hd
  obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hd
  exact ⟨t, rfl, certified_sound (List.mem_filter.mp ht).2⟩

end Qed.AssemblyGate
