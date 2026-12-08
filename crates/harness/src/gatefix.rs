//! Concrete fixes for gate diagnostics. The Lean gate's hints say what kind
//! of change helps ("add a condition such as …"); for the common range
//! problems, the exact text can be computed from the model, so the hint
//! becomes the fix itself: the condition with its number, the bounds in
//! order, the initial value that fits. An LLM then repairs in one round
//! instead of guessing a number, and a person sees the answer.

use qed_model::ir::{Attribute, BinaryOp, Class, Diagnostic, Expr, Model, Parameter, Range};
use qed_model::tuml::names::{last_segment, words};

/// The diagnostics with concrete hints where one can be computed.
pub fn concrete(model: &Model, diagnostics: &mut [Diagnostic]) {
    for d in diagnostics.iter_mut() {
        let better = match d.rule.as_str() {
            "R.EffectRange" => effect_range(model, &d.element, &d.message),
            "R.RangeEmpty" => range_empty(model, &d.element, &d.message),
            "B.Contract" if d.message.contains("empty range") => {
                range_empty(model, &d.element, &d.message)
            }
            "R.InitialRange" => initial_range(model, &d.element),
            _ => None,
        };
        if let Some(h) = better {
            d.hint = Some(h);
        }
    }
}

fn attribute<'m>(model: &'m Model, id: &str) -> Option<(&'m Class, &'m Attribute)> {
    model
        .classes
        .iter()
        .find_map(|c| c.attrs.iter().find(|a| a.id == id).map(|a| (c, a)))
}

fn the(name: &str) -> String {
    format!("the {}", words(last_segment(name)))
}

/// The interval of a simple value: a number, or a parameter with a range.
fn interval(e: &Expr, params: &[Parameter]) -> Option<(i64, i64)> {
    match e {
        Expr::IntLit { value } => Some((*value, *value)),
        Expr::ParamRef { name } => params
            .iter()
            .find(|p| &p.name == name)
            .and_then(|p| p.range.as_ref())
            .map(|r| (r.min, r.max)),
        _ => None,
    }
}

/// `set the T to the T plus E` (or `minus`): the condition that keeps T in
/// its range for every E; `set the T to P`: the condition on P.
fn effect_range(model: &Model, transition: &str, message: &str) -> Option<String> {
    let t = model.classes.iter().find_map(|c| {
        c.statemachine
            .as_ref()?
            .transitions
            .iter()
            .find(|t| t.id == transition)
    })?;
    let mut conditions = Vec::new();
    for a in &t.effect {
        let Some((_, target)) = attribute(model, &a.target) else {
            continue;
        };
        let Some(Range { min, max }) = target.range else {
            continue;
        };
        let name = the(&target.name);
        // One diagnostic per attribute: its message starts with the name.
        if !message.starts_with(&format!("{name} may become")) {
            continue;
        }
        let condition = match &a.value {
            Expr::Binary { op, lhs, rhs } => {
                let own = |e: &Expr| matches!(e, Expr::AttrRef { attr } if *attr == a.target);
                let (other, op) = match (op, own(lhs), own(rhs)) {
                    (BinaryOp::Add, true, _) => (rhs, BinaryOp::Add),
                    (BinaryOp::Add, false, true) => (lhs, BinaryOp::Add),
                    (BinaryOp::Sub, true, _) => (rhs, BinaryOp::Sub),
                    _ => continue,
                };
                let Some((lo, hi)) = interval(other, &t.event.params) else {
                    // A calculation with another attribute: bound the whole
                    // value, which the gate narrows as one expression.
                    let v = qed_model::tuml::value_text(&a.value).ok()?;
                    conditions.push(match op {
                        BinaryOp::Add => format!("{v} is at most {max}"),
                        _ => format!("{v} is at least {min}"),
                    });
                    continue;
                };
                match op {
                    // T + E ≤ max for every E up to hi; T + E ≥ min for the
                    // least E.
                    BinaryOp::Add if hi > 0 => format!("{name} is at most {}", max - hi),
                    BinaryOp::Add => format!("{name} is at least {}", min - lo),
                    BinaryOp::Sub if hi > 0 => format!("{name} is at least {}", min + hi),
                    _ => format!("{name} is at most {}", max + lo),
                }
            }
            Expr::ParamRef { name: p } => {
                let (lo, hi) = interval(&a.value, &t.event.params)?;
                let p = format!("the {}", words(p));
                match (lo < min, hi > max) {
                    (true, true) => format!("{p} is at least {min} and {p} is at most {max}"),
                    (true, false) => format!("{p} is at least {min}"),
                    (false, true) => format!("{p} is at most {max}"),
                    _ => continue,
                }
            }
            _ => continue,
        };
        conditions.push(condition);
    }
    if conditions.is_empty() {
        return None;
    }
    let all = conditions.join(" and ");
    Some(match &t.guard {
        None => format!("add the condition \"if {all}\" before \", then\""),
        Some(_) => format!("add \"and {all}\" to its condition (in parentheses if it uses \"or\")"),
    })
}

/// The bounds in order: from the message (`(from 1200 to 1) is empty`) for
/// attributes and event parameters; for a contract, from its first
/// parameter or result whose range is empty.
fn range_empty(model: &Model, element: &str, message: &str) -> Option<String> {
    let order = |r: &Range| {
        (r.min > r.max)
            .then(|| format!("write the bounds in order: \"from {} to {}\"", r.max, r.min))
    };
    if let Some(op) = model
        .operations
        .iter()
        .find(|o| o.id == element || o.name == element)
    {
        return op
            .params
            .iter()
            .chain(std::iter::once(&op.result))
            .filter_map(|p| p.range.as_ref())
            .find_map(order);
    }
    let inner = message.split("(from ").nth(1)?.split(')').next()?;
    let (a, b) = inner.split_once(" to ")?;
    let num = |x: &str| -> Option<i64> {
        match x.strip_prefix("negative ") {
            Some(n) => n.parse::<i64>().ok().map(|n| -n),
            None => x.parse().ok(),
        }
    };
    order(&Range {
        min: num(a)?,
        max: num(b)?,
    })
}

fn initial_range(model: &Model, element: &str) -> Option<String> {
    let (_, a) = attribute(model, element)?;
    let r = a.range.as_ref()?;
    let Some(Expr::IntLit { value }) = a.initial else {
        return None;
    };
    if r.min > r.max {
        return None; // R.RangeEmpty says how to fix the range first.
    }
    let fit = value.clamp(r.min, r.max);
    (fit != value)
        .then(|| format!("write \"initially {fit}\", or widen the range to include {value}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qed_model::ir::Severity;
    use qed_model::tuml;

    fn diag(element: &str, rule: &str, message: &str) -> Diagnostic {
        Diagnostic {
            element: element.into(),
            rule: rule.into(),
            severity: Severity::Error,
            message: message.into(),
            hint: Some("generic".into()),
        }
    }

    const M: &str = "Model M, version 1.\n\nA Tank has:\n  - level: integer from 0 to 100, initially 120\n  - low: integer from 10 to 1, initially 5\n\nState machine Use for a Tank:\n  - states: Open (initial)\n  - on fill with amount (integer from 1 to 20), Open becomes Open, then set the level to the level plus the amount\n  - on drain with amount (integer from 1 to 30), Open becomes Open if the low is at least 1, then set the level to the level minus the amount\n  - on put with value (integer from 0 to 150), Open becomes Open, then set the level to the value\n  - on refill, Open becomes Open, then set the level to the level plus the low\n  - on spill, Open becomes Open, then set the level to the level minus the low\n";

    fn hint(element: &str, rule: &str) -> String {
        let m = tuml::parse(M).unwrap();
        let message = if rule == "R.RangeEmpty" {
            "the range of the low (from 10 to 1) is empty"
        } else if element.contains("put") {
            "the level may become anything from 0 to 150"
        } else {
            "the level may become anything"
        };
        let mut d = [diag(element, rule, message)];
        concrete(&m, &mut d);
        d[0].hint.clone().unwrap()
    }

    #[test]
    fn effect_ranges_get_their_condition() {
        assert_eq!(
            hint("Tank.Use[Open->Open on fill]", "R.EffectRange"),
            "add the condition \"if the level is at most 80\" before \", then\""
        );
        assert_eq!(
            hint("Tank.Use[Open->Open on drain]", "R.EffectRange"),
            "add \"and the level is at least 30\" to its condition (in parentheses if it uses \"or\")"
        );
        assert_eq!(
            hint("Tank.Use[Open->Open on put]", "R.EffectRange"),
            "add the condition \"if the value is at most 100\" before \", then\""
        );
    }

    #[test]
    fn calculations_with_attributes_are_bounded_whole() {
        assert_eq!(
            hint("Tank.Use[Open->Open on refill]", "R.EffectRange"),
            "add the condition \"if the level plus the low is at most 100\" before \", then\""
        );
        assert_eq!(
            hint("Tank.Use[Open->Open on spill]", "R.EffectRange"),
            "add the condition \"if the level minus the low is at least 0\" before \", then\""
        );
    }

    #[test]
    fn bounds_and_initial_values() {
        assert_eq!(
            hint("Tank.low", "R.RangeEmpty"),
            "write the bounds in order: \"from 1 to 10\""
        );
        assert_eq!(
            hint("Tank.level", "R.InitialRange"),
            "write \"initially 100\", or widen the range to include 120"
        );
        assert_eq!(hint("Tank.level", "S.Other"), "generic");
    }
}
