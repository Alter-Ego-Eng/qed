//! Inheritance of the model's classes, in Rust: the oracle that the rule
//! "inheritance has no circles" of `model/self/qed.tuml` is checked against
//! (step 35e). The parser reports with it; the gate and the generated Rust
//! check read the rule.

use crate::ir::Model;

/// The circle a class is on, when following its superclasses leads back to
/// it: the classes from it, in order (`A`, `B` for `A` a kind of `B` a kind
/// of `A`). None when the class is not on a circle, even if one of its
/// ancestors is.
pub fn circle(model: &Model, class: &str) -> Option<Vec<String>> {
    let superclass = |c: &str| {
        model
            .classes
            .iter()
            .find(|k| k.id == c)
            .and_then(|k| k.superclass.clone())
    };
    let mut path = vec![class.to_string()];
    let mut cur = superclass(class);
    while let Some(s) = cur {
        if s == class {
            return Some(path);
        }
        if path.contains(&s) {
            return None;
        }
        path.push(s.clone());
        cur = superclass(&s);
    }
    None
}
