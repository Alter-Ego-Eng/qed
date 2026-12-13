//! Operations that call themselves (`decreasing the n`, step 35b): a Rust
//! function each, its cases as an `if` chain. Other library operations are
//! expanded into their cases where they are called (`qed_model::invoke`).

use super::*;

/// Whether an expression of the model calls the operation.
fn calls(e: &qed_model::ir::Expr, op: &str) -> bool {
    qed_model::expr::any(
        e,
        &|x| matches!(x, qed_model::ir::Expr::Invoke { operation, .. } if operation == op),
    )
}

/// Whether the classes of the model call the operation: an uncalled
/// function would be a warning in the generated service.
fn called(model: &Model, op: &str) -> bool {
    model.classes.iter().any(|c| {
        c.invariants.iter().any(|i| calls(&i.expr, op))
            || c.statemachine.iter().flat_map(|m| &m.transitions).any(|t| {
                t.guard.iter().any(|g| calls(g, op))
                    || t.effect.iter().any(|a| calls(&a.value, op))
                    || t.updates
                        .iter()
                        .any(|u| u.value.iter().any(|v| calls(v, op)))
                    || t.afterwards.iter().any(|p| calls(p, op))
            })
    })
}

/// The function of an operation that calls itself, by id, with the type of
/// its result.
pub(crate) fn function(model: &Model, id: &str) -> Option<(String, Ty)> {
    let o = model
        .operations
        .iter()
        .find(|o| o.id == id && o.measure.is_some())?;
    let (_, ty) = prim_type(model, &o.result.r#type)?;
    Some((rust::ident(&rust::snake(&o.name)), ty))
}

/// Names in the body of an operation: its parameters, the model's
/// enumeration values and the operations that call themselves.
struct BodyScope<'a> {
    model: &'a Model,
    params: &'a [Parameter],
}

impl Scope for BodyScope<'_> {
    fn attr(&self, _id: &str) -> Option<(String, Ty)> {
        None
    }
    fn param(&self, name: &str) -> Option<(String, Ty)> {
        let p = self.params.iter().find(|p| p.name == name)?;
        let (_, ty) = prim_type(self.model, &p.r#type)?;
        Some((rust::ident(&rust::snake(name)), ty))
    }
    fn literal(&self, id: &str) -> Option<(String, String)> {
        let e = self
            .model
            .enums
            .iter()
            .find(|e| e.literals.iter().any(|l| l.id == id))?;
        let l = e.literals.iter().find(|l| l.id == id)?;
        Some((
            format!("{}::{}", rust::pascal(&e.name), rust::pascal(&l.name)),
            e.id.clone(),
        ))
    }
    fn call(&self, id: &str) -> Option<(String, Ty)> {
        function(self.model, id)
    }
}

/// The functions of the operations that call themselves and are called.
pub(super) fn gen_functions(view: &View<'_>) -> Result<String, CartridgeError> {
    let model = view.model;
    let mut s = String::new();
    for o in model
        .operations
        .iter()
        .filter(|o| o.measure.is_some() && called(model, &o.id))
    {
        let scope = BodyScope {
            model,
            params: &o.params,
        };
        let ty = |t: &qed_model::ir::TypeRef| {
            prim_type(model, t).map(|(t, _)| t).ok_or_else(|| {
                unsupported(&o.id, "services compute operations on values, not objects")
            })
        };
        let params = o
            .params
            .iter()
            .map(|p| {
                Ok(format!(
                    "{}: {}",
                    rust::ident(&rust::snake(&p.name)),
                    ty(&p.r#type)?
                ))
            })
            .collect::<Result<Vec<_>, CartridgeError>>()?;
        let (name, _) = function(model, &o.id).expect("an operation that calls itself");
        s.push('\n');
        s.push_str(&doc_of(&o.description, 0));
        s.push_str(&format!(
            "pub fn {name}({}) -> {} {{\n",
            params.join(", "),
            ty(&o.result.r#type)?
        ));
        let mut first = true;
        for c in &o.cases {
            let Some(result) = &c.result else {
                return Err(unsupported(
                    &o.id,
                    "an operation that calls itself never refuses",
                ));
            };
            let (value, _) = rust::expr(&o.id, result, &scope)?;
            match &c.condition {
                Some(g) => {
                    let (cond, _) = rust::expr(&o.id, g, &scope)?;
                    let head = if first { "    if" } else { " else if" };
                    s.push_str(&format!("{head} {cond} {{\n        {value}\n    }}"));
                }
                None if first => s.push_str(&format!("    {value}\n")),
                None => s.push_str(&format!(" else {{\n        {value}\n    }}\n")),
            }
            first = false;
        }
        s.push_str("}\n");
    }
    Ok(s)
}
