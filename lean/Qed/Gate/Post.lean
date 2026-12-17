/-
Postconditions: `afterwards …` on a transition states what holds after the
event, reading `the X before the event` for the values before it (OCL's
`@pre`). The gate proves each one from the transition's condition and
effects, and refuses what it cannot prove (`P.Unproved`).

The state after a transition is `after ρ t`: each attribute an effect sets
has the effect's value, computed from the values before the event (`ρ`); the
others keep theirs. `wp` replaces, in the postcondition, each attribute the
transition sets by the effect's value, and each value from before the event
by the attribute: `wp_sound` proves that the result means, before the event,
what the postcondition means after it. The prover `proves` then shows the
result true in every state that respects the ranges and the condition:
linear arithmetic with cancellation (`lin`, `norm`), the intervals of the
ranges narrowed by the condition (`tiv`), comparisons of literals and of a
value with itself, and the condition's own parts. `proves_sound` proves it.
-/
import Qed.Gate.Exclusive

namespace Qed.Post
open Qed.Diagnostics (ModelRule)
open Qed Qed.IR Qed.Expressions Qed.Ranges

/-! ## The state after a transition (semantics) -/

/-- The effect that sets an attribute, if any. -/
def setBy (t : Transition) (a : Id) : Option Assignment :=
  t.effect.toList.find? (·.target == a)

/-- Whether an operation's result sets the attribute. -/
def called (t : Transition) (a : Id) : Bool := t.calls.toList.any (·.target == a)

/-- Whether the transition changes the list. -/
def updated (t : Transition) (a : Id) : Bool := t.updates.toList.any (·.target == a)

/-- The change of a list, when the transition changes it exactly once. -/
def theUpdate (t : Transition) (a : Id) : Option ListUpdate :=
  match t.updates.toList.filter (·.target == a) with
  | [u] => some u
  | _ => none

/-- A list after the transition: a value added at its end, or emptied.
Unknown when the transition changes it more than once. -/
def afterList (ρ : Env) (t : Transition) (a : Id) : Option (List Val) :=
  if updated t a then
    match theUpdate t a with
    | some ⟨_, .Append, some v⟩ => (ρ.list a).bind fun xs => (eval ρ v).map fun x => xs ++ [x]
    | some ⟨_, .Clear, _⟩ => some []
    | _ => none
  else ρ.list a

/-- The state after the transition, seen from the state before it. Values
that the gate does not follow (results of operations) are unknown. -/
def after (ρ : Env) (t : Transition) : Env where
  attr a := match setBy t a with
    | some x => eval ρ x.value
    | none => if called t a then none else ρ.attr a
  param := ρ.param
  list a := afterList ρ t a
  pre := ρ.attr
  -- The event changes only its own object: the population is the same.
  link := ρ.link
  objLink := ρ.objLink
  objAttr := ρ.objAttr

/-! ## The postcondition before the event -/

/-- The number of elements of a list after the transition, read before it. -/
def wpCount (t : Transition) (a : Id) : Option Expr :=
  if updated t a then
    match theUpdate t a with
    | some ⟨_, .Append, some _⟩ => some (.Binary .Add (.Count a) (.IntLit 1))
    | some ⟨_, .Clear, _⟩ => some (.IntLit 0)
    | _ => none
  else some (.Count a)

/-- The sum of a list after the transition, read before it. -/
def wpSum (t : Transition) (a : Id) : Option Expr :=
  if updated t a then
    match theUpdate t a with
    | some ⟨_, .Append, some v⟩ => some (.Binary .Add (.Sum a) v)
    | some ⟨_, .Clear, _⟩ => some (.IntLit 0)
    | _ => none
  else some (.Sum a)

/-- An object reached through associations from the object of the event
(`the country of the customer`, step 28d). -/
def linkedChain : Expr → Bool
  | .Linked _ => true
  | .LinkedFrom o _ => linkedChain o
  | _ => false

/-- An object reached through associations is the same after the event. -/
theorem eval_linkedChain_after (ρ : Env) (t : Transition) (x : Expr) :
    linkedChain x = true → eval (after ρ t) x = eval ρ x := by
  induction x using Qed.Expressions.Expr.rec (motive_2 := fun _ => True) with
  | Linked e => intro; simp only [eval, after]
  | LinkedFrom o e ih => intro h; simp only [eval]; rw [ih h]; rfl
  | nil | cons _ _ _ _ => trivial
  | _ => intro h; simp [linkedChain] at h

/-- The postcondition, read before the event: what it says of the state
after the transition, said of the state before it. `none` when it reads what
the gate does not follow. An event changes only its own object, so a value
of an object reached through associations reads the same before and after
it (step 28d). -/
def wp (t : Transition) : Expr → Option Expr
  | .AttrRef a =>
    match setBy t a with
    | some x => some x.value
    | none => if called t a then none else some (.AttrRef a)
  | .Before a => some (.AttrRef a)
  | .DerivedRef _ => none
  | .Invoke _ _ => none
  | .Repeat _ _ _ _ _ => none
  | .Accumulate _ _ _ => none
  | .Count a => wpCount t a
  | .Sum a => wpSum t a
  -- Followed only when the transition leaves the list alone.
  | .Extreme a w k => if updated t a then none else some (.Extreme a w k)
  -- Another object's values: unchanged by the event when it is reached
  -- through associations; an element of a list is not followed.
  | .Member x a => if linkedChain x then some (.Member x a) else none
  | .Linked _ | .LinkedFrom _ _ => none
  -- How many objects a far end holds: unchanged by the event, which
  -- changes only its own object (step 28d). A condition on each of them
  -- may read this object's values: not followed.
  | .LinkedCount e => some (.LinkedCount e)
  | .LinkedEach _ _ _ _ | .LinkedSum _ _ _ => none
  | .Presence _ _ => none
  | .ElementsOf _ _ _ _ _ => none
  | .Parts _ _ _ _ => none
  | .Reachable _ _ _ _ _ => none
  | .Distinct _ _ _ _ _ => none
  | .AllDistinct _ => none
  | .TextTest _ _ => none
  -- Texts made from texts (step 35e): not followed.
  | .Concat _ _ | .Slice _ _ _ | .Lowercase _ | .Spell _ _ _ _ | .EndOf _ _ => none
  | .Unary op e => (wp t e).map (.Unary op)
  | .Binary op l r =>
    match wp t l, wp t r with
    | some l', some r' => some (.Binary op l' r')
    | _, _ => none
  | .Length e => (wp t e).map .Length
  | .PowerOfTwo e => (wp t e).map .PowerOfTwo
  | .Contains x y =>
    match wp t x, wp t y with
    | some x', some y' => some (.Contains x' y')
    | _, _ => none
  | .Exists _ _ _ => none
  | .ForAll _ _ _ => none
  | .Choice c a b =>
    match wp t c, wp t a, wp t b with
    | some c', some a', some b' => some (.Choice c' a' b')
    | _, _, _ => none
  | .BoolLit b => some (.BoolLit b)
  | .IntLit v => some (.IntLit v)
  | .DecimalLit d => some (.DecimalLit d)
  | .StringLit s => some (.StringLit s)
  | .EnumLit l => some (.EnumLit l)
  | .ParamRef p => some (.ParamRef p)

theorem sumVals_append (xs : List Val) (x : Val) (s : Int) (h : sumVals (xs ++ [x]) = some s) :
    ∃ s' v, sumVals xs = some s' ∧ x = .int v ∧ s = s' + v := by
  induction xs generalizing s with
  | nil =>
    cases x with
    | int v => simp [sumVals] at h; exact ⟨0, v, rfl, rfl, by omega⟩
    | _ => simp [sumVals] at h
  | cons y ys ih =>
    cases y with
    | int u =>
      simp only [List.cons_append, sumVals, Option.map_eq_some_iff] at h
      obtain ⟨r, hr, rfl⟩ := h
      obtain ⟨s', v, h1, h2, h3⟩ := ih r hr
      exact ⟨u + s', v, by simp [sumVals, h1], h2, by omega⟩
    | _ => simp [sumVals] at h

/-- Whatever the postcondition gives after the event, its reading before the
event gives the same: so if the reading before is always true, so is the
postcondition after. -/
theorem wp_sound (ρ : Env) (t : Transition) :
    ∀ (p q : Expr), wp t p = some q → ∀ w, eval (after ρ t) p = some w → eval ρ q = some w := by
  intro p
  induction p using Qed.Expressions.Expr.rec (motive_2 := fun _ => True) with
  | nil => trivial
  | cons _ _ _ _ => trivial
  | AttrRef a =>
    intro q h w hw
    simp only [wp] at h
    split at h
    next x hx =>
      cases h
      simpa only [eval, after, hx] using hw
    next hx =>
      split at h
      · cases h
      next hc =>
        cases h
        simpa only [eval, after, hx, hc, Bool.false_eq_true, ↓reduceIte] using hw
  | Before a => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | DerivedRef _ => intro q h; simp [wp] at h
  | Invoke _ _ _ => intro q h; simp [wp] at h
  | Repeat _ _ _ _ _ _ _ _ => intro q h; simp [wp] at h
  | Accumulate _ _ _ _ => intro q h; simp [wp] at h
  | Member x a _ =>
    intro q h w hw
    simp only [wp] at h
    split at h
    next hx =>
      cases h
      have e := eval_linkedChain_after ρ t x hx
      simp only [eval, e] at hw ⊢
      simpa only [after] using hw
    next => cases h
  | Linked _ => intro q h; simp [wp] at h
  | LinkedFrom _ _ _ => intro q h; simp [wp] at h
  | LinkedCount _ =>
    intro q h w hw
    simp only [wp, Option.some.injEq] at h
    subst h
    simpa only [eval, after] using hw
  | LinkedEach _ _ _ _ _ | LinkedSum _ _ _ _ => intro q h; simp [wp] at h
  | Presence _ _ _ => intro q h; simp [wp] at h
  | ElementsOf _ _ _ _ _ _ _ => intro q h; simp [wp] at h
  | Parts _ _ _ _ _ _ => intro q h; simp [wp] at h
  | Reachable _ _ _ _ _ _ _ => intro q h; simp [wp] at h
  | Distinct _ _ _ _ _ _ _ => intro q h; simp [wp] at h
  | AllDistinct _ => intro q h; simp [wp] at h
  | TextTest _ _ _ => intro q h; simp [wp] at h
  | Concat _ _ _ _ | Slice _ _ _ _ _ _ | Lowercase _ _ | Spell _ _ _ _ _ _ | EndOf _ _ =>
    intro q h; simp [wp] at h
  | Count a =>
    intro q h w hw
    simp only [wp, wpCount] at h
    simp only [eval, after, afterList] at hw
    split at h
    next hu =>
      simp only [hu, ↓reduceIte] at hw
      split at h
      next v hv =>
        cases h
        rw [hv] at hw
        simp only [Option.map_eq_some_iff, Option.bind_eq_some_iff] at hw
        obtain ⟨ys, ⟨xs, hxs, hys⟩, rfl⟩ := hw
        obtain ⟨x, _, rfl⟩ := hys
        simp [eval, hxs, binop, intOp]
      next hv =>
        cases h
        rw [hv] at hw
        simp only [Option.map_some, Option.some.injEq] at hw
        subst hw
        simp [eval]
      next => cases h
    next hu =>
      cases h
      simp only [hu, Bool.false_eq_true, ↓reduceIte] at hw
      simpa only [eval] using hw
  | Sum a =>
    intro q h w hw
    simp only [wp, wpSum] at h
    simp only [eval, after, afterList] at hw
    split at h
    next hu =>
      simp only [hu, ↓reduceIte] at hw
      split at h
      next v hv =>
        cases h
        rw [hv] at hw
        simp only [Option.bind_eq_some_iff, Option.map_eq_some_iff] at hw
        obtain ⟨ys, ⟨xs, hxs, hys⟩, s, hs, rfl⟩ := hw
        obtain ⟨x, hx, rfl⟩ := hys
        obtain ⟨s', u, h1, rfl, rfl⟩ := sumVals_append xs x s hs
        simp [eval, hxs, h1, hx, binop, intOp]
      next hv =>
        cases h
        rw [hv] at hw
        simp [sumVals] at hw
        simp [eval, ← hw]
      next => cases h
    next hu =>
      cases h
      simp only [hu, Bool.false_eq_true, ↓reduceIte] at hw
      simpa only [eval] using hw
  | Extreme a w k =>
    intro q h v hw
    simp only [wp] at h
    simp only [eval, after, afterList] at hw
    split at h
    next => cases h
    next hu =>
      cases h
      simp only [hu, Bool.false_eq_true, ↓reduceIte] at hw
      simpa only [eval] using hw
  | Unary op e ih =>
    intro q h w hw
    simp only [wp, Option.map_eq_some_iff] at h
    obtain ⟨e', he, rfl⟩ := h
    cases op with
    | Neg =>
      simp only [eval] at hw ⊢
      cases hx : eval (after ρ t) e with
      | none => simp [hx] at hw
      | some x => rw [ih e' he x hx]; simpa [hx] using hw
    | Not =>
      simp only [eval] at hw ⊢
      cases hx : eval (after ρ t) e with
      | none => simp [hx] at hw
      | some x => rw [ih e' he x hx]; simpa [hx] using hw
  | Binary op l r ihl ihr =>
    intro q h w hw
    simp only [wp] at h
    split at h
    next l' r' hl hr =>
      cases h
      simp only [eval] at hw ⊢
      cases hx : eval (after ρ t) l with
      | none => rw [hx] at hw; simp [binop] at hw
      | some x =>
        cases hy : eval (after ρ t) r with
        | none => rw [hy] at hw; cases x <;> simp [binop] at hw
        | some y => rw [ihl l' hl x hx, ihr r' hr y hy]; rw [hx, hy] at hw; exact hw
    next => cases h
  | Length e ih =>
    intro q h w hw
    simp only [wp, Option.map_eq_some_iff] at h
    obtain ⟨e', he, rfl⟩ := h
    simp only [eval] at hw ⊢
    cases hx : eval (after ρ t) e with
    | none => simp [hx] at hw
    | some x => rw [ih e' he x hx]; simpa [hx] using hw
  | PowerOfTwo e ih =>
    intro q h w hw
    simp only [wp, Option.map_eq_some_iff] at h
    obtain ⟨e', he, rfl⟩ := h
    simp only [eval] at hw ⊢
    cases hx : eval (after ρ t) e with
    | none => simp [hx] at hw
    | some x => rw [ih e' he x hx]; simpa [hx] using hw
  | Contains x y ihx ihy =>
    intro q h w hw
    simp only [wp] at h
    split at h
    next x' y' hx' hy' =>
      cases h
      simp only [eval] at hw ⊢
      cases ha : eval (after ρ t) x with
      | none => simp [ha] at hw
      | some a =>
        cases hb : eval (after ρ t) y with
        | none => simp [ha, hb] at hw
        | some b => rw [ihx x' hx' a ha, ihy y' hy' b hb]; simpa [ha, hb] using hw
    next => cases h
  | Exists _ _ _ _ => intro q h; simp [wp] at h
  | ForAll _ _ _ _ => intro q h; simp [wp] at h
  | Choice c a b ihc iha ihb =>
    intro q h w hw
    simp only [wp] at h
    split at h
    next c' a' b' hc ha hb =>
      cases h
      simp only [eval] at hw
      split at hw
      next hcv => simp only [eval, ihc c' hc _ hcv]; exact iha a' ha w hw
      next hcv => simp only [eval, ihc c' hc _ hcv]; exact ihb b' hb w hw
      next => cases hw
    next => cases h
  | BoolLit _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | IntLit _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | DecimalLit _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | StringLit _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | EnumLit _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw
  | ParamRef _ => intro q h w hw; simp only [wp, Option.some.injEq] at h; subst h; exact hw

/-! ## Linear forms -/

/-- A sum of terms `c × e`. -/
abbrev Terms := List (Expr × Int)

def tval (ρ : Env) : Terms → Option Int
  | [] => some 0
  | (a, c) :: ts =>
    match eval ρ a, tval ρ ts with
    | some (.int x), some s => some (c * x + s)
    | _, _ => none

theorem tval_cons {ρ : Env} {a : Expr} {c s : Int} {ts : Terms}
    (h : tval ρ ((a, c) :: ts) = some s) :
    ∃ x s', eval ρ a = some (.int x) ∧ tval ρ ts = some s' ∧ s = c * x + s' := by
  simp only [tval] at h
  split at h
  next x s' hx hs =>
    simp only [Option.some.injEq] at h
    exact ⟨x, s', hx, hs, h.symm⟩
  next => cases h

/-- Add `c × a` to a sum, merging it with a term on the same `a`, and
dropping a term whose coefficient becomes 0. -/
def insert (a : Expr) (c : Int) : Terms → Terms
  | [] => if c = 0 then [] else [(a, c)]
  | (b, d) :: ts =>
    if a = b then (if c + d = 0 then ts else (b, c + d) :: ts)
    else (b, d) :: insert a c ts

theorem insert_sound {ρ : Env} {a : Expr} {c x : Int} (hx : eval ρ a = some (.int x)) :
    ∀ (ts : Terms) (s : Int), tval ρ ts = some s → tval ρ (insert a c ts) = some (c * x + s) := by
  intro ts
  induction ts with
  | nil =>
    intro s h
    simp only [tval, Option.some.injEq] at h
    subst h
    simp only [insert]
    split
    next hc => subst hc; simp [tval]
    next => simp [tval, hx]
  | cons p ts ih =>
    intro s h
    obtain ⟨b, d⟩ := p
    obtain ⟨y, s', hy, hs', rfl⟩ := tval_cons h
    simp only [insert]
    split
    next hab =>
      subst hab
      rw [hx] at hy
      simp only [Option.some.injEq, Val.int.injEq] at hy
      subst hy
      split
      next hcd =>
        rw [hs']
        have : c * x + d * x = 0 := by rw [← Int.add_mul, hcd, Int.zero_mul]
        simp only [Option.some.injEq]
        omega
      next =>
        simp only [tval, hx, hs', Option.some.injEq]
        rw [Int.add_mul]
        omega
    next =>
      simp only [tval, hy, ih s' hs', Option.some.injEq]
      omega

/-- The sum with the terms on the same expression merged. -/
def norm : Terms → Terms
  | [] => []
  | (a, c) :: ts => insert a c (norm ts)

theorem norm_sound {ρ : Env} : ∀ (ts : Terms) (s : Int), tval ρ ts = some s → tval ρ (norm ts) = some s := by
  intro ts
  induction ts with
  | nil => intro s h; exact h
  | cons p ts ih =>
    intro s h
    obtain ⟨a, c⟩ := p
    obtain ⟨x, s', hx, hs', rfl⟩ := tval_cons h
    exact insert_sound hx _ _ (ih s' hs')

theorem tval_append {ρ : Env} : ∀ (xs ys : Terms) (a b : Int),
    tval ρ xs = some a → tval ρ ys = some b → tval ρ (xs ++ ys) = some (a + b) := by
  intro xs
  induction xs with
  | nil =>
    intro ys a b ha hb
    simp only [tval, Option.some.injEq] at ha
    subst ha
    simp [hb]
  | cons p xs ih =>
    intro ys a b ha hb
    obtain ⟨e, c⟩ := p
    obtain ⟨x, s', hx, hs', rfl⟩ := tval_cons ha
    simp only [List.cons_append, tval, hx, ih ys s' b hs' hb, Option.some.injEq]
    omega

def negTerms (ts : Terms) : Terms := ts.map fun p => (p.1, -p.2)

theorem tval_neg {ρ : Env} : ∀ (ts : Terms) (a : Int), tval ρ ts = some a → tval ρ (negTerms ts) = some (-a) := by
  intro ts
  induction ts with
  | nil =>
    intro a h
    simp only [tval, Option.some.injEq] at h
    subst h
    rfl
  | cons p ts ih =>
    intro a h
    obtain ⟨e, c⟩ := p
    obtain ⟨x, s', hx, hs', rfl⟩ := tval_cons h
    have hn := ih s' hs'
    simp only [negTerms, List.map_cons] at hn ⊢
    simp only [tval, hx, hn, Option.some.injEq, Int.neg_mul]
    omega

/-- A linear form: terms and a constant. -/
structure Lin where
  terms : Terms
  const : Int

def Lin.add (p q : Lin) : Lin := ⟨p.terms ++ q.terms, p.const + q.const⟩
def Lin.neg (p : Lin) : Lin := ⟨negTerms p.terms, -p.const⟩
def atom (e : Expr) : Lin := ⟨[(e, 1)], 0⟩

def lval (ρ : Env) (p : Lin) : Option Int := (tval ρ p.terms).map (· + p.const)

/-- An integer expression as a linear form: sums, differences and negations
of terms. Anything else is one term. -/
def lin : Expr → Lin
  | .IntLit v => ⟨[], v⟩
  | .Unary .Neg e => (lin e).neg
  | .Binary .Add l r => (lin l).add (lin r)
  | .Binary .Sub l r => (lin l).add (lin r).neg
  | e => atom e

theorem atom_sound {ρ : Env} {e : Expr} {v : Int} (h : eval ρ e = some (.int v)) :
    lval ρ (atom e) = some v := by
  simp [lval, atom, tval, h]

theorem lval_add {ρ : Env} {p q : Lin} {a b : Int} (hp : lval ρ p = some a) (hq : lval ρ q = some b) :
    lval ρ (p.add q) = some (a + b) := by
  simp only [lval, Option.map_eq_some_iff] at hp hq
  obtain ⟨s, hs, rfl⟩ := hp
  obtain ⟨t, ht, rfl⟩ := hq
  simp only [lval, Lin.add, tval_append _ _ s t hs ht, Option.map_some, Option.some.injEq]
  omega

theorem lval_neg {ρ : Env} {p : Lin} {a : Int} (hp : lval ρ p = some a) :
    lval ρ p.neg = some (-a) := by
  simp only [lval, Option.map_eq_some_iff] at hp
  obtain ⟨s, hs, rfl⟩ := hp
  simp only [lval, Lin.neg, tval_neg _ s hs, Option.map_some, Option.some.injEq]
  omega

theorem lin_sound (ρ : Env) : ∀ (e : Expr) (v : Int), eval ρ e = some (.int v) → lval ρ (lin e) = some v := by
  intro e
  induction e using Qed.Expressions.Expr.rec (motive_2 := fun _ => True) with
  | nil => trivial
  | cons _ _ _ _ => trivial
  | IntLit k =>
    intro v h
    simp only [eval, Option.some.injEq, Val.int.injEq] at h
    subst h
    simp [lin, lval, tval]
  | Unary op x ih =>
    intro v h
    cases op with
    | Neg =>
      simp only [eval] at h
      split at h
      next w hw =>
        simp only [Option.some.injEq, Val.int.injEq] at h
        subst h
        simp only [lin]
        exact lval_neg (ih w hw)
      next => cases h
    | Not => simp only [lin]; exact atom_sound h
  | Binary op l r ihl ihr =>
    intro v h
    cases op with
    | Add =>
      obtain ⟨x, y, hx, hy, hv⟩ := binop_int h
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hv
      subst hv
      simp only [lin]
      exact lval_add (ihl x hx) (ihr y hy)
    | Sub =>
      obtain ⟨x, y, hx, hy, hv⟩ := binop_int h
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hv
      subst hv
      simp only [lin]
      rw [Int.sub_eq_add_neg]
      exact lval_add (ihl x hx) (lval_neg (ihr y hy))
    | Mul | Lt | Le | Gt | Ge | Eq | Ne | And | Or => simp only [lin]; exact atom_sound h
  | BoolLit _ | DecimalLit _ | StringLit _ | EnumLit _ | AttrRef _ | ParamRef _ | Before _
  | DerivedRef _ | Invoke _ _ _ | Repeat _ _ _ _ _ _ _ _ | Accumulate _ _ _ _ | Count _ | Sum _ | Extreme _ _ _ | Member _ _ _ | Linked _ | LinkedFrom _ _ _ | LinkedCount _ | LinkedEach _ _ _ _ _ | LinkedSum _ _ _ _ | Presence _ _ _
  | ElementsOf _ _ _ _ _ _ _ | Parts _ _ _ _ _ _ | Reachable _ _ _ _ _ _ _ | TextTest _ _ _
  | Distinct _ _ _ _ _ _ _ | Concat _ _ _ _ | Slice _ _ _ _ _ _ | Lowercase _ _ | Spell _ _ _ _ _ _
  | EndOf _ _ | AllDistinct _ =>
    intro v h; simp only [lin]; exact atom_sound h
  | Length _ _ | PowerOfTwo _ _ | Contains _ _ _ _ | Exists _ _ _ _ | ForAll _ _ _ _
  | Choice _ _ _ _ _ _ =>
    intro v h; simp only [lin]; exact atom_sound h

/-! ## Intervals of linear forms -/

def tiv (B : Bounds) : Terms → Option Iv
  | [] => some ⟨0, 0⟩
  | (a, c) :: ts =>
    match bound B a, tiv B ts with
    | some i, some j => some (addIv (mulIv ⟨c, c⟩ i) j)
    | _, _ => none

theorem tiv_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) :
    ∀ (ts : Terms) (i : Iv) (s : Int), tiv B ts = some i → tval ρ ts = some s → i.has s := by
  intro ts
  induction ts with
  | nil =>
    intro i s hi hs
    simp only [tiv, Option.some.injEq] at hi
    simp only [tval, Option.some.injEq] at hs
    subst hi; subst hs
    exact ⟨Int.le_refl _, Int.le_refl _⟩
  | cons p ts ih =>
    intro i s hi hs
    obtain ⟨a, c⟩ := p
    obtain ⟨x, s', hx, hs', rfl⟩ := tval_cons hs
    simp only [tiv] at hi
    split at hi
    next ia j hia hj =>
      simp only [Option.some.injEq] at hi
      subst hi
      have h1 := bound_sound hB a ia x hia hx
      have h2 := mulIv_sound (i := ⟨c, c⟩) (x := c) ⟨Int.le_refl _, Int.le_refl _⟩ h1
      have h3 := ih j s' hj hs'
      unfold addIv Iv.has at *
      simp only at *
      generalize c * x = cx at *
      omega
    next => cases hi

/-- The comparison `op` of a value with 0 holds for every value in `i`. -/
def ivOk : BinaryOp → Iv → Bool
  | .Lt, i => decide (i.hi < 0)
  | .Le, i => decide (i.hi ≤ 0)
  | .Gt, i => decide (0 < i.lo)
  | .Ge, i => decide (0 ≤ i.lo)
  | .Eq, i => decide (i.lo = 0 ∧ i.hi = 0)
  | .Ne, i => decide (i.hi < 0 ∨ 0 < i.lo)
  | _, _ => false

theorem ivOk_sound {op : BinaryOp} {i : Iv} {x y : Int} {b : Bool} (hok : ivOk op i = true)
    (hi : i.has (x - y)) (h : intOp op x y = some (.bool b)) : b = true := by
  unfold Iv.has at hi
  cases op <;> simp [ivOk] at hok
    <;> simp only [intOp, Option.some.injEq, Val.bool.injEq] at h <;> subst h
    <;> simp <;> omega

/-! ## Comparisons -/

/-- Expressions whose value, when they have one, is an integer. -/
def isInt : Expr → Bool
  | .IntLit _ | .Count _ | .Sum _ | .Extreme _ _ _ | .Length _ | .PowerOfTwo _ => true
  | .Unary .Neg _ => true
  | .Binary .Add _ _ | .Binary .Sub _ _ | .Binary .Mul _ _ => true
  | _ => false

theorem binop_arith {op : BinaryOp} (hop : op = .Add ∨ op = .Sub ∨ op = .Mul)
    {a b : Option Val} {v : Val} (h : binop op a b = some v) : ∃ n, v = .int n := by
  match a, b with
  | some (.int x), some (.int y) =>
    rcases hop with rfl | rfl | rfl <;> simp only [binop, intOp, Option.some.injEq] at h
      <;> exact ⟨_, h.symm⟩
  | some (.bool x), some (.bool y) =>
    rcases hop with rfl | rfl | rfl <;> simp [binop, boolOp] at h
  | some (.text x), some (.text y) =>
    rcases hop with rfl | rfl | rfl <;> simp [binop, otherOp] at h
  | some (.enum x), some (.enum y) =>
    rcases hop with rfl | rfl | rfl <;> simp [binop, otherOp] at h
  | none, _ => simp [binop] at h
  | some (.int _), none | some (.bool _), none | some (.text _), none
  | some (.enum _), none => simp [binop] at h
  | some (.int _), some (.bool _) | some (.int _), some (.text _)
  | some (.int _), some (.enum _) | some (.bool _), some (.int _)
  | some (.bool _), some (.text _) | some (.bool _), some (.enum _)
  | some (.text _), some (.int _) | some (.text _), some (.bool _)
  | some (.text _), some (.enum _) | some (.enum _), some (.int _)
  | some (.enum _), some (.bool _) | some (.enum _), some (.text _) => simp [binop] at h

theorem isInt_sound {ρ : Env} {e : Expr} {v : Val} (hi : isInt e = true) (h : eval ρ e = some v) :
    ∃ n, v = .int n := by
  cases e with
  | IntLit k => simp only [eval, Option.some.injEq] at h; exact ⟨k, h.symm⟩
  | Count a =>
    simp only [eval, Option.map_eq_some_iff] at h
    obtain ⟨xs, _, rfl⟩ := h
    exact ⟨_, rfl⟩
  | Sum a =>
    simp only [eval, Option.bind_eq_some_iff, Option.map_eq_some_iff] at h
    obtain ⟨_, _, w, _, rfl⟩ := h
    exact ⟨w, rfl⟩
  | Extreme a _ _ =>
    simp only [eval, Option.bind_eq_some_iff, Option.map_eq_some_iff] at h
    obtain ⟨_, _, w, _, rfl⟩ := h
    exact ⟨w, rfl⟩
  | Length x =>
    simp only [eval] at h
    split at h
    next s _ => simp only [Option.some.injEq] at h; exact ⟨_, h.symm⟩
    next => cases h
  | PowerOfTwo x =>
    simp only [eval] at h
    split at h
    next n _ =>
      split at h
      next => simp only [Option.some.injEq] at h; exact ⟨_, h.symm⟩
      next => cases h
    next => cases h
  | Unary op x =>
    cases op with
    | Neg =>
      simp only [eval] at h
      split at h
      next w _ => simp only [Option.some.injEq] at h; exact ⟨_, h.symm⟩
      next => cases h
    | Not => simp [isInt] at hi
  | Binary op l r =>
    cases op with
    | Add => exact binop_arith (Or.inl rfl) h
    | Sub => exact binop_arith (Or.inr (Or.inl rfl)) h
    | Mul => exact binop_arith (Or.inr (Or.inr rfl)) h
    | Lt | Le | Gt | Ge | Eq | Ne | And | Or => simp [isInt] at hi
  | BoolLit _ | DecimalLit _ | StringLit _ | EnumLit _ | AttrRef _ | ParamRef _ | Before _
  | DerivedRef _ | Invoke _ _ | Repeat _ _ _ _ _ | Accumulate _ _ _ | Contains _ _ | Exists _ _ _ | ForAll _ _ _ | Choice _ _ _ | Member _ _ | Linked _ | LinkedFrom _ _ | LinkedCount _ | LinkedEach _ _ _ _ | LinkedSum _ _ _
  | Presence _ _ | ElementsOf _ _ _ _ _ | Parts _ _ _ _ | Reachable _ _ _ _ _ | TextTest _ _
  | Distinct _ _ _ _ _ | Concat _ _ | Slice _ _ _ | Lowercase _ | Spell _ _ _ _ | EndOf _ _
  | AllDistinct _ =>
    simp [isInt] at hi

/-- The comparison reads integers on both sides: an order, or an equality
with an integer calculation on one side. -/
def intCmp (op : BinaryOp) (l r : Expr) : Bool :=
  match op with
  | .Lt | .Le | .Gt | .Ge => true
  | .Eq | .Ne => isInt l || isInt r
  | _ => false

theorem binop_none_l {op : BinaryOp} {b : Option Val} : binop op none b = none := by
  simp [binop]

theorem binop_none_r {op : BinaryOp} {a : Option Val} : binop op a none = none := by
  match a with
  | none => simp [binop]
  | some (.int _) | some (.bool _) | some (.text _) | some (.enum _) | some (.obj _) =>
    simp [binop]

theorem intCmp_sound {ρ : Env} {op : BinaryOp} {l r : Expr} {b : Bool} (hc : intCmp op l r = true)
    (h : binop op (eval ρ l) (eval ρ r) = some (.bool b)) :
    ∃ x y, eval ρ l = some (.int x) ∧ eval ρ r = some (.int y) ∧ intOp op x y = some (.bool b) := by
  cases hl : eval ρ l with
  | none => rw [hl, binop_none_l] at h; cases h
  | some vl =>
  cases hr : eval ρ r with
  | none => rw [hr, binop_none_r] at h; cases h
  | some vr =>
  rw [hl, hr] at h
  have ints : (∃ x, vl = .int x) ∨ (∃ y, vr = .int y) ∨ (op = .Lt ∨ op = .Le ∨ op = .Gt ∨ op = .Ge) := by
    cases op with
    | Lt => exact Or.inr (Or.inr (Or.inl rfl))
    | Le => exact Or.inr (Or.inr (Or.inr (Or.inl rfl)))
    | Gt => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inl rfl))))
    | Ge => exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr rfl))))
    | Eq | Ne =>
      simp only [intCmp, Bool.or_eq_true] at hc
      rcases hc with hc | hc
      · exact Or.inl (isInt_sound hc hl)
      · exact Or.inr (Or.inl (isInt_sound hc hr))
    | Add | Sub | Mul | And | Or => simp [intCmp] at hc
  rcases ints with ⟨x, rfl⟩ | ⟨y, rfl⟩ | hop
  · obtain ⟨y, hy, hxy⟩ := binop_intL h
    exact ⟨x, y, rfl, hy, hxy⟩
  · obtain ⟨x, hx, hxy⟩ := binop_intR h
    exact ⟨x, y, hx, rfl, hxy⟩
  · match vl, vr with
    | .int x, .int y => exact ⟨x, y, rfl, rfl, h⟩
    | .bool _, .bool _ => rcases hop with rfl | rfl | rfl | rfl <;> simp [binop, boolOp] at h
    | .text _, .text _ => rcases hop with rfl | rfl | rfl | rfl <;> simp [binop, otherOp] at h
    | .enum _, .enum _ => rcases hop with rfl | rfl | rfl | rfl <;> simp [binop, otherOp] at h
    | .int _, .bool _ | .int _, .text _ | .int _, .enum _ | .bool _, .int _
    | .bool _, .text _ | .bool _, .enum _ | .text _, .int _ | .text _, .bool _
    | .text _, .enum _ | .enum _, .int _ | .enum _, .bool _ | .enum _, .text _ =>
      simp [binop] at h

/-- `l op r` holds by linear arithmetic over the intervals of `B`. -/
def cmpOk (B : Bounds) (op : BinaryOp) (l r : Expr) : Bool :=
  let L := (lin l).add (lin r).neg
  match tiv B (norm L.terms) with
  | some i => ivOk op ⟨i.lo + L.const, i.hi + L.const⟩
  | none => false

theorem cmpOk_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) {op : BinaryOp} {l r : Expr}
    {x y : Int} {b : Bool} (hok : cmpOk B op l r = true) (hx : eval ρ l = some (.int x))
    (hy : eval ρ r = some (.int y)) (h : intOp op x y = some (.bool b)) : b = true := by
  unfold cmpOk at hok
  simp only at hok
  split at hok
  next i hi =>
    have hL := lval_add (lin_sound ρ l x hx) (lval_neg (lin_sound ρ r y hy))
    simp only [lval, Option.map_eq_some_iff] at hL
    obtain ⟨s, hs, hsum⟩ := hL
    have hin := tiv_sound hB _ i s hi (norm_sound _ s hs)
    apply ivOk_sound hok _ h
    unfold Iv.has at *
    simp only at *
    omega
  next => cases hok

/-- A literal's value. -/
def litVal : Expr → Option Val
  | .IntLit v => some (.int v)
  | .BoolLit b => some (.bool b)
  | .StringLit s => some (.text s)
  | .EnumLit l => some (.enum l)
  | _ => none

theorem litVal_eval {ρ : Env} {e : Expr} {v : Val} (h : litVal e = some v) : eval ρ e = some v := by
  cases e <;> simp [litVal] at h <;> subst h <;> rfl

/-- A comparison of two literals that holds. -/
def litOk (op : BinaryOp) (l r : Expr) : Bool :=
  match litVal l, litVal r with
  | some a, some b => decide (binop op (some a) (some b) = some (.bool true))
  | _, _ => false

/-- A value compared with itself by `=`, `≤` or `≥`. -/
def sameOk (op : BinaryOp) (l r : Expr) : Bool :=
  decide (l = r) && (decide (op = .Eq) || decide (op = .Le) || decide (op = .Ge))

theorem sameOk_sound {op : BinaryOp} {a : Option Val} {b : Bool}
    (hop : (decide (op = .Eq) || decide (op = .Le) || decide (op = .Ge)) = true)
    (h : binop op a a = some (.bool b)) : b = true := by
  simp only [Bool.or_eq_true, decide_eq_true_eq] at hop
  match a with
  | none => simp [binop] at h
  | some (.int x) =>
    rcases hop with (rfl | rfl) | rfl <;> simp [binop, intOp] at h <;> subst h <;> simp
  | some (.bool x) =>
    rcases hop with (rfl | rfl) | rfl <;> simp [binop, boolOp] at h <;> subst h <;> simp
  | some (.text x) =>
    rcases hop with (rfl | rfl) | rfl <;> simp [binop, otherOp] at h <;> subst h <;> simp
  | some (.enum x) =>
    rcases hop with (rfl | rfl) | rfl <;> simp [binop, otherOp] at h <;> subst h <;> simp

/-! ## The prover -/

/-- A part of a postcondition that holds: `true`, a part of the condition,
or a comparison shown by the rules above. -/
def atomOk (B : Bounds) (facts : List Expr) (e : Expr) : Bool :=
  decide (e = .BoolLit true) || facts.any (fun f => decide (f = e)) ||
    match e with
    | .Binary op l r => litOk op l r || sameOk op l r || (intCmp op l r && cmpOk B op l r)
    | _ => false

def proves (B : Bounds) (facts : List Expr) : Expr → Bool
  | .Binary .And l r => proves B facts l && proves B facts r
  | .Binary .Or l r => proves B facts l || proves B facts r
  | e => atomOk B facts e

theorem atomOk_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) {facts : List Expr}
    (hf : ∀ f ∈ facts, eval ρ f = some (.bool true)) {e : Expr} {b : Bool}
    (hok : atomOk B facts e = true) (h : eval ρ e = some (.bool b)) : b = true := by
  unfold atomOk at hok
  simp only [Bool.or_eq_true, decide_eq_true_eq] at hok
  rcases hok with (rfl | hm) | hc
  · simp only [eval, Option.some.injEq, Val.bool.injEq] at h; exact h.symm
  · simp only [List.any_eq_true, decide_eq_true_eq] at hm
    obtain ⟨f, hm, rfl⟩ := hm
    rw [hf f hm] at h; simp only [Option.some.injEq, Val.bool.injEq] at h; exact h.symm
  · split at hc
    next op l r =>
      simp only [eval] at h
      simp only [Bool.or_eq_true, Bool.and_eq_true] at hc
      rcases hc with (hlit | hsame) | ⟨hint, hcmp⟩
      · unfold litOk at hlit
        split at hlit
        next a c ha hc' =>
          rw [litVal_eval ha, litVal_eval hc'] at h
          simp only [decide_eq_true_eq] at hlit
          rw [hlit] at h
          simp only [Option.some.injEq, Val.bool.injEq] at h
          exact h.symm
        next => cases hlit
      · unfold sameOk at hsame
        simp only [Bool.and_eq_true, decide_eq_true_eq] at hsame
        obtain ⟨rfl, hop⟩ := hsame
        exact sameOk_sound hop h
      · obtain ⟨x, y, hx, hy, hxy⟩ := intCmp_sound hint h
        exact cmpOk_sound hB hcmp hx hy hxy
    next => cases hc

theorem binop_logic {op : BinaryOp} (hop : op = .And ∨ op = .Or) {a b : Option Val} {c : Bool}
    (h : binop op a b = some (.bool c)) :
    ∃ x y, a = some (.bool x) ∧ b = some (.bool y) ∧ c = (if op = .And then x && y else x || y) := by
  match a, b with
  | some (.bool x), some (.bool y) =>
    rcases hop with rfl | rfl <;> simp only [binop, boolOp, Option.some.injEq, Val.bool.injEq] at h
      <;> exact ⟨x, y, rfl, rfl, by simp [h]⟩
  | some (.int x), some (.int y) => rcases hop with rfl | rfl <;> simp [binop, intOp] at h
  | some (.text x), some (.text y) => rcases hop with rfl | rfl <;> simp [binop, otherOp] at h
  | some (.enum x), some (.enum y) => rcases hop with rfl | rfl <;> simp [binop, otherOp] at h
  | none, _ => simp [binop] at h
  | some (.int _), none | some (.bool _), none | some (.text _), none
  | some (.enum _), none => simp [binop] at h
  | some (.int _), some (.bool _) | some (.int _), some (.text _)
  | some (.int _), some (.enum _) | some (.bool _), some (.int _)
  | some (.bool _), some (.text _) | some (.bool _), some (.enum _)
  | some (.text _), some (.int _) | some (.text _), some (.bool _)
  | some (.text _), some (.enum _) | some (.enum _), some (.int _)
  | some (.enum _), some (.bool _) | some (.enum _), some (.text _) => simp [binop] at h

theorem proves_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) {facts : List Expr}
    (hf : ∀ f ∈ facts, eval ρ f = some (.bool true)) :
    ∀ (e : Expr) (b : Bool), proves B facts e = true → eval ρ e = some (.bool b) → b = true := by
  intro e
  induction e using Qed.Expressions.Expr.rec (motive_2 := fun _ => True) with
  | nil => trivial
  | cons _ _ _ _ => trivial
  | Binary op l r ihl ihr =>
    intro b hp h
    cases op with
    | And =>
      simp only [proves, Bool.and_eq_true] at hp
      simp only [eval] at h
      obtain ⟨x, y, hx, hy, rfl⟩ := binop_logic (Or.inl rfl) h
      simp [ihl x hp.1 hx, ihr y hp.2 hy]
    | Or =>
      simp only [proves, Bool.or_eq_true] at hp
      simp only [eval] at h
      obtain ⟨x, y, hx, hy, rfl⟩ := binop_logic (Or.inr rfl) h
      rcases hp with hp | hp
      · simp [ihl x hp hx]
      · simp [ihr y hp hy]
    | Add | Sub | Mul | Lt | Le | Gt | Ge | Eq | Ne =>
      simp only [proves] at hp; exact atomOk_sound hB hf hp h
  | BoolLit _ | IntLit _ | DecimalLit _ | StringLit _ | EnumLit _ | AttrRef _ | ParamRef _
  | Before _ | DerivedRef _ | Invoke _ _ _ | Repeat _ _ _ _ _ _ _ _ | Accumulate _ _ _ _ | Count _ | Sum _ | Extreme _ _ _ | Member _ _ _ | Linked _ | LinkedFrom _ _ _ | LinkedCount _ | LinkedEach _ _ _ _ _ | LinkedSum _ _ _ _ | Presence _ _ _
  | ElementsOf _ _ _ _ _ _ _ | Parts _ _ _ _ _ _ | Reachable _ _ _ _ _ _ _ | TextTest _ _ _
  | Distinct _ _ _ _ _ _ _ | Concat _ _ _ _ | Slice _ _ _ _ _ _ | Lowercase _ _ | Spell _ _ _ _ _ _
  | EndOf _ _ | AllDistinct _ =>
    intro b hp h; simp only [proves] at hp; exact atomOk_sound hB hf hp h
  | Unary _ _ _ | Length _ _ | PowerOfTwo _ _ | Contains _ _ _ _ | Exists _ _ _ _
  | ForAll _ _ _ _ | Choice _ _ _ _ _ _ =>
    intro b hp h; simp only [proves] at hp; exact atomOk_sound hB hf hp h

/-! ## Specification -/

/-- Each transition's postcondition, with its class. -/
def classPosts (m : Model) : List (Class × Transition × Expr) :=
  (classTransitions m).filterMap fun p => p.2.afterwards.map (p.1, p.2, ·)

/-- What a postcondition sees: the transition's context, and the values
before the event. -/
def postCtx (m : Model) (p : Class × Transition) : Ctx := { transitionCtx m p with post := true }

def Spec (m : Model) : Prop :=
  ∀ q ∈ classPosts m,
    HasType (postCtx m (q.1, q.2.1)) q.2.2 boolT
    ∧ ∀ ρ, Fits (ctxBounds (transitionCtx m (q.1, q.2.1))) ρ → GuardHolds ρ q.2.1.guard →
      ∀ b, eval (after ρ q.2.1) q.2.2 = some (.bool b) → b = true

/-! ## Checks -/

def facts : Option Expr → List Expr
  | some g => Exclusive.conjuncts g
  | none => []

theorem facts_sound {ρ : Env} {g : Option Expr} (hg : GuardHolds ρ g) :
    ∀ f ∈ facts g, eval ρ f = some (.bool true) := by
  cases g with
  | none => intro f hf; simp [facts] at hf
  | some g => exact Exclusive.conjuncts_true g hg

def postCheck (m : Model) (q : Class × Transition × Expr) : Option Diagnostic :=
  let t := q.2.1
  if infer (postCtx m (q.1, t)) q.2.2 = some boolT then
    match wp t q.2.2 with
    | none => some (err t.id ModelRule.PUnsupported
        "the postcondition reads an attribute that an operation's result sets, a list the transition changes more than once, or a list through \"there is\" or \"for each\": the gate cannot prove it"
        "state the postcondition on the other attributes, or remove it")
    | some e =>
      if proves (refineOpt (ctxBounds (transitionCtx m (q.1, t))) t.guard) (facts t.guard) e then none
      else some (err t.id ModelRule.PUnproved
        "the gate cannot prove the postcondition from the condition, the effects and the ranges"
        "check the effects against it, or add to the condition (\"if …\") what it needs; the gate proves sums and differences over the ranges")
  else some (err t.id ModelRule.PType
    "the postcondition is not a true/false condition on the attributes, the event's parameters and the values before the event"
    "write a condition such as \"afterwards the delivered is at most 5000\"")

def check (m : Model) : List Diagnostic := report (classPosts m) (postCheck m)

theorem sound (m : Model) (h : check m = []) : Spec m := by
  intro q hq
  have hc := report_sound h q hq
  unfold postCheck at hc
  simp only at hc
  split at hc
  next hty =>
    refine ⟨infer_sound _ _ _ hty, ?_⟩
    intro ρ hB hg b hb
    split at hc
    · cases hc
    next e he =>
      split at hc
      next hp =>
        have hb' := wp_sound ρ q.2.1 q.2.2 e he _ hb
        exact proves_sound (refineOpt_sound hB hg) (facts_sound hg) e b hp hb'
      · cases hc
  · cases hc

end Qed.Post
