/-
Calls of library operations in values (`the result of fault margin with
(the raw)`, step 35d): the canonical IR keeps each call as `Invoke`, so a
model prints back as written. Like derived values, calls are checked here and
then expanded: every call replaced by the operation's cases, the arguments put
for the parameters, exactly as the Rust side does (`qed_model::invoke::expand`),
so every rule and proof of the gate applies to the expanded model unchanged.

Two rules of their own, on the model before expansion:
- `L.Call`: a value calls an operation with a body that never refuses, with
  one value per parameter; a body calls only operations written before it, so
  expansion ends. Every call is one the gate follows (in a rule, a guard, an
  effect, a call's argument or a body): one elsewhere is refused.
- `L.CallPre`: every argument lies within its parameter's range and length,
  in every state that fits the bounds of the call's context, refined by the
  conditions of the conditional values it is chosen in (`pre_sound`).
-/
import Qed.Gate.Ranges
import Qed.Gate.Lists
import Qed.Report

namespace Qed.Calls
open QedJson Qed Qed.IR Qed.Expressions Qed.Ranges Qed.Lists
open Qed.Diagnostics (ModelRule)


/-! ## Calls as written: found in the JSON of the model -/

/-- Every call in a JSON tree: the operation and the number of arguments. -/
partial def found : Json → List (String × Nat)
  | .obj kvs =>
    let here := match kvs.toList with
      | [("Invoke", .obj inner)] =>
        match inner.toList.lookup "operation", inner.toList.lookup "args" with
        | some (.str o), some (.arr xs) => [(o, xs.size)]
        | _, _ => []
      | _ => []
    here ++ kvs.toList.flatMap fun (_, v) => found v
  | .arr items => items.toList.flatMap found
  | _ => []

/-- An operation that can be called in a value: a body, never refusing. -/
def callable (o : Operation) : Bool := !o.cases.isEmpty && !o.refuses

/-- `L.Call` for one call, at an element; `before`: the operations it may call. -/
def callOk (element : Id) (before : List Operation) (c : String × Nat) : Option Diagnostic :=
  match before.find? (·.id == c.1) with
  | none => some (err element ModelRule.LCall
      s!"the call of {words (lastSegment c.1)} names no operation written before it"
      "call only operations written earlier in the model; none may call itself")
  | some o =>
    if !callable o then some (err element ModelRule.LCall
      s!"{words o.name} {if o.cases.isEmpty then "is a bridge to a library" else "may refuse"}: it is not a value"
      "set an attribute to its result in a transition instead")
    else if o.params.size != c.2 then some (err element ModelRule.LCall
      s!"{words o.name} takes {o.params.size} values, given {c.2}"
      "pass one value per parameter, in order")
    else none

/-- `L.Call`: bodies call earlier operations; classes and queries any. -/
def shape (m : Model) : List Diagnostic :=
  let ops := m.operations.toList
  let rec bodies (seen : List Operation) : List Operation → List Diagnostic
    | [] => []
    | o :: rest =>
      (o.cases.toList.flatMap fun c => found (toJson c)).filterMap (callOk o.id seen)
        ++ bodies (seen ++ [o]) rest
  bodies [] ops
  ++ m.classes.toList.flatMap (fun c => (found (toJson c)).filterMap (callOk c.id ops))
  ++ m.queries.toList.flatMap (fun q => (found (toJson q)).filterMap (callOk q.id ops))

/-! ## Calls with the bounds of the states they are evaluated in -/

/-- A call in a value, with the bounds of every state it is evaluated in. -/
structure CallSite where
  element : Id
  bounds : Bounds
  op : Id
  args : List Expr

mutual
/-- The calls in an expression: a chosen value sees its condition hold, the
other value sees it fail. Quantifier bodies are sites of their own
(`Ranges.bodies`), with their element's bounds: not entered here. -/
def callsIn (el : Id) (B : Bounds) : Expr → List CallSite
  | .Invoke o args => ⟨el, B, o, (ExprList.toArray args).toList⟩ :: callsInList el B args
  | .Choice c a b => callsIn el B c ++ callsIn el (refine B c) a ++ callsIn el (refineFalse B c) b
  | .Unary _ x => callsIn el B x
  | .Binary _ l r => callsIn el B l ++ callsIn el B r
  | .Length t => callsIn el B t
  | .Contains t p => callsIn el B t ++ callsIn el B p
  | .Member o _ => callsIn el B o
  | .Presence v _ => callsIn el B v
  | .TextTest t _ => callsIn el B t
  | .Reachable v o _ _ _ => callsIn el B v ++ callsIn el B o
  | _ => []
def callsInList (el : Id) (B : Bounds) : ExprList → List CallSite
  | .nil => []
  | .cons h t => callsIn el B h ++ callsInList el B t
end

def callSites (m : Model) : List CallSite :=
  (sites m).flatMap fun s => callsIn s.element (refineOpt s.bounds s.guard) s.expr

/-- Every call is followed: as many call sites as calls written. -/
def followed (m : Model) : List Diagnostic :=
  let written := (found (toJson m)).length
  if (callSites m).length == written then []
  else [err m.name ModelRule.LCall
    s!"{written - (callSites m).length} call(s) of operations are where the gate does not follow them yet"
    "call operations in rules, guards, effects and bodies; not in postconditions, queries, or conditions over another object's list"]

/-- An argument, with its call and its parameter. -/
def argSites (m : Model) : List (CallSite × Parameter × Expr) :=
  (callSites m).flatMap fun s =>
    match m.operations.toList.find? (·.id == s.op) with
    | some o => (o.params.toList.zip s.args).map fun (p, a) => (s, p, a)
    | none => []

def argWhat (a : CallSite × Parameter × Expr) : String :=
  s!"the value passed to {words (lastSegment a.1.op)} for {words a.2.1.name}"

def rangeOk (a : CallSite × Parameter × Expr) : Option Diagnostic :=
  match a.2.1.range with
  | none => none
  | some r =>
    match bound a.1.bounds a.2.2 with
    | none => some (err a.1.element ModelRule.LCallPre
        s!"cannot show that {argWhat a} is within the parameter's range ({rangeText r})"
        "pass a value whose integers all have ranges; a call is not yet an argument")
    | some i =>
      if i.within (ofRange r) then none
      else some (err a.1.element ModelRule.LCallPre
        s!"{argWhat a} may be anything from {num i.lo} to {num i.hi}, outside the parameter's range ({rangeText r})"
        "choose the call only when the value fits, (… if the … is at most …, otherwise …), or narrow a range")

def lengthOk (a : CallSite × Parameter × Expr) : Option Diagnostic :=
  match a.2.1.length with
  | none => none
  | some n =>
    match lengthBound a.1.bounds a.2.2 with
    | some i =>
      if i.hi ≤ n then none
      else some (err a.1.element ModelRule.LCallPre
        s!"{argWhat a} may have {num i.hi} characters, more than its {num n}"
        "pass a text with a stated length no longer than the parameter's")
    | none => some (err a.1.element ModelRule.LCallPre
        s!"cannot show that {argWhat a} fits its {num n} characters"
        "pass a text attribute or parameter with a stated length")

/-- `L.CallPre`. -/
def pre (m : Model) : List Diagnostic :=
  report (argSites m) rangeOk ++ report (argSites m) lengthOk

/-! ## Specification and soundness of `L.CallPre` -/

def Spec (m : Model) : Prop :=
  ∀ a ∈ argSites m,
    (∀ r, a.2.1.range = some r → ∀ ρ, Fits a.1.bounds ρ →
      ∀ k, eval ρ a.2.2 = some (.int k) → (ofRange r).has k)
    ∧ (∀ n, a.2.1.length = some n → ∀ ρ, Fits a.1.bounds ρ →
      ∀ s, eval ρ a.2.2 = some (.text s) → (s.length : Int) ≤ n)

theorem rangeOk_sound {a : CallSite × Parameter × Expr} (h : rangeOk a = none) :
    ∀ r, a.2.1.range = some r → ∀ ρ, Fits a.1.bounds ρ →
      ∀ k, eval ρ a.2.2 = some (.int k) → (ofRange r).has k := by
  intro r hr ρ hB k hk
  unfold rangeOk at h
  rw [hr] at h
  simp only at h
  split at h
  · cases h
  next i hi =>
    split at h
    next hw =>
      have := bound_sound hB a.2.2 i k hi hk
      unfold Iv.within at hw; unfold Iv.has at *
      omega
    · cases h

theorem lengthOk_sound {a : CallSite × Parameter × Expr} (h : lengthOk a = none) :
    ∀ n, a.2.1.length = some n → ∀ ρ, Fits a.1.bounds ρ →
      ∀ s, eval ρ a.2.2 = some (.text s) → (s.length : Int) ≤ n := by
  intro n hn ρ hB s hs
  unfold lengthOk at h
  rw [hn] at h
  simp only at h
  split at h
  next i hi =>
    split at h
    next hw =>
      have := lengthBound_sound hB hi hs
      unfold Iv.has at this
      omega
    · cases h
  · cases h

theorem pre_sound (m : Model) (h : pre m = []) : Spec m := by
  unfold pre at h
  have hr := report_sound (append_eq_nil_left h)
  have hl := report_sound (append_eq_nil_right h)
  intro a ha
  exact ⟨rangeOk_sound (hr a ha), lengthOk_sound (hl a ha)⟩

/-! ## Expansion -/

/-- The cases of an operation that always gives a result, as one value:
`(A if C, B if D, otherwise E)`; none when a case lacks its parts. -/
def body (o : Operation) : Option Expr :=
  match o.cases.toList.reverse with
  | [] => none
  | last :: earlier =>
    earlier.foldl (fun acc c => do
      let e ← acc
      let g ← c.condition
      let r ← c.result
      pure (.Choice g r e)) last.result

/-- `{"ParamRef": {"name": P}}` replaced by the argument of P. A body sees
only its parameters (`L.Body`), so no other name can be caught. -/
partial def substitute (args : List (String × Json)) : Json → Json
  | .obj kvs =>
    let direct : Option Json := match kvs.toList with
      | [("ParamRef", .obj inner)] =>
        match inner.toList with
        | [("name", .str p)] => args.lookup p
        | _ => none
      | _ => none
    match direct with
    | some v => v
    | none => .obj (kvs.map fun (k, v) => (k, substitute args v))
  | .arr items => .arr (items.map (substitute args))
  | j => j

/-- Every call replaced by the operation's body (arguments expanded first). -/
partial def replace (bodies : List (String × List String × Json)) : Json → Json
  | .obj kvs =>
    let kvs := kvs.map fun (k, v) => (k, replace bodies v)
    let entries : List (String × Json) := kvs.toList
    let direct : Option Json := match entries with
      | [("Invoke", .obj inner)] =>
        match inner.toList.lookup "operation", inner.toList.lookup "args" with
        | some (.str o), some (.arr xs) =>
          (bodies.find? (·.1 == o)).map fun (_, ps, b) => substitute (ps.zip xs.toList) b
        | _, _ => none
      | _ => none
    match direct with
    | some v => v
    | none => .obj kvs
  | .arr items => .arr (items.map (replace bodies))
  | j => j

/-- The model's JSON with every call expanded: each body expanded by the
operations before it, then the whole model. Assumes `shape` holds. -/
def expand (m : Model) (json : Json) : Json :=
  let bodies := m.operations.toList.foldl (fun acc o =>
    if callable o then
      match body o with
      | some b => acc ++ [(o.id, o.params.toList.map (·.name), replace acc (toJson b))]
      | none => acc
    else acc) []
  replace bodies json

end Qed.Calls
