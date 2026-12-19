/-
Closures for the rules of qed's metamodels: `the id of the state is reachable
from the initial through the transitions from the source to the target`.

`Reaches E a b`: `b` is `a`, or the end of an edge of `E` whose start is
reached. It is decided by `reachFrom`, a search that adds the end of an edge
whose start is reached and drops that edge, until no such edge is left; it is
proved sound and complete here, once, so that generated rules can use
`Reaches` like any decidable proposition. Lean's core library only.
-/

namespace QedRules

/-- `b` is reached from `a` through the edges `E` (each from its first to its
second component), in zero or more steps. -/
inductive Reaches {α : Type} (E : List (α × α)) (a : α) : α → Prop
  | refl : Reaches E a a
  | step {e : α × α} : e ∈ E → Reaches E a e.1 → Reaches E a e.2

variable {α : Type} [DecidableEq α]

/-- An edge whose start is in `S` and whose end is not. -/
def leaving (S : List α) (e : α × α) : Bool := decide (e.1 ∈ S) && !decide (e.2 ∈ S)

/-- The values reached from `S` through `E`: while an edge leaves `S`, add
its end and drop the edge. Each step drops an edge, so `E.length` steps are
enough (`n ≥ E.length` below). -/
def reachFrom : Nat → List (α × α) → List α → List α
  | 0, _, S => S
  | n + 1, E, S =>
    match E.find? (leaving S) with
    | some e => reachFrom n (E.erase e) (e.2 :: S)
    | none => S

theorem leaving_start {S : List α} {e : α × α} (h : leaving S e = true) : e.1 ∈ S := by
  unfold leaving at h
  simp only [Bool.and_eq_true, decide_eq_true_eq] at h
  exact h.1

theorem subset_reachFrom : ∀ (n : Nat) (E : List (α × α)) (S : List α) (x : α),
    x ∈ S → x ∈ reachFrom n E S := by
  intro n
  induction n with
  | zero => intro E S x hx; exact hx
  | succ n ih =>
    intro E S x hx
    simp only [reachFrom]
    split
    next e _ => exact ih _ _ x (List.mem_cons_of_mem _ hx)
    next => exact hx

/-- Every value found is reached, when the search starts from reached values
and uses edges of `E₀`. -/
theorem reachFrom_sound (E₀ : List (α × α)) (a : α) : ∀ (n : Nat) (E : List (α × α)) (S : List α),
    (∀ e ∈ E, e ∈ E₀) → (∀ y ∈ S, Reaches E₀ a y) → ∀ x ∈ reachFrom n E S, Reaches E₀ a x := by
  intro n
  induction n with
  | zero => intro E S _ hS x hx; exact hS x hx
  | succ n ih =>
    intro E S hE hS x hx
    simp only [reachFrom] at hx
    split at hx
    next e h =>
      have hm := List.mem_of_find?_eq_some h
      have h1 := leaving_start (List.find?_some h)
      refine ih _ _ (fun f hf => hE f (List.mem_of_mem_erase hf)) ?_ x hx
      intro y hy
      rcases List.mem_cons.mp hy with rfl | hy
      · exact .step (hE e hm) (hS _ h1)
      · exact hS y hy
    next => exact hS x hx

/-- With enough steps, what the search returns is closed under the edges of
`E₀`, when each edge of `E₀` is still to be searched or has its end found. -/
theorem reachFrom_closed (E₀ : List (α × α)) : ∀ (n : Nat) (E : List (α × α)) (S : List α),
    E.length ≤ n → (∀ e ∈ E₀, e ∈ E ∨ e.2 ∈ S) →
    ∀ e ∈ E₀, e.1 ∈ reachFrom n E S → e.2 ∈ reachFrom n E S := by
  intro n
  induction n with
  | zero =>
    intro E S hn hinv f hf _
    have : E = [] := List.eq_nil_of_length_eq_zero (by omega)
    subst this
    rcases hinv f hf with h | h
    · cases h
    · exact h
  | succ n ih =>
    intro E S hn hinv f hf hf1
    simp only [reachFrom] at hf1 ⊢
    split at hf1
    next e heq =>
      have hm := List.mem_of_find?_eq_some heq
      refine ih _ _ ?_ ?_ f hf hf1
      · rw [List.length_erase_of_mem hm]; omega
      · intro g hg
        rcases hinv g hg with hgE | hgS
        · by_cases hge : g = e
          · subst hge; exact .inr (List.mem_cons_self ..)
          · exact .inl ((List.mem_erase_of_ne hge).mpr hgE)
        · exact .inr (List.mem_cons_of_mem _ hgS)
    next heq =>
      rcases hinv f hf with hfE | hfS
      · have hn := List.find?_eq_none.mp heq f hfE
        unfold leaving at hn
        simp only [Bool.and_eq_true, decide_eq_true_eq, Bool.not_eq_true',
          decide_eq_false_iff_not, not_and, Decidable.not_not] at hn
        exact hn hf1
      · exact hfS

/-- The values reached from `a` through `E`. -/
def reach (E : List (α × α)) (a : α) : List α := reachFrom E.length E [a]

theorem reach_sound {E : List (α × α)} {a b : α} (h : b ∈ reach E a) : Reaches E a b :=
  reachFrom_sound E a E.length E [a] (fun _ he => he)
    (fun y hy => by rw [List.mem_singleton.mp hy]; exact .refl) b h

theorem reach_complete {E : List (α × α)} {a b : α} (h : Reaches E a b) : b ∈ reach E a := by
  induction h with
  | refl => exact subset_reachFrom E.length E [a] a (List.mem_singleton_self a)
  | step he _ ih =>
    exact reachFrom_closed E E.length E [a] (Nat.le_refl _) (fun e he => .inl he) _ he ih

instance (E : List (α × α)) (a b : α) : Decidable (Reaches E a b) :=
  decidable_of_iff (b ∈ reach E a) ⟨reach_sound, reach_complete⟩

/-! ## Text shapes

`starts with a capital letter`, `starts with a lowercase letter`, `has only
letters and digits`: ASCII letters and digits, like the names of the
language (`Char.isUpper`, `Char.isLower`, `Char.isAlphanum`). -/

def capitalFirst (s : String) : Bool :=
  match s.toList with
  | c :: _ => c.isUpper
  | [] => false

def lowercaseFirst (s : String) : Bool :=
  match s.toList with
  | c :: _ => c.isLower
  | [] => false

def lettersAndDigits (s : String) : Bool := s.toList.all Char.isAlphanum

def digitFirst (s : String) : Bool :=
  match s.toList with
  | c :: _ => c.isDigit
  | [] => false

/-- The characters `p` occur in `cs`, in order and together. -/
def occurs (p : List Char) : List Char → Bool
  | [] => p.isEmpty
  | c :: cs => p.isPrefixOf (c :: cs) || occurs p cs

/-- The part occurs in the text (an empty part occurs in every text). -/
def contains (text part : String) : Bool := occurs part.toList text.toList

/-- `the characters START to END of TEXT` (step 35e): the characters at the
positions from `start` to `end`, counted from 1, both included; positions
outside the text are left out. -/
def slice (text : String) (start stop : Int) : String :=
  String.ofList ((text.toList.zipIdx 1).filterMap fun (c, k) =>
    if start ≤ (k : Int) ∧ (k : Int) ≤ stop then some c else none)

/-- `the lowercase of TEXT`: the capital letters A to Z as lowercase ones. -/
def lowercase (text : String) : String := String.ofList (text.toList.map Char.toLower)

/-- `(the concatenation, for each character c at position i of TEXT, of
VALUE)`: the values for each character, as a text of one character, and its
position, counted from 1, one after the other. -/
def spell (text : String) (value : String → Int → String) : String :=
  String.join ((text.toList.zipIdx 1).map fun (c, k) => value (String.singleton c) k)

/-- `the words of TEXT` (step 28c): the parts between spaces that are not
empty, in order. -/
def words (text : String) : List String := (text.splitOn " ").filter (· ≠ "")

end QedRules
