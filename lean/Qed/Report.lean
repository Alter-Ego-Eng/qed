/-
Reporting combinator shared by every rule of the gate.

A rule inspects each element of a list and returns `none` when the element is
fine, or `some d` with a diagnostic. `report` collects all diagnostics in one
pass (no early exit), so an LLM or a person gets every problem at once.
`report_sound` is the bridge to the specifications: an empty report means the
per-element check said `none` for every element.
-/
import Qed.IR
import QedSelf.Diagnostics

namespace Qed
open Qed.IR

/-- All diagnostics of `check` over `xs`, in list order. -/
def report {α : Type} (xs : List α) (check : α → Option Diagnostic) : List Diagnostic :=
  xs.filterMap check

theorem report_sound {α : Type} {xs : List α} {check : α → Option Diagnostic}
    (h : report xs check = []) : ∀ x ∈ xs, check x = none := by
  induction xs with
  | nil => intro x hx; cases hx
  | cons a t ih =>
    intro x hx
    unfold report at h
    cases ha : check a with
    | some d => simp [ha] at h
    | none =>
      simp only [List.filterMap_cons, ha] at h
      cases hx with
      | head => exact ha
      | tail _ hm => exact ih h x hm

theorem append_eq_nil_left {α : Type} {a b : List α} (h : a ++ b = []) : a = [] :=
  (List.append_eq_nil_iff.mp h).1

theorem append_eq_nil_right {α : Type} {a b : List α} (h : a ++ b = []) : b = [] :=
  (List.append_eq_nil_iff.mp h).2

/-- Last segment of a qualified id: `Order.Lifecycle.Paid` → `Paid`. -/
def lastSegment (id : Id) : String := (id.splitOn ".").getLast!

/-- IR name back to model words: `itemCount` → `item count`. -/
def words (name : String) : String :=
  String.join (name.toList.map fun c =>
    if c.isUpper then " " ++ (String.singleton c.toLower) else String.singleton c)

/-- A transition as the model writes it: `on pay, Placed becomes Paid`. -/
def sentence (t : Transition) : String :=
  s!"\"on {t.event.name}, {lastSegment t.source} becomes {lastSegment t.target}\""

/-- A rule's name as reports write it: the catalogue's `SMReachable` is
`SM.Reachable` (the family is the leading capitals but the last). -/
def dotted (name : String) : String :=
  let l := name.toList
  let k := (l.takeWhile Char.isUpper).length - 1
  String.ofList (l.take k) ++ "." ++ String.ofList (l.drop k)

/-- The rules of the catalogue (`model/self/diagnostics.tuml`, generated
into `QedSelf.Diagnostics`): a diagnostic names one of them, never free
text, so a misspelled rule does not compile. -/
class Rule (α : Type) where
  name : α → String

def Rule.code {α : Type} [Rule α] (r : α) : String := dotted (Rule.name r)

open Qed.Diagnostics in
instance : Rule ModelRule := ⟨ModelRule.name⟩
open Qed.Diagnostics in
instance : Rule PlatformRule := ⟨PlatformRule.name⟩
open Qed.Diagnostics in
instance : Rule TargetRule := ⟨TargetRule.name⟩
open Qed.Diagnostics in
instance : Rule ViewRule := ⟨ViewRule.name⟩
open Qed.Diagnostics in
instance : Rule TraceRule := ⟨TraceRule.name⟩
open Qed.Diagnostics in
instance : Rule ProcedureRule := ⟨ProcedureRule.name⟩
open Qed.Diagnostics in
instance : Rule LanguageRule := ⟨LanguageRule.name⟩
open Qed.Diagnostics in
instance : Rule AssemblyRule := ⟨AssemblyRule.name⟩

/-- An error diagnostic with a fix hint. -/
def err {α : Type} [Rule α] (element : String) (rule : α) (message hint : String) :
    Diagnostic :=
  { element, rule := Rule.code rule, severity := .Error, message, hint := some hint }

/-- A warning: a finding proved true that does not make the model fail. -/
def warn {α : Type} [Rule α] (element : String) (rule : α) (message hint : String) :
    Diagnostic :=
  { element, rule := Rule.code rule, severity := .Warning, message, hint := some hint }

end Qed
