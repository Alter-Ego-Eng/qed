/-
Range rules: integer ranges (`from 0 to 1200`) are well formed, initial values
fit their attributes, every `set ... to ...` keeps a ranged attribute within
its range, and no intermediate result leaves 32-bit integers.

The meaning of expressions is the evaluator `eval`. The checker computes an
interval for each integer expression (`bound`) from the declared ranges of
attributes and event parameters, narrowed by the facts that the transition's
`if` condition establishes (`refine`). `bound_sound` proves that every value
the expression can take in a state that respects the ranges lies in the
interval, and `refine_sound` that a true condition makes its facts hold. So
the range of a ranged attribute is a proved invariant of every transition:
values that start in range (initial values, checked) stay in range.
-/
import Qed.Report
import Qed.Model
import Qed.Gate.Expressions

namespace Qed.Ranges
open Qed Qed.IR Qed.Expressions

/-! ## Intervals -/

structure Iv where
  lo : Int
  hi : Int
  deriving DecidableEq, Repr

def Iv.has (i : Iv) (v : Int) : Prop := i.lo ≤ v ∧ v ≤ i.hi

/-- `i` lies within `j`. -/
def Iv.within (i j : Iv) : Prop := j.lo ≤ i.lo ∧ i.hi ≤ j.hi

instance (i j : Iv) : Decidable (i.within j) := by unfold Iv.within; infer_instance

def ofRange (r : Range) : Iv := ⟨r.min, r.max⟩

/-- 32-bit two's complement integers: the width of intermediate results. -/
def int32 : Iv := ⟨-2147483648, 2147483647⟩

def addIv (i j : Iv) : Iv := ⟨i.lo + j.lo, i.hi + j.hi⟩
def subIv (i j : Iv) : Iv := ⟨i.lo - j.hi, i.hi - j.lo⟩
def negIv (i : Iv) : Iv := ⟨-i.hi, -i.lo⟩
def mulIv (i j : Iv) : Iv :=
  ⟨min (min (i.lo * j.lo) (i.lo * j.hi)) (min (i.hi * j.lo) (i.hi * j.hi)),
   max (max (i.lo * j.lo) (i.lo * j.hi)) (max (i.hi * j.lo) (i.hi * j.hi))⟩

theorem mul_side (a b x y : Int) (h1 : a ≤ x) (h2 : x ≤ b) :
    min (a * y) (b * y) ≤ x * y ∧ x * y ≤ max (a * y) (b * y) := by
  rcases Int.le_total 0 y with hy | hy
  · have p1 := Int.mul_le_mul_of_nonneg_right h1 hy
    have p2 := Int.mul_le_mul_of_nonneg_right h2 hy
    generalize a * y = p at *
    generalize b * y = q at *
    generalize x * y = r at *
    omega
  · have p1 := Int.mul_le_mul_of_nonpos_right h1 hy
    have p2 := Int.mul_le_mul_of_nonpos_right h2 hy
    generalize a * y = p at *
    generalize b * y = q at *
    generalize x * y = r at *
    omega

theorem mulIv_sound {i j : Iv} {x y : Int} (hx : i.has x) (hy : j.has y) :
    (mulIv i j).has (x * y) := by
  obtain ⟨hx1, hx2⟩ := hx
  obtain ⟨hy1, hy2⟩ := hy
  have A := mul_side i.lo i.hi x y hx1 hx2
  have B := mul_side j.lo j.hi y i.lo hy1 hy2
  have C := mul_side j.lo j.hi y i.hi hy1 hy2
  rw [Int.mul_comm j.lo i.lo, Int.mul_comm j.hi i.lo, Int.mul_comm y i.lo] at B
  rw [Int.mul_comm j.lo i.hi, Int.mul_comm j.hi i.hi, Int.mul_comm y i.hi] at C
  unfold mulIv Iv.has
  simp only
  generalize i.lo * y = p at *
  generalize i.hi * y = q at *
  generalize x * y = r at *
  generalize i.lo * j.lo = s1 at *
  generalize i.lo * j.hi = s2 at *
  generalize i.hi * j.lo = s3 at *
  generalize i.hi * j.hi = s4 at *
  omega

/-! ## Values and evaluation (semantics) -/

inductive Val where
  | int (v : Int)
  | bool (b : Bool)
  | text (s : String)
  | enum (l : Id)
  deriving DecidableEq

/-- A state: the values of attributes, and of the event's parameters. -/
structure Env where
  attr : Id → Option Val
  param : String → Option Val

def intOp (op : BinaryOp) (x y : Int) : Option Val :=
  match op with
  | .Add => some (.int (x + y))
  | .Sub => some (.int (x - y))
  | .Mul => some (.int (x * y))
  | .Lt => some (.bool (decide (x < y)))
  | .Le => some (.bool (decide (x ≤ y)))
  | .Gt => some (.bool (decide (x > y)))
  | .Ge => some (.bool (decide (x ≥ y)))
  | .Eq => some (.bool (decide (x = y)))
  | .Ne => some (.bool (decide (x ≠ y)))
  | .And | .Or => none

def boolOp (op : BinaryOp) (x y : Bool) : Option Val :=
  match op with
  | .And => some (.bool (x && y))
  | .Or => some (.bool (x || y))
  | .Eq => some (.bool (decide (x = y)))
  | .Ne => some (.bool (decide (x ≠ y)))
  | _ => none

def otherOp (op : BinaryOp) (x y : Val) : Option Val :=
  match op with
  | .Eq => some (.bool (decide (x = y)))
  | .Ne => some (.bool (decide (x ≠ y)))
  | _ => none

def binop (op : BinaryOp) : Option Val → Option Val → Option Val
  | some (.int x), some (.int y) => intOp op x y
  | some (.bool x), some (.bool y) => boolOp op x y
  | some (.text x), some (.text y) => otherOp op (.text x) (.text y)
  | some (.enum x), some (.enum y) => otherOp op (.enum x) (.enum y)
  | _, _ => none

/-- Integer, boolean, text and enumeration expressions. Decimals are not
evaluated here: ranges are integer ranges. -/
def eval (ρ : Env) : Expr → Option Val
  | .IntLit v => some (.int v)
  | .BoolLit b => some (.bool b)
  | .StringLit s => some (.text s)
  | .EnumLit l => some (.enum l)
  | .DecimalLit _ => none
  | .AttrRef a => ρ.attr a
  | .ParamRef p => ρ.param p
  | .Unary .Neg e =>
    match eval ρ e with
    | some (.int v) => some (.int (-v))
    | _ => none
  | .Unary .Not e =>
    match eval ρ e with
    | some (.bool b) => some (.bool (!b))
    | _ => none
  | .Binary op l r => binop op (eval ρ l) (eval ρ r)

theorem binop_int {op : BinaryOp} {a b : Option Val} {v : Int}
    (h : binop op a b = some (.int v)) :
    ∃ x y, a = some (.int x) ∧ b = some (.int y) ∧ intOp op x y = some (.int v) := by
  match a, b with
  | some (.int x), some (.int y) => exact ⟨x, y, rfl, rfl, h⟩
  | some (.bool x), some (.bool y) => cases op <;> simp [binop, boolOp] at h
  | some (.text x), some (.text y) => cases op <;> simp [binop, otherOp] at h
  | some (.enum x), some (.enum y) => cases op <;> simp [binop, otherOp] at h
  | none, _ => simp [binop] at h
  | some (.int _), none | some (.bool _), none | some (.text _), none
  | some (.enum _), none => simp [binop] at h
  | some (.int _), some (.bool _) | some (.int _), some (.text _)
  | some (.int _), some (.enum _) | some (.bool _), some (.int _)
  | some (.bool _), some (.text _) | some (.bool _), some (.enum _)
  | some (.text _), some (.int _) | some (.text _), some (.bool _)
  | some (.text _), some (.enum _) | some (.enum _), some (.int _)
  | some (.enum _), some (.bool _) | some (.enum _), some (.text _) => simp [binop] at h

theorem binop_intR {op : BinaryOp} {a : Option Val} {k : Int} {t : Val}
    (h : binop op a (some (.int k)) = some t) :
    ∃ x, a = some (.int x) ∧ intOp op x k = some t := by
  match a with
  | some (.int x) => exact ⟨x, rfl, h⟩
  | none | some (.bool _) | some (.text _) | some (.enum _) => simp [binop] at h

theorem binop_intL {op : BinaryOp} {b : Option Val} {k : Int} {t : Val}
    (h : binop op (some (.int k)) b = some t) :
    ∃ y, b = some (.int y) ∧ intOp op k y = some t := by
  match b with
  | some (.int y) => exact ⟨y, rfl, h⟩
  | none | some (.bool _) | some (.text _) | some (.enum _) => simp [binop] at h

theorem binop_and {a b : Option Val} (h : binop .And a b = some (.bool true)) :
    a = some (.bool true) ∧ b = some (.bool true) := by
  match a, b with
  | some (.bool x), some (.bool y) =>
    cases x <;> cases y <;> simp [binop, boolOp] at h ⊢
  | some (.int x), some (.int y) => simp [binop, intOp] at h
  | some (.text x), some (.text y) => simp [binop, otherOp] at h
  | some (.enum x), some (.enum y) => simp [binop, otherOp] at h
  | none, _ => simp [binop] at h
  | some (.int _), none | some (.bool _), none | some (.text _), none
  | some (.enum _), none => simp [binop] at h
  | some (.int _), some (.bool _) | some (.int _), some (.text _)
  | some (.int _), some (.enum _) | some (.bool _), some (.int _)
  | some (.bool _), some (.text _) | some (.bool _), some (.enum _)
  | some (.text _), some (.int _) | some (.text _), some (.bool _)
  | some (.text _), some (.enum _) | some (.enum _), some (.int _)
  | some (.enum _), some (.bool _) | some (.enum _), some (.text _) => simp [binop] at h

/-! ## Bounds from declared ranges (checker) -/

/-- The declared (or narrowed) interval of each attribute and parameter. -/
structure Bounds where
  attr : Id → Option Iv
  param : String → Option Iv

/-- A state respects the bounds: every bounded integer lies in its interval. -/
def Fits (B : Bounds) (ρ : Env) : Prop :=
  (∀ a i v, B.attr a = some i → ρ.attr a = some (.int v) → i.has v)
  ∧ (∀ p i v, B.param p = some i → ρ.param p = some (.int v) → i.has v)

def lift2 (f : Iv → Iv → Iv) : Option Iv → Option Iv → Option Iv
  | some i, some j => some (f i j)
  | _, _ => none

def bound (B : Bounds) : Expr → Option Iv
  | .IntLit v => some ⟨v, v⟩
  | .AttrRef a => B.attr a
  | .ParamRef p => B.param p
  | .Unary .Neg e => (bound B e).map negIv
  | .Binary .Add l r => lift2 addIv (bound B l) (bound B r)
  | .Binary .Sub l r => lift2 subIv (bound B l) (bound B r)
  | .Binary .Mul l r => lift2 mulIv (bound B l) (bound B r)
  | _ => none

theorem lift2_some {f : Iv → Iv → Iv} {a b : Option Iv} {i : Iv} (h : lift2 f a b = some i) :
    ∃ x y, a = some x ∧ b = some y ∧ i = f x y := by
  match a, b with
  | some x, some y => simp [lift2] at h; exact ⟨x, y, rfl, rfl, h.symm⟩
  | none, _ => simp [lift2] at h
  | some _, none => simp [lift2] at h

theorem bound_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) :
    ∀ (e : Expr) (i : Iv) (v : Int), bound B e = some i → eval ρ e = some (.int v) → i.has v := by
  intro e
  induction e with
  | IntLit k =>
    intro i v hb he
    simp only [bound, Option.some.injEq] at hb
    simp only [eval, Option.some.injEq, Val.int.injEq] at he
    subst hb; subst he
    exact ⟨Int.le_refl _, Int.le_refl _⟩
  | AttrRef a => intro i v hb he; exact hB.1 a i v hb he
  | ParamRef p => intro i v hb he; exact hB.2 p i v hb he
  | BoolLit _ | DecimalLit _ | StringLit _ | EnumLit _ =>
    intro i v hb _; simp [bound] at hb
  | Unary op e ih =>
    intro i v hb he
    cases op with
    | Not => simp [bound] at hb
    | Neg =>
      simp only [bound, Option.map_eq_some_iff] at hb
      obtain ⟨j, hj, rfl⟩ := hb
      simp only [eval] at he
      split at he
      next w hw =>
        simp only [Option.some.injEq, Val.int.injEq] at he
        subst he
        have := ih j w hj hw
        unfold negIv Iv.has at *; simp only at *
        omega
      next => cases he
  | Binary op l r ihl ihr =>
    intro i v hb he
    simp only [eval] at he
    obtain ⟨x, y, hx, hy, hop⟩ := binop_int he
    cases op with
    | Add =>
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hb
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      have := ihl a x ha hx; have := ihr b y hb' hy
      subst hop; unfold addIv Iv.has at *; simp only at *; omega
    | Sub =>
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hb
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      have := ihl a x ha hx; have := ihr b y hb' hy
      subst hop; unfold subIv Iv.has at *; simp only at *; omega
    | Mul =>
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hb
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      subst hop
      exact mulIv_sound (ihl a x ha hx) (ihr b y hb' hy)
    | Lt | Le | Gt | Ge | Eq | Ne | And | Or => simp [bound] at hb

/-! ## Facts from a condition -/

/-- Narrow an interval by `v op k` (the variable on the left). -/
def narrow (op : BinaryOp) (k : Int) (i : Iv) : Iv :=
  match op with
  | .Lt => ⟨i.lo, min i.hi (k - 1)⟩
  | .Le => ⟨i.lo, min i.hi k⟩
  | .Gt => ⟨max i.lo (k + 1), i.hi⟩
  | .Ge => ⟨max i.lo k, i.hi⟩
  | .Eq => ⟨max i.lo k, min i.hi k⟩
  | _ => i

/-- `k op v` is `v (flip op) k`. -/
def flip : BinaryOp → BinaryOp
  | .Lt => .Gt
  | .Le => .Ge
  | .Gt => .Lt
  | .Ge => .Le
  | op => op

def Comparison (op : BinaryOp) : Prop := op = .Lt ∨ op = .Le ∨ op = .Gt ∨ op = .Ge ∨ op = .Eq

instance (op : BinaryOp) : Decidable (Comparison op) := by unfold Comparison; infer_instance

theorem narrow_sound {op : BinaryOp} {x k : Int} {i : Iv} (hi : i.has x)
    (h : intOp op x k = some (.bool true)) : (narrow op k i).has x := by
  unfold Iv.has at *
  cases op <;> simp [intOp, narrow] at h ⊢ <;> omega

theorem flip_sound {op : BinaryOp} {x k : Int} (h : intOp op k x = some (.bool true)) :
    intOp (flip op) x k = some (.bool true) := by
  cases op <;> simp [intOp, flip] at h ⊢ <;> omega

def setAttr (B : Bounds) (a : Id) (f : Iv → Iv) : Bounds :=
  { B with attr := fun x => if x = a then (B.attr a).map f else B.attr x }

def setParam (B : Bounds) (p : String) (f : Iv → Iv) : Bounds :=
  { B with param := fun x => if x = p then (B.param p).map f else B.param x }

/-- One comparison of a variable with a number. -/
def fact (B : Bounds) (op : BinaryOp) : Expr → Expr → Bounds
  | .AttrRef a, .IntLit k => setAttr B a (narrow op k)
  | .ParamRef p, .IntLit k => setParam B p (narrow op k)
  | .IntLit k, .AttrRef a => setAttr B a (narrow (flip op) k)
  | .IntLit k, .ParamRef p => setParam B p (narrow (flip op) k)
  | _, _ => B

/-- Narrow the bounds by what a true condition establishes: its comparisons of
an attribute or parameter with a number, through `and`. -/
def refine (B : Bounds) : Expr → Bounds
  | .Binary .And l r => refine (refine B l) r
  | .Binary op l r => if Comparison op then fact B op l r else B
  | _ => B

theorem setAttr_sound {B : Bounds} {ρ : Env} {a : Id} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i v, ρ.attr a = some (.int v) → i.has v → (f i).has v) : Fits (setAttr B a f) ρ := by
  refine ⟨?_, hB.2⟩
  intro x i v hx hv
  simp only [setAttr] at hx
  split at hx
  next he =>
    subst he
    simp only [Option.map_eq_some_iff] at hx
    obtain ⟨j, hj, rfl⟩ := hx
    exact hf j v hv (hB.1 x j v hj hv)
  next => exact hB.1 x i v hx hv

theorem setParam_sound {B : Bounds} {ρ : Env} {p : String} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i v, ρ.param p = some (.int v) → i.has v → (f i).has v) :
    Fits (setParam B p f) ρ := by
  refine ⟨hB.1, ?_⟩
  intro x i v hx hv
  simp only [setParam] at hx
  split at hx
  next he =>
    subst he
    simp only [Option.map_eq_some_iff] at hx
    obtain ⟨j, hj, rfl⟩ := hx
    exact hf j v hv (hB.2 x j v hj hv)
  next => exact hB.2 x i v hx hv

theorem fact_sound {B : Bounds} {ρ : Env} {op : BinaryOp} {l r : Expr} (hB : Fits B ρ)
    (h : binop op (eval ρ l) (eval ρ r) = some (.bool true)) : Fits (fact B op l r) ρ := by
  unfold fact
  split
  next a k =>
    obtain ⟨x, hx, ht⟩ := binop_intR (k := k) h
    exact setAttr_sound hB fun i v hv hi => by
      simp only [eval] at hx; rw [hx] at hv; cases hv; exact narrow_sound hi ht
  next p k =>
    obtain ⟨x, hx, ht⟩ := binop_intR (k := k) h
    exact setParam_sound hB fun i v hv hi => by
      simp only [eval] at hx; rw [hx] at hv; cases hv; exact narrow_sound hi ht
  next k a =>
    obtain ⟨y, hy, ht⟩ := binop_intL (k := k) h
    exact setAttr_sound hB fun i v hv hi => by
      simp only [eval] at hy; rw [hy] at hv; cases hv; exact narrow_sound hi (flip_sound ht)
  next k p =>
    obtain ⟨y, hy, ht⟩ := binop_intL (k := k) h
    exact setParam_sound hB fun i v hv hi => by
      simp only [eval] at hy; rw [hy] at hv; cases hv; exact narrow_sound hi (flip_sound ht)
  next => exact hB

theorem refine_sound {ρ : Env} : ∀ (g : Expr) (B : Bounds), Fits B ρ →
    eval ρ g = some (.bool true) → Fits (refine B g) ρ := by
  intro g
  induction g with
  | Binary op l r ihl ihr =>
    intro B hB hg
    cases op with
    | And =>
      simp only [eval] at hg
      obtain ⟨hl, hr⟩ := binop_and hg
      exact ihr _ (ihl B hB hl) hr
    | Add | Sub | Mul | Lt | Le | Gt | Ge | Eq | Ne | Or =>
      simp only [refine]
      split
      · exact fact_sound hB hg
      · exact hB
  | _ => intro B hB _; simp only [refine]; exact hB

/-! ## The bounds of a model -/

def rangeOf (r : Option Range) : Option Iv := r.map ofRange

def attrBounds (attrs : List Attribute) (a : Id) : Option Iv :=
  (attrs.find? (·.id == a)).bind (rangeOf ·.range)

def paramBounds (params : List Parameter) (p : String) : Option Iv :=
  (params.find? (·.name == p)).bind (rangeOf ·.range)

def ctxBounds (Γ : Ctx) : Bounds := ⟨attrBounds Γ.attrs, paramBounds Γ.params⟩

/-- What holds when a transition's effects run: its condition was true. -/
def GuardHolds (ρ : Env) : Option Expr → Prop
  | none => True
  | some g => eval ρ g = some (.bool true)

def refineOpt (B : Bounds) : Option Expr → Bounds
  | none => B
  | some g => refine B g

theorem refineOpt_sound {B : Bounds} {ρ : Env} {g : Option Expr} (hB : Fits B ρ)
    (hg : GuardHolds ρ g) : Fits (refineOpt B g) ρ := by
  cases g with
  | none => exact hB
  | some g => exact refine_sound g B hB hg

/-- The intermediate results of an expression: its arithmetic nodes. -/
def arithTerms : Expr → List Expr
  | .Unary op e => (if op = .Neg then [.Unary op e] else []) ++ arithTerms e
  | .Binary op l r =>
    (if op = .Add ∨ op = .Sub ∨ op = .Mul then [.Binary op l r] else [])
      ++ arithTerms l ++ arithTerms r
  | _ => []

/-- An expression that runs: a rule, a condition or a value set by an effect,
with the bounds of its context and the condition that holds when it runs. -/
structure Site where
  element : Id
  bounds : Bounds
  guard : Option Expr
  expr : Expr

def sites (m : Model) : List Site :=
  (classInvariants m).map (fun p => ⟨p.2.id, ctxBounds (classCtx m p.1 []), none, p.2.expr⟩)
  ++ (classTransitions m).filterMap (fun p =>
      p.2.guard.map fun g => ⟨p.2.id, ctxBounds (transitionCtx m p), none, g⟩)
  ++ (classAssignments m).map (fun q =>
      ⟨q.2.1.id, ctxBounds (transitionCtx m (q.1, q.2.1)), q.2.1.guard, q.2.2.value⟩)

def eventParams (m : Model) : List (Transition × Parameter) :=
  (classTransitions m).flatMap fun p => p.2.event.params.toList.map (p.2, ·)

/-- The context of an initial value: no attributes or parameters. -/
def literalCtx (m : Model) : Ctx := { attrs := [], params := [], literals := literals m }

def IsLiteral : Expr → Prop
  | .BoolLit _ | .IntLit _ | .DecimalLit _ | .StringLit _ | .EnumLit _ => True
  | _ => False

instance (e : Expr) : Decidable (IsLiteral e) := by
  cases e <;> unfold IsLiteral <;> infer_instance

/-- An integer literal lies in the range; other literals have no range. -/
def LiteralIn (r : Range) : Expr → Prop
  | .IntLit v => (ofRange r).has v
  | _ => True

instance (r : Range) (e : Expr) : Decidable (LiteralIn r e) := by
  cases e <;> unfold LiteralIn <;> (try unfold Iv.has) <;> infer_instance

def targetRange (Γ : Ctx) (a : Id) : Option Range :=
  (Γ.attrs.find? (·.id == a)).bind (·.range)

/-! ## Specification -/

def WellFormed (t : TypeRef) (r : Range) : Prop := t = intT ∧ r.min ≤ r.max

instance (t : TypeRef) (r : Range) : Decidable (WellFormed t r) := by
  unfold WellFormed; infer_instance

def Spec (m : Model) : Prop :=
  -- Ranges are on integers and not empty.
  (∀ a ∈ allAttrs m, ∀ r, a.range = some r → WellFormed a.type r)
  ∧ (∀ q ∈ eventParams m, ∀ r, q.2.range = some r → WellFormed q.2.type r)
  -- Initial values are literals of the attribute's type, within its range.
  ∧ (∀ a ∈ allAttrs m, ∀ e, a.initial = some e →
      IsLiteral e ∧ a.multiplicity.upper = some 1
      ∧ (∃ σ, HasType (literalCtx m) e σ ∧ Assignable a.type σ)
      ∧ ∀ r, a.range = some r → LiteralIn r e)
  -- Effects keep ranged attributes within their ranges.
  ∧ (∀ q ∈ classAssignments m, ∀ r,
      targetRange (transitionCtx m (q.1, q.2.1)) q.2.2.target = some r →
      ∀ ρ, Fits (ctxBounds (transitionCtx m (q.1, q.2.1))) ρ → GuardHolds ρ q.2.1.guard →
      ∀ v, eval ρ q.2.2.value = some (.int v) → (ofRange r).has v)
  -- Intermediate results of bounded calculations fit 32-bit integers.
  ∧ (∀ s ∈ sites m, ∀ n ∈ arithTerms s.expr, ∀ i, bound (refineOpt s.bounds s.guard) n = some i →
      ∀ ρ, Fits s.bounds ρ → GuardHolds ρ s.guard →
      ∀ v, eval ρ n = some (.int v) → int32.has v)

/-! ## Checks -/

/-- A number as the model writes it: `negative 40`. -/
def num (v : Int) : String := if v < 0 then s!"negative {-v}" else toString v

def rangeText (r : Range) : String := s!"from {num r.min} to {num r.max}"

def wellFormedCheck (element what : String) (t : TypeRef) (r : Range) : Option Diagnostic :=
  if WellFormed t r then none
  else if t = intT then
    some (err element "R.RangeEmpty" s!"the range of {what} ({rangeText r}) is empty"
      "write the smaller bound first")
  else
    some (err element "R.RangeType" s!"{what} has a range but is not an integer"
      "only integers have ranges: remove it, or make the type integer")

def rangeOk (a : Attribute) : Option Diagnostic :=
  match a.range with
  | none => none
  | some r => wellFormedCheck a.id s!"the {words a.name}" a.type r

def paramRangeOk (q : Transition × Parameter) : Option Diagnostic :=
  match q.2.range with
  | none => none
  | some r => wellFormedCheck q.1.id s!"the parameter {words q.2.name}" q.2.type r

def initialCheck (m : Model) (a : Attribute) (e : Expr) : Option Diagnostic :=
  let what := s!"the {words a.name}"
  if ¬ IsLiteral e then
    some (err a.id "R.InitialType" s!"the initial value of {what} is not a literal"
      "write a number, text in quotes, true, false or an enumeration value")
  else if a.multiplicity.upper ≠ some 1 then
    some (err a.id "R.InitialType" s!"{what} holds several values and cannot have an initial value"
      "remove \"initially ...\"")
  else
    match infer (literalCtx m) e with
    | none => some (err a.id "R.InitialType" s!"the initial value of {what} is not a known value"
        "use a value of the attribute's type")
    | some σ =>
      if ¬ Assignable a.type σ then
        some (err a.id "R.InitialType" s!"the initial value of {what} has type {typeName σ}, not {typeName a.type}"
          s!"use a value of type {typeName a.type}")
      else
        match a.range with
        | none => none
        | some r =>
          if LiteralIn r e then none
          else some (err a.id "R.InitialRange" s!"the initial value of {what} is outside its range ({rangeText r})"
            "choose an initial value within the range")

def initialOk (m : Model) (a : Attribute) : Option Diagnostic :=
  match a.initial with
  | none => none
  | some e => initialCheck m a e

def effectCheck (Γ : Ctx) (t : Transition) (a : Assignment) (r : Range) : Option Diagnostic :=
  let what := s!"the {words (lastSegment a.target)}"
  match bound (refineOpt (ctxBounds Γ) t.guard) a.value with
  | none => some (err t.id "R.EffectRange"
      s!"cannot show that {what} stays within its range ({rangeText r}): the value uses a number without a range"
      "give a range to every integer attribute and parameter the value uses")
  | some i =>
    if i.within (ofRange r) then none
    else some (err t.id "R.EffectRange"
      s!"{what} may become anything from {num i.lo} to {num i.hi}, outside its range ({rangeText r})"
      "add a condition such as \"if the ... is less than ...\", or narrow the range of a parameter")

def effectOk (m : Model) (q : Class × Transition × Assignment) : Option Diagnostic :=
  let Γ := transitionCtx m (q.1, q.2.1)
  match targetRange Γ q.2.2.target with
  | none => none
  | some r => effectCheck Γ q.2.1 q.2.2 r

def fitsInt32 (B : Bounds) (n : Expr) : Bool :=
  match bound B n with
  | some i => decide (i.within int32)
  | none => true

def overflowOk (s : Site) : Option Diagnostic :=
  let B := refineOpt s.bounds s.guard
  match (arithTerms s.expr).find? (fun n => !fitsInt32 B n) with
  | none => none
  | some n =>
    let i := (bound B n).getD ⟨0, 0⟩
    some (err s.element "R.Overflow"
      s!"a calculation may reach {num i.lo} to {num i.hi}, beyond 32-bit integers (from negative 2147483648 to 2147483647)"
      "narrow the ranges of the values it uses, or split the calculation")

def check (m : Model) : List Diagnostic :=
  report (allAttrs m) rangeOk
  ++ report (eventParams m) paramRangeOk
  ++ report (allAttrs m) (initialOk m)
  ++ report (classAssignments m) (effectOk m)
  ++ report (sites m) overflowOk

/-! ## Soundness -/

theorem wellFormedCheck_sound {e w : String} {t : TypeRef} {r : Range}
    (h : wellFormedCheck e w t r = none) : WellFormed t r := by
  unfold wellFormedCheck at h
  split at h
  · assumption
  · split at h <;> cases h

theorem initialCheck_sound {m : Model} {a : Attribute} {e : Expr} (h : initialCheck m a e = none) :
    IsLiteral e ∧ a.multiplicity.upper = some 1
      ∧ (∃ σ, HasType (literalCtx m) e σ ∧ Assignable a.type σ)
      ∧ ∀ r, a.range = some r → LiteralIn r e := by
  unfold initialCheck at h
  simp only at h
  split at h
  · cases h
  next hl =>
    split at h
    · cases h
    next hm =>
      split at h
      · cases h
      next σ hσ =>
        split at h
        · cases h
        next ha =>
          refine ⟨Decidable.of_not_not hl, Decidable.of_not_not hm,
            ⟨σ, infer_sound _ _ _ hσ, Decidable.of_not_not ha⟩, ?_⟩
          intro r hr
          rw [hr] at h
          simp only at h
          split at h
          · assumption
          · cases h

theorem effectCheck_sound {Γ : Ctx} {t : Transition} {a : Assignment} {r : Range}
    (h : effectCheck Γ t a r = none) :
    ∀ ρ, Fits (ctxBounds Γ) ρ → GuardHolds ρ t.guard →
      ∀ v, eval ρ a.value = some (.int v) → (ofRange r).has v := by
  intro ρ hB hg v hv
  unfold effectCheck at h
  simp only at h
  split at h
  · cases h
  next i hi =>
    split at h
    next hw =>
      have := bound_sound (refineOpt_sound hB hg) a.value i v hi hv
      unfold Iv.within at hw; unfold Iv.has at *
      omega
    · cases h

theorem overflowOk_sound {s : Site} (h : overflowOk s = none) :
    ∀ n ∈ arithTerms s.expr, ∀ i, bound (refineOpt s.bounds s.guard) n = some i →
      ∀ ρ, Fits s.bounds ρ → GuardHolds ρ s.guard →
      ∀ v, eval ρ n = some (.int v) → int32.has v := by
  intro n hn i hi ρ hB hg v hv
  unfold overflowOk at h
  simp only at h
  split at h
  next hf =>
    have hn' := List.find?_eq_none.mp hf n hn
    simp only [fitsInt32, hi, Bool.not_eq_eq_eq_not, Bool.not_true, decide_eq_false_iff_not,
      Decidable.not_not] at hn'
    have := bound_sound (refineOpt_sound hB hg) n i v hi hv
    unfold Iv.within at hn'; unfold Iv.has at *
    omega
  · cases h

theorem sound (m : Model) (h : check m = []) : Spec m := by
  unfold check at h
  have h5 := append_eq_nil_right h
  have h4 := append_eq_nil_right (append_eq_nil_left h)
  have h3 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left h))
  have h2 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h)))
  have h1 := append_eq_nil_left (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h)))
  refine ⟨?_, ?_, ?_, ?_, fun s hs => overflowOk_sound (report_sound h5 s hs)⟩
  · intro a ha r hr
    have := report_sound h1 a ha
    unfold rangeOk at this; rw [hr] at this
    exact wellFormedCheck_sound this
  · intro q hq r hr
    have := report_sound h2 q hq
    unfold paramRangeOk at this; rw [hr] at this
    exact wellFormedCheck_sound this
  · intro a ha e he
    have := report_sound h3 a ha
    unfold initialOk at this; rw [he] at this
    exact initialCheck_sound this
  · intro q hq r hr
    have := report_sound h4 q hq
    unfold effectOk at this; simp only at this; rw [hr] at this
    exact effectCheck_sound this

end Qed.Ranges
