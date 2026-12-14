/-
The naming conventions of `model/self/naming.tuml` (step 35e), generated in
Lean as `Qed.Naming`, checked by the kernel on the examples of
`docs/guide/lowering.md`. The Rust functions generated from the same model
are compared with the hand-written ones they replaced on every name of the
repository (`crates/model/tests/self_rules.rs`).
-/
import QedSelf.Naming

namespace Qed.NamingExamples

example : Qed.Naming.snake "itemCount" = "item_count" := by decide
example : Qed.Naming.snake "OrderLine" = "order_line" := by decide
example : Qed.Naming.snake "IRVersion" = "ir_version" := by decide
example : Qed.Naming.snake "address2Line" = "address2_line" := by decide
example : Qed.Naming.plural "order_line" = "order_lines" := by decide
example : Qed.Naming.plural "category" = "categories" := by decide
example : Qed.Naming.plural "day" = "days" := by decide
example : Qed.Naming.plural "address" = "addresses" := by decide
example : Qed.Naming.plural "box" = "boxes" := by decide
example : Qed.Naming.kebab "itemCount" = "item-count" := by decide

end Qed.NamingExamples
