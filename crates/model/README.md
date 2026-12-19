# tuml

Models in a controlled natural language: plain English sentences with
exactly one meaning each, for classes, state machines, rules and
requirements. This crate reads and writes them, with no other dependency
than serde:

- a deterministic parser that never backtracks, with errors that say what
  was expected and fixes for common slips;
- a canonical printer (one spelling per construct);
- patches in the same language (`Add:`, `Replace:`, `Remove …`);
- the canonical IR, as Rust types and JSON.

```rust
let model = tuml::parse(
    "Model Lamp, version 1.\n\n\
     A Lamp has:\n  - brightness: integer from 0 to 10, initially 0\n",
)?;
assert_eq!(model.classes[0].name, "Lamp");

let changed = tuml::apply(
    &tuml::print(&model)?,
    "Patch for Lamp, version 1.\n\nAdd:\n  A Switch has:\n    - pressed: boolean, initially false\n",
)?;
assert_eq!(changed.classes.len(), 2);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`tuml` is the language of [Qedra](https://github.com/Alter-Ego-Eng/qedra)
(qed), which checks models with a gate written and proved in Lean and
generates code from them; this crate is usable on its own. Language
reference: <https://alter-ego-eng.github.io/qedra/guide/language.html>.
