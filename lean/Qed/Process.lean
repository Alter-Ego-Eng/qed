/-
The change loop of `model/self/process.tuml` (step 27), generated in Lean as
`Qed.Process`: what its events do, proved from the generated functions. The
gate checks the model like any other (every state reachable, the round in
its range); these theorems say what `qed change` relies on: a proposal counts
one round and never goes past the limit, so a run asks for at most `limit`
patches, and accepted and abandoned runs do not move again.
-/
import QedSelf.Process

namespace Qed.ProcessFacts
open Qed.Process

/-- A proposal counts one round and stays within the limit
(QED-SRS-1 rounds within the limit). -/
theorem propose_counts {x y : Change} (h : x.propose = some y) :
    y.round = x.round + 1 ∧ y.round ≤ y.limit ∧ y.limit = x.limit := by
  unfold Change.propose at h
  split at h
  next hc =>
    cases h
    exact ⟨rfl, by simp only; omega, rfl⟩
  next => cases h

/-- No event changes the limit. -/
theorem limit_kept {x y : Change}
    (h : x.propose = some y ∨ x.accept = some y ∨ x.refuse = some y ∨ x.exhaust = some y
      ∨ x.runOut = some y) : y.limit = x.limit := by
  rcases h with h | h | h | h | h <;>
    simp only [Change.propose, Change.accept, Change.refuse, Change.exhaust, Change.runOut] at h <;>
    split at h <;> cases h <;> rfl

/-- An accepted or abandoned run takes no event (QED-SRS-2 written only
when accepted). -/
theorem final_stays {x : Change} (hf : x.progress = .Accepted ∨ x.progress = .Abandoned) :
    x.propose = none ∧ x.accept = none ∧ x.refuse = none ∧ x.exhaust = none
      ∧ x.runOut = none := by
  rcases hf with hf | hf <;>
    simp [Change.propose, Change.accept, Change.refuse, Change.exhaust, Change.runOut, hf]

/-- A run starts with no round proposed, waiting for a patch. -/
example : Change.initial.round = 0 ∧ Change.initial.progress = .Proposing := by decide

end Qed.ProcessFacts
