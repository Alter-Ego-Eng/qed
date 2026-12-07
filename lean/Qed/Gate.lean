/-
The verification gate: every rule family, run in one pass. Structural problems
come first because they often cause the others (root causes first). The gate
theorem: if the gate reports nothing, the model meets the full specification.
-/
import Qed.Gate.Names
import Qed.Gate.Structure
import Qed.Gate.StateMachine
import Qed.Gate.Expressions
import Qed.Gate.Ranges
import Qed.Gate.Lists

namespace Qed
open Qed.IR

def Spec (m : Model) : Prop :=
  Names.Spec m ∧ Structure.Spec m ∧ StateMachines.Spec m ∧ Expressions.Spec m ∧ Ranges.Spec m
  ∧ Lists.Spec m

/-- All diagnostics, root causes first, without duplicates. -/
def gate (m : Model) : List Diagnostic :=
  (Names.check m ++ Structure.check m ++ StateMachines.check m ++ Expressions.check m
    ++ Ranges.check m ++ Lists.check m).eraseDups

theorem gate_sound (m : Model) (h : gate m = []) : Spec m := by
  unfold gate at h
  have h''' : Names.check m ++ Structure.check m ++ StateMachines.check m
      ++ Expressions.check m ++ Ranges.check m ++ Lists.check m = [] := by
    cases hc : Names.check m ++ Structure.check m ++ StateMachines.check m
      ++ Expressions.check m ++ Ranges.check m ++ Lists.check m with
    | nil => rfl
    | cons d ds =>
      rw [hc, List.eraseDups_cons] at h
      cases h
  have h'' := append_eq_nil_left h'''
  have h' := append_eq_nil_left h''
  exact ⟨Names.sound m (append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h'))),
    Structure.sound m (append_eq_nil_right (append_eq_nil_left (append_eq_nil_left h'))),
    StateMachines.sound m (append_eq_nil_right (append_eq_nil_left h')),
    Expressions.sound m (append_eq_nil_right h'),
    Ranges.sound m (append_eq_nil_right h''), Lists.sound m (append_eq_nil_right h''')⟩

end Qed
