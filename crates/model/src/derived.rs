//! Derived values (`The excess of a Pump is the delivered minus 100.`): the
//! canonical IR keeps each use as `DerivedRef`, so the model prints back as
//! written; [`expand`] replaces every use by the value, so the gate, the
//! generators and the interpreter read plain expressions.
//!
//! A derived value uses only the derived values written before it (checked
//! when the model is read), so expansion ends.

use crate::ir::{Expr, Model};

/// The model with every derived value's use replaced by its value. A model
/// without derived values is returned unchanged.
pub fn expand(model: &Model) -> Model {
    let values: Vec<(String, Expr)> = model
        .classes
        .iter()
        .flat_map(|c| c.derived.iter().map(|d| (d.id.clone(), d.value.clone())))
        .collect();
    if values.is_empty() {
        return model.clone();
    }
    // Each value expanded by the ones before it: one pass each.
    let mut done: Vec<(String, Expr)> = Vec::new();
    for (id, v) in values {
        let e = replace(&v, &done);
        done.push((id, e));
    }
    let mut m = model.clone();
    let json = serde_json::to_value(&m).expect("the IR serializes");
    let json = expand_json(json, &done);
    m = serde_json::from_value(json).expect("expansion keeps the IR's shape");
    // The declarations stay, expanded, for those that list them.
    for c in &mut m.classes {
        for d in &mut c.derived {
            if let Some((_, e)) = done.iter().find(|(id, _)| *id == d.id) {
                d.value = e.clone();
            }
        }
    }
    m
}

/// `e` with the uses of the (already expanded) values replaced.
fn replace(e: &Expr, values: &[(String, Expr)]) -> Expr {
    let json = serde_json::to_value(e).expect("the IR serializes");
    serde_json::from_value(expand_json(json, values)).expect("expansion keeps the IR's shape")
}

/// Every `{"DerivedRef": {"derived": ID}}` in a JSON tree replaced by its
/// value: expressions appear in many places of the IR (effects, guards,
/// rules, postconditions, queries, operations), and this reaches them all.
fn expand_json(v: serde_json::Value, values: &[(String, Expr)]) -> serde_json::Value {
    use serde_json::Value as J;
    match v {
        J::Object(map) => {
            if let Some(J::Object(inner)) = map.get("DerivedRef")
                && map.len() == 1
                && let Some(J::String(id)) = inner.get("derived")
                && let Some((_, e)) = values.iter().find(|(d, _)| d == id)
            {
                return serde_json::to_value(e).expect("the IR serializes");
            }
            J::Object(
                map.into_iter()
                    .map(|(k, v)| (k, expand_json(v, values)))
                    .collect(),
            )
        }
        J::Array(items) => J::Array(items.into_iter().map(|v| expand_json(v, values)).collect()),
        other => other,
    }
}
