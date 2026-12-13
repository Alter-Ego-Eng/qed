//! Calls of library operations in values (`the result of fault margin with
//! (the raw)`, step 35d): the canonical IR keeps each call as `Invoke`, so
//! the model prints back as written; [`expand`] replaces every call by the
//! operation's cases, its parameters replaced by the arguments, so the gate,
//! the generators and the interpreter read plain expressions.
//!
//! An operation calls only the operations written before it (checked when
//! the model is read), so expansion ends. A call is a value only for an
//! operation with a body that never refuses. An operation that calls itself
//! (`decreasing the n`, step 35b) is never expanded: its calls stay calls,
//! which the generators that accept them turn into function calls.

use crate::ir::{Expr, Model, Operation};

/// The model with every call of a library operation replaced by the
/// operation's body. A model without calls is returned unchanged.
pub fn expand(model: &Model) -> Model {
    let json = serde_json::to_value(model).expect("the IR serializes");
    if !mentions_invoke(&json) {
        return model.clone();
    }
    // Each body expanded by the operations before it: one pass each.
    let mut bodies: Vec<(String, Vec<String>, Expr)> = Vec::new();
    for o in &model.operations {
        if let Some(body) = body(o) {
            let body = replace(&body, &bodies);
            let params = o.params.iter().map(|p| p.name.clone()).collect();
            bodies.push((o.id.clone(), params, body));
        }
    }
    let mut m: Model =
        serde_json::from_value(expand_json(json, &bodies)).expect("expansion keeps the IR's shape");
    // The operations keep their cases, expanded, for those that list them.
    for o in &mut m.operations {
        for c in &mut o.cases {
            c.condition = c.condition.as_ref().map(|e| replace(e, &bodies));
            c.result = c.result.as_ref().map(|e| replace(e, &bodies));
        }
    }
    m
}

/// The cases of an operation that always gives a result, as one value:
/// `(A if C, B if D, otherwise E)`.
fn body(o: &Operation) -> Option<Expr> {
    if o.refuses || o.cases.is_empty() || o.measure.is_some() {
        return None;
    }
    let mut cases = o.cases.iter().rev();
    let mut e = cases.next()?.result.clone()?;
    for c in cases {
        e = Expr::Choice {
            condition: Box::new(c.condition.clone()?),
            chosen: Box::new(c.result.clone()?),
            other: Box::new(e),
        };
    }
    Some(e)
}

fn replace(e: &Expr, bodies: &[(String, Vec<String>, Expr)]) -> Expr {
    let json = serde_json::to_value(e).expect("the IR serializes");
    serde_json::from_value(expand_json(json, bodies)).expect("expansion keeps the IR's shape")
}

fn mentions_invoke(v: &serde_json::Value) -> bool {
    use serde_json::Value as J;
    match v {
        J::Object(map) => map.contains_key("Invoke") || map.values().any(mentions_invoke),
        J::Array(items) => items.iter().any(mentions_invoke),
        _ => false,
    }
}

/// Every `{"Invoke": {...}}` in a JSON tree replaced by the operation's
/// body, its arguments (expanded first) put for its parameters.
fn expand_json(v: serde_json::Value, bodies: &[(String, Vec<String>, Expr)]) -> serde_json::Value {
    use serde_json::Value as J;
    match v {
        J::Object(map) => {
            let map: serde_json::Map<String, J> = map
                .into_iter()
                .map(|(k, v)| (k, expand_json(v, bodies)))
                .collect();
            if map.len() == 1
                && let Some(J::Object(inner)) = map.get("Invoke")
                && let Some(J::String(id)) = inner.get("operation")
                && let Some((_, params, body)) = bodies.iter().find(|(o, _, _)| o == id)
            {
                let args: Vec<J> = match inner.get("args") {
                    Some(J::Array(a)) => a.clone(),
                    _ => Vec::new(),
                };
                let body = serde_json::to_value(body).expect("the IR serializes");
                return substitute(body, params, &args);
            }
            J::Object(map)
        }
        J::Array(items) => J::Array(items.into_iter().map(|v| expand_json(v, bodies)).collect()),
        other => other,
    }
}

/// `{"ParamRef": {"name": P}}` replaced by the argument of P. A body sees
/// only its parameters (`L.Body`), so no other name can be caught.
fn substitute(
    v: serde_json::Value,
    params: &[String],
    args: &[serde_json::Value],
) -> serde_json::Value {
    use serde_json::Value as J;
    match v {
        J::Object(map) => {
            if map.len() == 1
                && let Some(J::Object(inner)) = map.get("ParamRef")
                && let Some(J::String(name)) = inner.get("name")
                && let Some(k) = params.iter().position(|p| p == name)
                && let Some(a) = args.get(k)
            {
                return a.clone();
            }
            J::Object(
                map.into_iter()
                    .map(|(k, v)| (k, substitute(v, params, args)))
                    .collect(),
            )
        }
        J::Array(items) => J::Array(
            items
                .into_iter()
                .map(|v| substitute(v, params, args))
                .collect(),
        ),
        other => other,
    }
}
