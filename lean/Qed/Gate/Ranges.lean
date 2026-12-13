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
open Qed.Diagnostics (ModelRule)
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

/-- A state: the values of attributes, of the event's parameters, and the
elements of list attributes. -/
structure Env where
  attr : Id → Option Val
  param : String → Option Val
  list : Id → Option (List Val)
  /-- The values of attributes before the event (`the X before the event`,
  in a postcondition). -/
  pre : Id → Option Val := fun _ => none

/-- The state seen by a quantifier's condition: the element named like a
parameter. -/
def Env.bind (ρ : Env) (v : String) (x : Val) : Env :=
  { ρ with param := fun p => if p = v then some x else ρ.param p }

/-- The largest (smallest) of `m` and integers, by `max` (`min`). -/
def extFrom (largest : Bool) : Int → List Val → Option Int
  | m, [] => some m
  | m, .int v :: xs => extFrom largest (if largest then max m v else min m v) xs
  | _, _ :: _ => none

/-- `the largest (smallest) of a list`: of its elements, `empty` when it has
none. -/
def extremeVals (largest : Bool) (empty : Int) : List Val → Option Int
  | [] => some empty
  | .int v :: xs => extFrom largest v xs
  | _ :: _ => none

/-- The sum of a list of integers; undefined if an element is not an integer. -/
def sumVals : List Val → Option Int
  | [] => some 0
  | .int v :: xs => (sumVals xs).map (v + ·)
  | _ :: _ => none

/-- Whether `part` occurs in `text`. -/
def textContains (text part : String) : Bool :=
  part.isEmpty || (text.splitOn part).length > 1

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

/-- Whether a text has a shape (`QedRules`, shared with generated rules). -/
def textShape : TextShape → String → Bool
  | .CapitalFirst, s => QedRules.capitalFirst s
  | .LowercaseFirst, s => QedRules.lowercaseFirst s
  | .LettersAndDigits, s => QedRules.lettersAndDigits s

/-- Integer, boolean, text and enumeration expressions. Decimals are not
evaluated here: ranges are integer ranges. -/
def eval : Env → Expr → Option Val
  | _, .IntLit v => some (.int v)
  | _, .BoolLit b => some (.bool b)
  | _, .StringLit s => some (.text s)
  | _, .EnumLit l => some (.enum l)
  | _, .DecimalLit _ => none
  | _, .DerivedRef _ => none
  -- The gate's semantics speaks of one object: another one's values are
  -- unknown to it (navigation, step 28a, is typed, not evaluated).
  | _, .Member _ _ => none
  -- An optional value is given when it has a value; a new object's optional
  -- value without an initial value is absent.
  | ρ, .Presence v p => some (.bool ((eval ρ v).isSome == p))
  -- Another object's list: unknown here, like its values.
  | _, .ElementsOf _ _ _ _ _ => none
  -- Lists of objects are not in the gate's environment.
  | _, .Reachable _ _ _ _ _ => none
  | _, .Distinct _ _ _ _ _ => none
  | ρ, .TextTest t sh =>
    match eval ρ t with
    | some (.text s) => some (.bool (textShape sh s))
    | _ => none
  | ρ, .AttrRef a => ρ.attr a
  | ρ, .ParamRef p => ρ.param p
  | ρ, .Before a => ρ.pre a
  | ρ, .Unary .Neg e =>
    match eval ρ e with
    | some (.int v) => some (.int (-v))
    | _ => none
  | ρ, .Unary .Not e =>
    match eval ρ e with
    | some (.bool b) => some (.bool (!b))
    | _ => none
  | ρ, .Binary op l r => binop op (eval ρ l) (eval ρ r)
  | ρ, .Count a => (ρ.list a).map fun xs => .int xs.length
  | ρ, .Sum a => (ρ.list a).bind fun xs => (sumVals xs).map .int
  | ρ, .Extreme a w k =>
    (ρ.list a).bind fun xs => (extremeVals (w == .Largest) k xs).map .int
  | ρ, .Length e =>
    match eval ρ e with
    | some (.text s) => some (.int s.length)
    | _ => none
  | ρ, .Contains t p =>
    match eval ρ t, eval ρ p with
    | some (.text a), some (.text b) => some (.bool (textContains a b))
    | _, _ => none
  | ρ, .Exists v a b =>
    (ρ.list a).map fun xs => .bool (xs.any fun x => eval (ρ.bind v x) b == some (.bool true))
  | ρ, .ForAll v a b =>
    (ρ.list a).map fun xs => .bool (xs.all fun x => eval (ρ.bind v x) b == some (.bool true))
  | ρ, .Choice c a b =>
    match eval ρ c with
    | some (.bool true) => eval ρ a
    | some (.bool false) => eval ρ b
    | _ => none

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

/-- The declared (or narrowed) interval of each attribute and parameter, of
the number of elements and the elements of each list, and of the length of
each text. -/
structure Bounds where
  attr : Id → Option Iv
  param : String → Option Iv
  count : Id → Option Iv
  elem : Id → Option Iv
  len : Id → Option Iv
  plen : String → Option Iv
  /-- Intervals of whole expressions that a condition bounds: `the delivered
  plus the remaining is at most 5000` bounds that sum, which the intervals of
  its terms alone do not. -/
  exprs : List (Expr × Iv)

/-- A state respects the bounds: every bounded integer lies in its interval,
every bounded list and text has a size within its interval, and the integer
elements of a list lie in their interval. -/
structure Fits (B : Bounds) (ρ : Env) : Prop where
  attr : ∀ a i v, B.attr a = some i → ρ.attr a = some (.int v) → i.has v
  param : ∀ p i v, B.param p = some i → ρ.param p = some (.int v) → i.has v
  count : ∀ a i xs, B.count a = some i → ρ.list a = some xs → i.has xs.length
  elem : ∀ a i xs, B.elem a = some i → ρ.list a = some xs → ∀ v, .int v ∈ xs → i.has v
  len : ∀ a i s, B.len a = some i → ρ.attr a = some (.text s) → i.has s.length
  plen : ∀ p i s, B.plen p = some i → ρ.param p = some (.text s) → i.has s.length
  exprs : ∀ e i v, (e, i) ∈ B.exprs → eval ρ e = some (.int v) → i.has v

def lift2 (f : Iv → Iv → Iv) : Option Iv → Option Iv → Option Iv
  | some i, some j => some (f i j)
  | _, _ => none

/-- The sum of `k` elements each in `e`, for `k` in `c` (never negative):
between `k` times the smallest and `k` times the largest element. -/
def sumIv (c e : Iv) : Iv := ⟨(mulIv c ⟨e.lo, e.lo⟩).lo, (mulIv c ⟨e.hi, e.hi⟩).hi⟩

/-- The length of a text: of a text attribute or parameter with a stated
length, or of a literal. -/
def lengthBound (B : Bounds) : Expr → Option Iv
  | .AttrRef a => B.len a
  | .ParamRef p => B.plen p
  | .StringLit s => some ⟨s.length, s.length⟩
  | _ => none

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

def setCount (B : Bounds) (a : Id) (f : Iv → Iv) : Bounds :=
  { B with count := fun x => if x = a then (B.count a).map f else B.count x }

theorem setAttr_sound {B : Bounds} {ρ : Env} {a : Id} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i v, ρ.attr a = some (.int v) → i.has v → (f i).has v) : Fits (setAttr B a f) ρ := by
  refine ⟨?_, hB.param, hB.count, hB.elem, hB.len, hB.plen, hB.exprs⟩
  intro x i v hx hv
  simp only [setAttr] at hx
  split at hx
  next he =>
    subst he
    simp only [Option.map_eq_some_iff] at hx
    obtain ⟨j, hj, rfl⟩ := hx
    exact hf j v hv (hB.attr x j v hj hv)
  next => exact hB.attr x i v hx hv

theorem setParam_sound {B : Bounds} {ρ : Env} {p : String} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i v, ρ.param p = some (.int v) → i.has v → (f i).has v) :
    Fits (setParam B p f) ρ := by
  refine ⟨hB.attr, ?_, hB.count, hB.elem, hB.len, hB.plen, hB.exprs⟩
  intro x i v hx hv
  simp only [setParam] at hx
  split at hx
  next he =>
    subst he
    simp only [Option.map_eq_some_iff] at hx
    obtain ⟨j, hj, rfl⟩ := hx
    exact hf j v hv (hB.param x j v hj hv)
  next => exact hB.param x i v hx hv

theorem setCount_sound {B : Bounds} {ρ : Env} {a : Id} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i xs, ρ.list a = some xs → i.has xs.length → (f i).has xs.length) :
    Fits (setCount B a f) ρ := by
  refine ⟨hB.attr, hB.param, ?_, hB.elem, hB.len, hB.plen, hB.exprs⟩
  intro x i xs hx hxs
  simp only [setCount] at hx
  split at hx
  next he =>
    subst he
    simp only [Option.map_eq_some_iff] at hx
    obtain ⟨j, hj, rfl⟩ := hx
    exact hf j xs hxs (hB.count x j xs hj hxs)
  next => exact hB.count x i xs hx hxs

/-- `v op k` is false exactly when `v (negOp op) k` is true. -/
def negOp : BinaryOp → Option BinaryOp
  | .Lt => some .Ge
  | .Le => some .Gt
  | .Gt => some .Le
  | .Ge => some .Lt
  | _ => none

theorem negOp_sound {op n : BinaryOp} (hn : negOp op = some n) {a b : Option Val}
    (h : binop op a b = some (.bool false)) : binop n a b = some (.bool true) := by
  match a, b with
  | some (.int x), some (.int y) =>
    cases op <;> cases hn <;> simp only [binop, intOp, Option.some.injEq, Val.bool.injEq,
      decide_eq_false_iff_not, decide_eq_true_eq] at h ⊢ <;> omega
  | some (.bool x), some (.bool y) => cases op <;> cases hn <;> simp [binop, boolOp] at h
  | some (.text x), some (.text y) => cases op <;> cases hn <;> simp [binop, otherOp] at h
  | some (.enum x), some (.enum y) => cases op <;> cases hn <;> simp [binop, otherOp] at h
  | none, _ => simp [binop] at h
  | some (.int _), none | some (.bool _), none | some (.text _), none
  | some (.enum _), none => simp [binop] at h
  | some (.int _), some (.bool _) | some (.int _), some (.text _)
  | some (.int _), some (.enum _) | some (.bool _), some (.int _)
  | some (.bool _), some (.text _) | some (.bool _), some (.enum _)
  | some (.text _), some (.int _) | some (.text _), some (.bool _)
  | some (.text _), some (.enum _) | some (.enum _), some (.int _)
  | some (.enum _), some (.bool _) | some (.enum _), some (.text _) => simp [binop] at h

theorem binop_or_false {a b : Option Val} (h : binop .Or a b = some (.bool false)) :
    a = some (.bool false) ∧ b = some (.bool false) := by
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

/-- One comparison of a variable or a count with a number: what a
conditional value's condition establishes for its branches (the facts
about whole calculations, which need `bound`, are left out). -/
def simpleFact (B : Bounds) (op : BinaryOp) : Expr → Expr → Bounds
  | .AttrRef a, .IntLit k => setAttr B a (narrow op k)
  | .ParamRef p, .IntLit k => setParam B p (narrow op k)
  | .IntLit k, .AttrRef a => setAttr B a (narrow (flip op) k)
  | .IntLit k, .ParamRef p => setParam B p (narrow (flip op) k)
  | .Count a, .IntLit k => setCount B a (narrow op k)
  | .IntLit k, .Count a => setCount B a (narrow (flip op) k)
  | _, _ => B

theorem simpleFact_sound {B : Bounds} {ρ : Env} {op : BinaryOp} {l r : Expr} (hB : Fits B ρ)
    (h : binop op (eval ρ l) (eval ρ r) = some (.bool true)) : Fits (simpleFact B op l r) ρ := by
  unfold simpleFact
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
  next a k =>
    obtain ⟨x, hx, ht⟩ := binop_intR (k := k) h
    exact setCount_sound hB fun i xs hxs hi => by
      simp only [eval, hxs, Option.map_some, Option.some.injEq, Val.int.injEq] at hx
      subst hx; exact narrow_sound hi ht
  next k a =>
    obtain ⟨y, hy, ht⟩ := binop_intL (k := k) h
    exact setCount_sound hB fun i xs hxs hi => by
      simp only [eval, hxs, Option.map_some, Option.some.injEq, Val.int.injEq] at hy
      subst hy; exact narrow_sound hi (flip_sound ht)
  next => exact hB

/-- What a true condition establishes, through `and`, with `simpleFact`. -/
def assume (B : Bounds) : Expr → Bounds
  | .Binary .And l r => assume (assume B l) r
  | .Binary op l r => if Comparison op then simpleFact B op l r else B
  | _ => B

/-- What a false condition establishes, through `or`, with `simpleFact`. -/
def assumeNot (B : Bounds) : Expr → Bounds
  | .Binary .Or l r => assumeNot (assumeNot B l) r
  | .Binary op l r =>
    match negOp op with
    | some n => simpleFact B n l r
    | none => B
  | _ => B

theorem assume_sound {ρ : Env} : ∀ (g : Expr) (B : Bounds), Fits B ρ →
    eval ρ g = some (.bool true) → Fits (assume B g) ρ := by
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
      simp only [assume]
      split
      · exact simpleFact_sound hB hg
      · exact hB
  | _ => intro B hB _; simp only [assume]; exact hB

theorem assumeNot_sound {ρ : Env} : ∀ (g : Expr) (B : Bounds), Fits B ρ →
    eval ρ g = some (.bool false) → Fits (assumeNot B g) ρ := by
  intro g
  induction g with
  | Binary op l r ihl ihr =>
    intro B hB hg
    cases op with
    | Or =>
      simp only [eval] at hg
      obtain ⟨hl, hr⟩ := binop_or_false hg
      exact ihr _ (ihl B hB hl) hr
    | Add | Sub | Mul | Lt | Le | Gt | Ge | Eq | Ne | And =>
      simp only [assumeNot]
      split
      next n hn =>
        simp only [eval] at hg
        exact simpleFact_sound hB (negOp_sound hn hg)
      next => exact hB
  | _ => intro B hB _; simp only [assumeNot]; exact hB

/-- The smallest interval holding both. -/
def hullIv (i j : Iv) : Iv := ⟨min i.lo j.lo, max i.hi j.hi⟩

/-- Both intervals hold. -/
def meet (i j : Iv) : Iv := ⟨max i.lo j.lo, min i.hi j.hi⟩

/-- `base`, narrowed by what a condition established about `e` as a whole. -/
def known (B : Bounds) (e : Expr) (base : Option Iv) : Option Iv :=
  match B.exprs.find? (fun p => decide (p.1 = e)) with
  | some p => some (match base with
    | some b => meet b p.2
    | none => p.2)
  | none => base

def bound (B : Bounds) : Expr → Option Iv
  | .IntLit v => some ⟨v, v⟩
  | .AttrRef a => B.attr a
  | .ParamRef p => B.param p
  | .Unary .Neg e => (bound B e).map negIv
  | .Binary .Add l r => known B (.Binary .Add l r) (lift2 addIv (bound B l) (bound B r))
  | .Binary .Sub l r => known B (.Binary .Sub l r) (lift2 subIv (bound B l) (bound B r))
  | .Binary .Mul l r => known B (.Binary .Mul l r) (lift2 mulIv (bound B l) (bound B r))
  | .Count a => B.count a
  | .Sum a => lift2 sumIv (B.count a) (B.elem a)
  | .Extreme a _ k => (B.elem a).map (hullIv · ⟨k, k⟩)
  | .Length e => lengthBound B e
  | .Choice c a b => lift2 hullIv (bound (assume B c) a) (bound (assumeNot B c) b)
  | _ => none

theorem lift2_some {f : Iv → Iv → Iv} {a b : Option Iv} {i : Iv} (h : lift2 f a b = some i) :
    ∃ x y, a = some x ∧ b = some y ∧ i = f x y := by
  match a, b with
  | some x, some y => simp [lift2] at h; exact ⟨x, y, rfl, rfl, h.symm⟩
  | none, _ => simp [lift2] at h
  | some _, none => simp [lift2] at h

/-- A sum of `n` integers between `lo` and `hi` lies between `n * lo` and `n * hi`. -/
theorem sumVals_bounds {lo hi : Int} : ∀ (xs : List Val) (s : Int), sumVals xs = some s →
    (∀ v, Val.int v ∈ xs → lo ≤ v ∧ v ≤ hi) →
    (xs.length : Int) * lo ≤ s ∧ s ≤ (xs.length : Int) * hi := by
  intro xs
  induction xs with
  | nil =>
    intro s h _
    simp only [sumVals, Option.some.injEq] at h
    subst h
    simp
  | cons x xs ih =>
    intro s h hr
    cases x with
    | int v =>
      simp only [sumVals, Option.map_eq_some_iff] at h
      obtain ⟨t, ht, rfl⟩ := h
      have hv := hr v (List.mem_cons_self ..)
      have hxs := ih t ht fun w hw => hr w (List.mem_cons_of_mem _ hw)
      simp only [List.length_cons, Int.natCast_add, Int.natCast_one, Int.add_mul, Int.one_mul]
      generalize (xs.length : Int) * lo = a at *
      generalize (xs.length : Int) * hi = b at *
      omega
    | bool _ | text _ | enum _ => simp [sumVals] at h

theorem extFrom_bounds {lo hi : Int} (largest : Bool) : ∀ (xs : List Val) (m s : Int),
    extFrom largest m xs = some s → lo ≤ m ∧ m ≤ hi →
    (∀ v, Val.int v ∈ xs → lo ≤ v ∧ v ≤ hi) → lo ≤ s ∧ s ≤ hi := by
  intro xs
  induction xs with
  | nil =>
    intro m s h hm _
    simp only [extFrom, Option.some.injEq] at h
    subst h; exact hm
  | cons x xs ih =>
    intro m s h hm hr
    cases x with
    | int v =>
      simp only [extFrom] at h
      have hv := hr v (List.mem_cons_self ..)
      refine ih _ s h ?_ fun w hw => hr w (List.mem_cons_of_mem _ hw)
      cases largest <;> simp only [Bool.false_eq_true, ite_false, ite_true] <;> omega
    | bool _ | text _ | enum _ => simp [extFrom] at h

/-- The largest (smallest) of integers between `lo` and `hi`, or `k`, lies
between the smaller and the larger of `lo` and `k`, `hi` and `k`. -/
theorem extremeVals_bounds {lo hi : Int} (largest : Bool) (k : Int) (xs : List Val) (s : Int)
    (h : extremeVals largest k xs = some s) (hr : ∀ v, Val.int v ∈ xs → lo ≤ v ∧ v ≤ hi) :
    min lo k ≤ s ∧ s ≤ max hi k := by
  match xs, h with
  | [], h =>
    simp only [extremeVals, Option.some.injEq] at h
    subst h; omega
  | .int v :: xs, h =>
    simp only [extremeVals] at h
    have hv := hr v (List.mem_cons_self ..)
    have := extFrom_bounds largest xs v s h hv fun w hw => hr w (List.mem_cons_of_mem _ hw)
    omega
  | .bool _ :: _, h | .text _ :: _, h | .enum _ :: _, h => simp [extremeVals] at h

theorem known_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) {e : Expr} {base : Option Iv}
    {i : Iv} {v : Int} (he : eval ρ e = some (.int v)) (hbase : ∀ j, base = some j → j.has v)
    (h : known B e base = some i) : i.has v := by
  unfold known at h
  split at h
  next p hp =>
    have hmem := List.mem_of_find?_eq_some hp
    have heq : p.1 = e := by simpa using List.find?_some hp
    have hpv : p.2.has v := hB.exprs p.1 p.2 v hmem (heq ▸ he)
    cases base with
    | none => simp only [Option.some.injEq] at h; subst h; exact hpv
    | some b =>
      simp only [Option.some.injEq] at h; subst h
      have := hbase b rfl
      unfold meet Iv.has at *; simp only at *; omega
  next => exact hbase i h

theorem bound_sound {B : Bounds} {ρ : Env} (hB : Fits B ρ) :
    ∀ (e : Expr) (i : Iv) (v : Int), bound B e = some i → eval ρ e = some (.int v) → i.has v := by
  intro e
  induction e generalizing B with
  | IntLit k =>
    intro i v hb he
    simp only [bound, Option.some.injEq] at hb
    simp only [eval, Option.some.injEq, Val.int.injEq] at he
    subst hb; subst he
    exact ⟨Int.le_refl _, Int.le_refl _⟩
  | AttrRef a => intro i v hb he; exact hB.attr a i v hb he
  | DerivedRef _ => intro i v hb he; simp [eval] at he
  | Member _ _ _ => intro i v hb he; simp [eval] at he
  | Presence _ _ _ => intro i v hb he; simp [eval] at he
  | ElementsOf _ _ _ _ _ _ _ => intro i v hb he; simp [eval] at he
  | Reachable _ _ _ _ _ _ _ => intro i v hb he; simp [eval] at he
  | Distinct _ _ _ _ _ _ _ => intro i v hb he; simp [eval] at he
  | TextTest t sh _ =>
    intro i v hb he
    simp only [eval] at he
    split at he <;> simp at he
  | ParamRef p => intro i v hb he; exact hB.param p i v hb he
  | Count a =>
    intro i v hb he
    simp only [bound] at hb
    simp only [eval, Option.map_eq_some_iff] at he
    obtain ⟨xs, hxs, hv⟩ := he
    cases hv
    exact hB.count a i xs hb hxs
  | Sum a =>
    intro i v hb he
    simp only [bound] at hb
    obtain ⟨c, e, hc, he', rfl⟩ := lift2_some hb
    simp only [eval, Option.bind_eq_some_iff, Option.map_eq_some_iff] at he
    obtain ⟨xs, hxs, w, hw, hv⟩ := he
    have hwv : w = v := by injection hv
    rw [hwv] at hw
    have hn := hB.count a c xs hc hxs
    have hs := sumVals_bounds xs v hw (hB.elem a e xs he' hxs)
    have hlo := mulIv_sound (j := ⟨e.lo, e.lo⟩) (y := e.lo) hn ⟨Int.le_refl _, Int.le_refl _⟩
    have hhi := mulIv_sound (j := ⟨e.hi, e.hi⟩) (y := e.hi) hn ⟨Int.le_refl _, Int.le_refl _⟩
    unfold sumIv Iv.has at *
    simp only at *
    omega
  | Extreme a w k =>
    intro i v hb he
    simp only [bound, Option.map_eq_some_iff] at hb
    obtain ⟨e, he', rfl⟩ := hb
    simp only [eval, Option.bind_eq_some_iff, Option.map_eq_some_iff] at he
    obtain ⟨xs, hxs, s, hs, hv⟩ := he
    have hsv : s = v := by injection hv
    rw [hsv] at hs
    have := extremeVals_bounds _ k xs v hs (hB.elem a e xs he' hxs)
    unfold hullIv Iv.has; simp only; omega
  | Length e _ =>
    intro i v hb he
    simp only [bound] at hb
    simp only [eval] at he
    split at he
    next s hs =>
      simp only [Option.some.injEq, Val.int.injEq] at he
      subst he
      cases e with
      | AttrRef a => exact hB.len a i s hb hs
      | ParamRef p => exact hB.plen p i s hb hs
      | StringLit s0 =>
        simp only [lengthBound, Option.some.injEq] at hb
        simp only [eval, Option.some.injEq, Val.text.injEq] at hs
        subst hb; subst hs
        exact ⟨Int.le_refl _, Int.le_refl _⟩
      | BoolLit _ | IntLit _ | DecimalLit _ | EnumLit _ | DerivedRef _ | Unary _ _ | Binary _ _ _ | Count _
      | Sum _ | Extreme _ _ _ | Length _ | Contains _ _ | Exists _ _ _ | ForAll _ _ _ | Before _
      | Choice _ _ _ | Member _ _ | Presence _ _ | ElementsOf _ _ _ _ _ | Reachable _ _ _ _ _
      | TextTest _ _ | Distinct _ _ _ _ _ =>
        simp [lengthBound] at hb
    next => cases he
  | Contains _ _ _ _ | Exists _ _ _ _ | ForAll _ _ _ _ =>
    intro i v hb _; simp [bound] at hb
  | Choice c a b _ iha ihb =>
    intro i v hb he
    simp only [bound] at hb
    obtain ⟨x, y, hx, hy, rfl⟩ := lift2_some hb
    simp only [eval] at he
    split at he
    next hc =>
      have := iha (assume_sound c B hB hc) x v hx he
      unfold hullIv Iv.has at *; simp only at *; omega
    next hc =>
      have := ihb (assumeNot_sound c B hB hc) y v hy he
      unfold hullIv Iv.has at *; simp only at *; omega
    next => cases he
  | BoolLit _ | DecimalLit _ | StringLit _ | EnumLit _ | Before _ =>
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
        have := ih hB j w hj hw
        unfold negIv Iv.has at *; simp only at *
        omega
      next => cases he
  | Binary op l r ihl ihr =>
    intro i v hb he
    have he0 := he
    simp only [eval] at he
    obtain ⟨x, y, hx, hy, hop⟩ := binop_int he
    cases op with
    | Add =>
      simp only [bound] at hb
      refine known_sound hB he0 (fun j hj => ?_) hb
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hj
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      have := ihl hB a x ha hx; have := ihr hB b y hb' hy
      subst hop; unfold addIv Iv.has at *; simp only at *; omega
    | Sub =>
      simp only [bound] at hb
      refine known_sound hB he0 (fun j hj => ?_) hb
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hj
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      have := ihl hB a x ha hx; have := ihr hB b y hb' hy
      subst hop; unfold subIv Iv.has at *; simp only at *; omega
    | Mul =>
      simp only [bound] at hb
      refine known_sound hB he0 (fun j hj => ?_) hb
      obtain ⟨a, b, ha, hb', rfl⟩ := lift2_some hj
      simp only [intOp, Option.some.injEq, Val.int.injEq] at hop
      subst hop
      exact mulIv_sound (ihl hB a x ha hx) (ihr hB b y hb' hy)
    | Lt | Le | Gt | Ge | Eq | Ne | And | Or => simp [bound] at hb

/-- Record that `e` lies in `f` of its current interval. -/
def addFact (B : Bounds) (e : Expr) (f : Iv → Iv) : Bounds :=
  match bound B e with
  | some i => { B with exprs := (e, f i) :: B.exprs }
  | none => B

/-- A calculation, whose interval a condition can narrow as a whole. -/
def isArith : Expr → Bool
  | .Binary .Add _ _ | .Binary .Sub _ _ | .Binary .Mul _ _ => true
  | _ => false

/-- One comparison of a variable, a count or a calculation with a number. -/
def fact (B : Bounds) (op : BinaryOp) : Expr → Expr → Bounds
  | .AttrRef a, .IntLit k => setAttr B a (narrow op k)
  | .ParamRef p, .IntLit k => setParam B p (narrow op k)
  | .IntLit k, .AttrRef a => setAttr B a (narrow (flip op) k)
  | .IntLit k, .ParamRef p => setParam B p (narrow (flip op) k)
  | .Count a, .IntLit k => setCount B a (narrow op k)
  | .IntLit k, .Count a => setCount B a (narrow (flip op) k)
  | l, .IntLit k => if isArith l then addFact B l (narrow op k) else B
  | .IntLit k, r => if isArith r then addFact B r (narrow (flip op) k) else B
  | _, _ => B

/-- Narrow the bounds by what a true condition establishes: its comparisons of
an attribute or parameter with a number, through `and`. -/
def refine (B : Bounds) : Expr → Bounds
  | .Binary .And l r => refine (refine B l) r
  | .Binary op l r => if Comparison op then fact B op l r else B
  | _ => B

theorem addFact_sound {B : Bounds} {ρ : Env} {e : Expr} {f : Iv → Iv} (hB : Fits B ρ)
    (hf : ∀ i v, i.has v → eval ρ e = some (.int v) → (f i).has v) : Fits (addFact B e f) ρ := by
  unfold addFact
  split
  next i hi =>
    refine ⟨hB.attr, hB.param, hB.count, hB.elem, hB.len, hB.plen, ?_⟩
    intro e' j v hm hv
    simp only [List.mem_cons, Prod.mk.injEq] at hm
    rcases hm with ⟨rfl, rfl⟩ | hm
    · exact hf i v (bound_sound hB e' i v hi hv) hv
    · exact hB.exprs _ _ _ hm hv
  next => exact hB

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
  next a k =>
    obtain ⟨x, hx, ht⟩ := binop_intR (k := k) h
    exact setCount_sound hB fun i xs hxs hi => by
      simp only [eval, hxs, Option.map_some, Option.some.injEq, Val.int.injEq] at hx
      subst hx; exact narrow_sound hi ht
  next k a =>
    obtain ⟨y, hy, ht⟩ := binop_intL (k := k) h
    exact setCount_sound hB fun i xs hxs hi => by
      simp only [eval, hxs, Option.map_some, Option.some.injEq, Val.int.injEq] at hy
      subst hy; exact narrow_sound hi (flip_sound ht)
  next =>
    obtain ⟨x, hx, ht⟩ := binop_intR h
    split
    · exact addFact_sound hB fun i v hi hv => by
        rw [hx] at hv; cases hv; exact narrow_sound hi ht
    · exact hB
  next =>
    obtain ⟨y, hy, ht⟩ := binop_intL h
    split
    · exact addFact_sound hB fun i v hi hv => by
        rw [hy] at hv; cases hv; exact narrow_sound hi (flip_sound ht)
    · exact hB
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

/-! ## What a false condition establishes -/

/-- Narrow the bounds by what a false condition establishes: its negated
comparisons of an attribute or parameter with a number, through `or`. -/
def refineFalse (B : Bounds) : Expr → Bounds
  | .Binary .Or l r => refineFalse (refineFalse B l) r
  | .Binary op l r =>
    match negOp op with
    | some n => fact B n l r
    | none => B
  | _ => B

theorem refineFalse_sound {ρ : Env} : ∀ (g : Expr) (B : Bounds), Fits B ρ →
    eval ρ g = some (.bool false) → Fits (refineFalse B g) ρ := by
  intro g
  induction g with
  | Binary op l r ihl ihr =>
    intro B hB hg
    cases op with
    | Or =>
      simp only [eval] at hg
      obtain ⟨hl, hr⟩ := binop_or_false hg
      exact ihr _ (ihl B hB hl) hr
    | Add | Sub | Mul | Lt | Le | Gt | Ge | Eq | Ne | And =>
      simp only [refineFalse]
      split
      next n hn =>
        simp only [eval] at hg
        exact fact_sound hB (negOp_sound hn hg)
      next => exact hB
  | _ => intro B hB _; simp only [refineFalse]; exact hB

/-! ## The bounds of a model -/

def rangeOf (r : Option Range) : Option Iv := r.map ofRange

def attrBounds (attrs : List Attribute) (a : Id) : Option Iv :=
  (attrs.find? (·.id == a)).bind (rangeOf ·.range)

def paramBounds (params : List Parameter) (p : String) : Option Iv :=
  (params.find? (·.name == p)).bind (rangeOf ·.range)

/-- The number of elements of a list with a stated maximum (`list of at most N`). -/
def countBounds (attrs : List Attribute) (a : Id) : Option Iv :=
  (attrs.find? (·.id == a)).bind fun x =>
    match x.multiplicity.upper with
    | some n => if n ≠ 1 then some ⟨x.multiplicity.lower, n⟩ else none
    | none => none

/-- The elements of a list of integers with a range. -/
def elemBounds (attrs : List Attribute) (a : Id) : Option Iv :=
  (attrs.find? (·.id == a)).bind fun x =>
    if x.multiplicity.upper ≠ some 1 then rangeOf x.range else none

/-- The length of a text with a stated maximum (`text of at most N characters`). -/
def lenBounds (attrs : List Attribute) (a : Id) : Option Iv :=
  (attrs.find? (·.id == a)).bind fun x => x.length.map (⟨0, ·⟩)

def plenBounds (params : List Parameter) (p : String) : Option Iv :=
  (params.find? (·.name == p)).bind fun x => x.length.map (⟨0, ·⟩)

def ctxBounds (Γ : Ctx) : Bounds :=
  ⟨attrBounds Γ.attrs, paramBounds Γ.params, countBounds Γ.attrs, elemBounds Γ.attrs,
    lenBounds Γ.attrs, plenBounds Γ.params, []⟩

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

/-- What the body of an operation sees: its parameters, and no attributes. -/
def opCtx (m : Model) (o : Operation) : Ctx :=
  { attrs := [], params := o.params.toList, literals := literals m }

/-- Each case of a body, with the bounds before its own condition: the
conditions of the cases before it were false. -/
def caseBounds (B : Bounds) : List Case → List (Bounds × Case)
  | [] => []
  | c :: cs =>
    (B, c) :: caseBounds (match c.condition with
      | some g => refineFalse B g
      | none => B) cs

/-- The cases of the bodies of the model's operations, with their bounds. -/
def opCases (m : Model) : List (Operation × Bounds × Case) :=
  m.operations.toList.flatMap fun o =>
    (caseBounds (ctxBounds (opCtx m o)) o.cases.toList).map fun p => (o, p.1, p.2)

/-- The intermediate results of an expression: its arithmetic nodes and its
aggregates (`the number of`, `the sum of`, `the length of`). The conditions of
quantifiers are sites of their own (`bodies`). -/
def arithTerms : Expr → List Expr
  | .Unary op e => (if op = .Neg then [.Unary op e] else []) ++ arithTerms e
  | .Binary op l r =>
    (if op = .Add ∨ op = .Sub ∨ op = .Mul then [.Binary op l r] else [])
      ++ arithTerms l ++ arithTerms r
  | .Count a => [.Count a]
  | .Sum a => [.Sum a]
  | .Length e => [.Length e]
  | .Choice c a b => arithTerms c ++ arithTerms a ++ arithTerms b
  | _ => []

/-- The bounds a quantifier's condition sees: its element is named like a
parameter, within the range of the list's elements. -/
def bindVar (B : Bounds) (v : String) (a : Id) : Bounds :=
  { B with param := fun p => if p = v then B.elem a else B.param p,
           plen := fun p => if p = v then none else B.plen p,
           -- The facts may name the element's name for something else.
           exprs := [] }

/-- The conditions of the quantifiers in an expression, with their bounds. -/
def bodies (B : Bounds) : Expr → List (Bounds × Expr)
  | .Exists v a b => (bindVar B v a, b) :: bodies (bindVar B v a) b
  | .ForAll v a b => (bindVar B v a, b) :: bodies (bindVar B v a) b
  | .Unary _ e => bodies B e
  | .Length e => bodies B e
  | .Binary _ l r => bodies B l ++ bodies B r
  | .Contains l r => bodies B l ++ bodies B r
  | .Choice c a b => bodies B c ++ bodies B a ++ bodies B b
  | _ => []

/-- An expression that runs: a rule, a condition or a value set by an effect,
with the bounds of its context and the condition that holds when it runs. -/
structure Site where
  element : Id
  bounds : Bounds
  guard : Option Expr
  expr : Expr

def baseSites (m : Model) : List Site :=
  (classInvariants m).map (fun p => ⟨p.2.id, ctxBounds (classCtx m p.1 []), none, p.2.expr⟩)
  ++ (classTransitions m).filterMap (fun p =>
      p.2.guard.map fun g => ⟨p.2.id, ctxBounds (transitionCtx m p), none, g⟩)
  ++ (classAssignments m).map (fun q =>
      ⟨q.2.1.id, ctxBounds (transitionCtx m (q.1, q.2.1)), q.2.1.guard, q.2.2.value⟩)
  ++ (classTransitions m).flatMap (fun p =>
      p.2.updates.toList.filterMap fun u =>
        u.value.map fun e => ⟨p.2.id, ctxBounds (transitionCtx m p), p.2.guard, e⟩)
  ++ (classTransitions m).flatMap (fun p =>
      p.2.calls.toList.flatMap fun c =>
        c.args.toList.map fun e => ⟨p.2.id, ctxBounds (transitionCtx m p), p.2.guard, e⟩)
  ++ (opCases m).flatMap (fun q =>
      q.2.2.condition.toList.map (fun g => ⟨q.1.id, q.2.1, none, g⟩)
      ++ q.2.2.result.toList.map (fun e => ⟨q.1.id, q.2.1, q.2.2.condition, e⟩))

/-- A site, and the conditions of its quantifiers as sites of their own. -/
def withBodies (s : Site) : List Site :=
  s :: (bodies s.bounds s.expr).map fun p => ⟨s.element, p.1, none, p.2⟩

def sites (m : Model) : List Site := (baseSites m).flatMap withBodies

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
    some (err element ModelRule.RRangeEmpty s!"the range of {what} ({rangeText r}) is empty"
      "write the smaller bound first")
  else
    some (err element ModelRule.RRangeType s!"{what} has a range but is not an integer"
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
    some (err a.id ModelRule.RInitialType s!"the initial value of {what} is not a literal"
      "write a number, text in quotes, true, false or an enumeration value")
  else if a.multiplicity.upper ≠ some 1 then
    some (err a.id ModelRule.RInitialType s!"{what} holds several values and cannot have an initial value"
      "remove \"initially ...\"")
  else
    match infer (literalCtx m) e with
    | none => some (err a.id ModelRule.RInitialType s!"the initial value of {what} is not a known value"
        "use a value of the attribute's type")
    | some σ =>
      if ¬ Assignable a.type σ then
        some (err a.id ModelRule.RInitialType s!"the initial value of {what} has type {typeName σ}, not {typeName a.type}"
          s!"use a value of type {typeName a.type}")
      else
        match a.range with
        | none => none
        | some r =>
          if LiteralIn r e then none
          else some (err a.id ModelRule.RInitialRange s!"the initial value of {what} is outside its range ({rangeText r})"
            "choose an initial value within the range")

def initialOk (m : Model) (a : Attribute) : Option Diagnostic :=
  match a.initial with
  | none => none
  | some e => initialCheck m a e

/-- `what` names the value in messages: "the total", "a value added to the readings". -/
def effectCheck (what : String) (Γ : Ctx) (t : Transition) (a : Assignment) (r : Range) :
    Option Diagnostic :=
  match bound (refineOpt (ctxBounds Γ) t.guard) a.value with
  | none => some (err t.id ModelRule.REffectRange
      s!"cannot show that {what} stays within its range ({rangeText r}): the value uses a number without a range"
      "give a range to every integer attribute and parameter the value uses")
  | some i =>
    if i.within (ofRange r) then none
    else some (err t.id ModelRule.REffectRange
      s!"{what} may become anything from {num i.lo} to {num i.hi}, outside its range ({rangeText r})"
      "add a condition such as \"if the ... is less than ...\", or narrow the range of a parameter")

def effectOk (m : Model) (q : Class × Transition × Assignment) : Option Diagnostic :=
  let Γ := transitionCtx m (q.1, q.2.1)
  match targetRange Γ q.2.2.target with
  | none => none
  | some r => effectCheck s!"the {words (lastSegment q.2.2.target)}" Γ q.2.1 q.2.2 r

def fitsInt32 (B : Bounds) (n : Expr) : Bool :=
  match bound B n with
  | some i => decide (i.within int32)
  | none => true

/-- The diagnostic for a term that may leave 32-bit integers. -/
def overflowDiag (element : Id) (n : Expr) (i : Iv) : Diagnostic :=
  match n with
  | .Count _ | .Sum _ | .Length _ =>
    err element ModelRule.RAggregate
      s!"a count, sum or length may reach {num i.lo} to {num i.hi}, beyond 32-bit integers (from negative 2147483648 to 2147483647)"
      "lower the list's maximum (\"list of at most N\"), the range of its elements, or the text's length"
  | _ =>
    err element ModelRule.ROverflow
      s!"a calculation may reach {num i.lo} to {num i.hi}, beyond 32-bit integers (from negative 2147483648 to 2147483647)"
      "narrow the ranges of the values it uses, or split the calculation"

def overflowOk (s : Site) : Option Diagnostic :=
  let B := refineOpt s.bounds s.guard
  match (arithTerms s.expr).find? (fun n => !fitsInt32 B n) with
  | none => none
  | some n => some (overflowDiag s.element n ((bound B n).getD ⟨0, 0⟩))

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

theorem effectCheck_sound {w : String} {Γ : Ctx} {t : Transition} {a : Assignment} {r : Range}
    (h : effectCheck w Γ t a r = none) :
    ∀ ρ, Fits (ctxBounds Γ) ρ → GuardHolds ρ t.guard →
      ∀ v, eval ρ a.value = some (.int v) → (ofRange r).has v := by
  intro ρ hB hg v hv
  unfold effectCheck at h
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
