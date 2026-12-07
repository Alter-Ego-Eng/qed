import Lake
open Lake DSL

package qed where
  -- Proofs are part of the build: any `sorry` fails CI.
  leanOptions := #[⟨`warningAsError, true⟩]

/-- IR, PSM and target structures generated from model/self/*.tuml (do not edit). -/
lean_lib QedGenerated where
  srcDir := "../generated/self/lean"
  roots := #[`QedSelf.IR, `QedSelf.Psm, `QedSelf.Target, `QedSelf.Bounded, `QedSelf.Language]

/-- Specs, checkers and soundness proofs of the verification gate. -/
@[default_target]
lean_lib Qed where
  roots := #[`Qed]

/-- `qed-check IR.json`: prints diagnostics JSON, exits 1 if any error. -/
@[default_target]
lean_exe «qed-check» where
  root := `Main
