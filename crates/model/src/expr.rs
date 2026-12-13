//! Walking expressions of the IR, so that every pass sees every
//! subexpression, including the conditions of quantifiers.

use crate::ir::Expr;

/// The direct subexpressions of an expression.
pub fn children(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::BoolLit { .. }
        | Expr::IntLit { .. }
        | Expr::DecimalLit { .. }
        | Expr::StringLit { .. }
        | Expr::EnumLit { .. }
        | Expr::AttrRef { .. }
        | Expr::ParamRef { .. }
        | Expr::Before { .. }
        | Expr::DerivedRef { .. }
        | Expr::Count { .. }
        | Expr::Sum { .. }
        | Expr::Extreme { .. } => Vec::new(),
        Expr::Unary { operand, .. } => vec![operand],
        Expr::Member { object, .. } => vec![object],
        Expr::Length { text } => vec![text],
        Expr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        Expr::Contains { text, part } => vec![text, part],
        Expr::Presence { value, .. } => vec![value],
        Expr::TextTest { text, .. } => vec![text],
        Expr::Reachable { value, origin, .. } => vec![value, origin],
        Expr::ElementsOf { object, body, .. } => vec![object, body],
        Expr::Exists { body, .. } | Expr::ForAll { body, .. } => vec![body],
        Expr::Distinct { filter, same, .. } => vec![filter, same],
        Expr::Choice {
            condition,
            chosen,
            other,
        } => vec![condition, chosen, other],
    }
}

/// The direct subexpressions of an expression, to change them.
pub fn children_mut(e: &mut Expr) -> Vec<&mut Expr> {
    match e {
        Expr::BoolLit { .. }
        | Expr::IntLit { .. }
        | Expr::DecimalLit { .. }
        | Expr::StringLit { .. }
        | Expr::EnumLit { .. }
        | Expr::AttrRef { .. }
        | Expr::ParamRef { .. }
        | Expr::Before { .. }
        | Expr::DerivedRef { .. }
        | Expr::Count { .. }
        | Expr::Sum { .. }
        | Expr::Extreme { .. } => Vec::new(),
        Expr::Unary { operand, .. } => vec![operand],
        Expr::Member { object, .. } => vec![object],
        Expr::Length { text } => vec![text],
        Expr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        Expr::Contains { text, part } => vec![text, part],
        Expr::Presence { value, .. } => vec![value],
        Expr::TextTest { text, .. } => vec![text],
        Expr::Reachable { value, origin, .. } => vec![value, origin],
        Expr::ElementsOf { object, body, .. } => vec![object, body],
        Expr::Exists { body, .. } | Expr::ForAll { body, .. } => vec![body],
        Expr::Distinct { filter, same, .. } => vec![filter, same],
        Expr::Choice {
            condition,
            chosen,
            other,
        } => vec![condition, chosen, other],
    }
}

/// The expression with the parameter `from` read as `to`. Binders that
/// rebind `from` are left alone.
pub fn rename_param(e: &Expr, from: &str, to: &str) -> Expr {
    let mut out = e.clone();
    rename_in(&mut out, from, to);
    out
}

fn rename_in(e: &mut Expr, from: &str, to: &str) {
    match e {
        Expr::ParamRef { name } if name == from => *name = to.to_string(),
        Expr::Exists { var, .. } | Expr::ForAll { var, .. } if var == from => {}
        Expr::ElementsOf { var, object, .. } if var == from => rename_in(object, from, to),
        Expr::Distinct { var, other, .. } if var == from || other == from => {}
        _ => {
            for c in children_mut(e) {
                rename_in(c, from, to);
            }
        }
    }
}

/// Whether the expression or any of its subexpressions satisfies `p`.
pub fn any(e: &Expr, p: &impl Fn(&Expr) -> bool) -> bool {
    p(e) || children(e).into_iter().any(|c| any(c, p))
}

/// Whether the expression uses the parameter `name`.
pub fn uses_param(e: &Expr, name: &str) -> bool {
    any(e, &|x| matches!(x, Expr::ParamRef { name: n } if n == name))
}

/// The list attributes an expression reads (aggregates and quantifiers).
pub fn lists(e: &Expr) -> Vec<&str> {
    let mut out = Vec::new();
    collect_lists(e, &mut out);
    out
}

fn collect_lists<'e>(e: &'e Expr, out: &mut Vec<&'e str>) {
    if let Expr::Count { list }
    | Expr::Sum { list }
    | Expr::Extreme { list, .. }
    | Expr::Exists { list, .. }
    | Expr::ForAll { list, .. }
    | Expr::Distinct { list, .. } = e
    {
        out.push(list);
    }
    for c in children(e) {
        collect_lists(c, out);
    }
}

/// The type of an expression of a class (its attributes, its derived values
/// and the model's enumeration values), or `None` when it has none
/// there: what a printer needs to name a derived value's type. The Lean gate
/// is the judge of typing; this follows its rules for well-typed values.
pub fn type_of(model: &crate::ir::Model, e: &Expr) -> Option<crate::ir::TypeRef> {
    use crate::ir::{BinaryOp as B, PrimType as P, TypeRef as T, UnaryOp as U};
    let prim = |prim| Some(T::PrimTypeRef { prim });
    let attr = |id: &str| {
        model
            .classes
            .iter()
            .flat_map(|c| &c.attrs)
            .find(|a| a.id == id)
    };
    match e {
        Expr::BoolLit { .. }
        | Expr::Contains { .. }
        | Expr::Presence { .. }
        | Expr::Reachable { .. }
        | Expr::TextTest { .. } => prim(P::Bool),
        Expr::Exists { .. }
        | Expr::ForAll { .. }
        | Expr::ElementsOf { .. }
        | Expr::Distinct { .. } => prim(P::Bool),
        Expr::IntLit { .. } | Expr::Count { .. } | Expr::Length { .. } => prim(P::Int),
        Expr::DecimalLit { .. } => prim(P::Decimal),
        Expr::StringLit { .. } => prim(P::String),
        Expr::EnumLit { literal } => {
            let (owner, _) = literal.rsplit_once('.')?;
            Some(T::EnumTypeRef {
                target: owner.to_string(),
            })
        }
        Expr::AttrRef { attr: a } | Expr::Before { attr: a } | Expr::Member { attr: a, .. } => {
            Some(read_type(attr(a)?))
        }
        Expr::Sum { list } | Expr::Extreme { list, .. } => Some(attr(list)?.r#type.clone()),
        Expr::ParamRef { .. } => None,
        Expr::DerivedRef { derived } => {
            let d = model
                .classes
                .iter()
                .flat_map(|c| &c.derived)
                .find(|d| &d.id == derived)?;
            type_of(model, &d.value)
        }
        Expr::Unary { op: U::Not, .. } => prim(P::Bool),
        Expr::Unary {
            op: U::Neg,
            operand,
        } => type_of(model, operand),
        Expr::Binary { op, lhs, rhs } => match op {
            B::Add | B::Sub | B::Mul => {
                let (l, r) = (type_of(model, lhs)?, type_of(model, rhs)?);
                let decimal = T::PrimTypeRef { prim: P::Decimal };
                Some(if l == decimal || r == decimal {
                    decimal
                } else {
                    l
                })
            }
            _ => prim(P::Bool),
        },
        Expr::Choice { chosen, other, .. } => {
            type_of(model, chosen).or_else(|| type_of(model, other))
        }
    }
}

/// The type of an attribute's value as a condition reads it: a reference
/// (`reference to State`) reads as the identifier of the object it names;
/// following it is navigation through associations (roadmap, step 28d).
pub fn read_type(a: &crate::ir::Attribute) -> crate::ir::TypeRef {
    if a.kind == crate::ir::AttrKind::Ref {
        crate::ir::TypeRef::PrimTypeRef {
            prim: crate::ir::PrimType::Id,
        }
    } else {
        a.r#type.clone()
    }
}

/// Whether a text has a shape: the meaning of `starts with a capital letter`,
/// `starts with a lowercase letter` and `has only letters and digits`, as
/// `QedRules` defines it in Lean: ASCII letters and digits, like the names
/// of the language.
pub fn text_shape(shape: &crate::ir::TextShape, s: &str) -> bool {
    use crate::ir::TextShape as T;
    match shape {
        T::CapitalFirst => s.chars().next().is_some_and(|c| c.is_ascii_uppercase()),
        T::LowercaseFirst => s.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
        T::LettersAndDigits => s.chars().all(|c| c.is_ascii_alphanumeric()),
    }
}
