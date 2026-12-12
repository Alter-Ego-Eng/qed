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
        | Expr::Count { .. }
        | Expr::Sum { .. } => Vec::new(),
        Expr::Unary { operand, .. } => vec![operand],
        Expr::Length { text } => vec![text],
        Expr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        Expr::Contains { text, part } => vec![text, part],
        Expr::Exists { body, .. } | Expr::ForAll { body, .. } => vec![body],
        Expr::Choice {
            condition,
            chosen,
            other,
        } => vec![condition, chosen, other],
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
    | Expr::Exists { list, .. }
    | Expr::ForAll { list, .. } = e
    {
        out.push(list);
    }
    for c in children(e) {
        collect_lists(c, out);
    }
}
