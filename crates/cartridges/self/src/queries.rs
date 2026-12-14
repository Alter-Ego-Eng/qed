//! The queries of a metamodel (step 27): each a method of its class in Rust
//! and a function in Lean, from the same condition, with a Lean theorem that
//! says which elements it gives. qed's own code asks the model's questions
//! through them instead of writing the same filter by hand.

use super::*;
use crate::rust_rules::bare;
use qed_model::ir::Query;

/// The parts of a query the self cartridge generates: its class, its list
/// and the element's name, and its condition.
struct Shape<'m> {
    class: &'m Class,
    list: &'m Attribute,
    element: &'m str,
    condition: Option<&'m Expr>,
}

impl<'m> Meta<'m> {
    /// A query of a list of a class, without parameters, projection or
    /// ordering: what the self cartridge generates for now.
    fn shape(&self, q: &'m Query) -> Result<Shape<'m>, CartridgeError> {
        let refuse = |why: &str| Err(unsupported(&q.id, why));
        let (Some(ctx), Some(list), Some(element)) = (&q.context, &q.list, &q.element) else {
            return refuse("a metamodel has no stored objects: query a list of a class");
        };
        if !q.params.is_empty() {
            return refuse("a query of a metamodel with parameters (not generated yet)");
        }
        if q.ordering.is_some() {
            return refuse("an ordered query of a metamodel (not generated yet)");
        }
        let class = self
            .model
            .classes
            .iter()
            .find(|c| &c.name == ctx)
            .ok_or_else(|| unsupported(&q.id, "a class that is not in the metamodel"))?;
        if class.r#abstract || self.is_variant(class) {
            return refuse("a query of an abstract class or of a kind of one");
        }
        Ok(Shape {
            class,
            list: self.list_attr(class, list, &q.id)?,
            element,
            condition: q.condition.as_ref(),
        })
    }

    /// A sentence for the documentation: the query as written.
    fn sentence(q: &Query) -> Result<String, CartridgeError> {
        let text =
            qed_model::tuml::query_text(q).map_err(|e| unsupported(&q.id, &e.to_string()))?;
        let body = text.split_once(":\n  ").map_or(text.as_str(), |(_, b)| b);
        Ok(body.trim_end_matches('.').to_string())
    }

    /// Each query as a method of its class giving references to the
    /// elements of its list that meet its condition, in their order.
    pub(super) fn rust_queries(&self) -> Result<String, CartridgeError> {
        let mut s = String::new();
        for q in &self.model.queries {
            let shape = self.shape(q)?;
            let v = rust_ident(&snake(shape.element));
            let field = rust_ident(&snake(&shape.list.name));
            let chain = match shape.condition {
                Some(cond) => {
                    let cond = bare(self.rust_term(shape.class, cond, &q.id)?);
                    format!("self.{field}.iter().filter(|&{v}| {cond}).collect()")
                }
                None => format!("self.{field}.iter().collect()"),
            };
            s.push_str(&format!(
                "\n#[rustfmt::skip]\nimpl {} {{\n    /// Query \"{}\": {}.\n    pub fn {}(&self) -> Vec<&{}> {{\n        {chain}\n    }}\n}}\n",
                shape.class.name,
                qed_model::tuml::names::words(&q.name),
                Self::sentence(q)?,
                rust_ident(&snake(&q.name)),
                base_type(shape.list, true)
            ));
        }
        Ok(s)
    }

    /// Each query as a function of its class, and a theorem saying which
    /// elements it gives: those of the list that meet the condition.
    pub(super) fn lean_queries(&self) -> Result<String, CartridgeError> {
        let mut s = String::new();
        for q in &self.model.queries {
            if s.is_empty() {
                s.push_str("\n/-! ## Queries -/\n");
            }
            let shape = self.shape(q)?;
            let v = lean_ident(shape.element);
            let field = lean_ident(&shape.list.name);
            let name = format!("{}.{}", shape.class.name, lean_ident(&q.name));
            let ty = base_type(shape.list, false);
            let mut doc = format!(
                "Query \"{}\": {}.",
                qed_model::tuml::names::words(&q.name),
                Self::sentence(q)?
            );
            if let Some(d) = &q.description {
                doc.push_str("\n\n");
                doc.push_str(d);
            }
            s.push('\n');
            s.push_str(&lean_doc(&Some(doc), ""));
            match shape.condition {
                Some(cond) => {
                    let cond = self.lean_expr(shape.class, cond, &q.id)?;
                    s.push_str(&format!(
                        "def {name} (x : {}) : Array {ty} :=\n  x.{field}.filter fun {v} => decide {cond}\n\n",
                        shape.class.name
                    ));
                    s.push_str(&format!(
                        "theorem {name}_mem {{x : {}}} {{{v} : {ty}}} :\n    {v} ∈ x.{} ↔ {v} ∈ x.{field} ∧ {cond} := by\n  simp [{name}]\n",
                        shape.class.name,
                        lean_ident(&q.name)
                    ));
                }
                None => s.push_str(&format!(
                    "def {name} (x : {}) : Array {ty} :=\n  x.{field}\n",
                    shape.class.name
                )),
            }
        }
        Ok(s)
    }
}
