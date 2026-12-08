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
        // A problem that only follows from an empty range: fixing the range
        // fixes it; any other change here (such as a condition no value
        // meets) would be wrong.
        if d.rule != "R.RangeEmpty"
            && !(d.rule == "B.Contract" && d.message.contains("empty range"))
            && let Some((a, b)) = empty_range(&d.message)
        {
            d.hint = Some(format!(
                "this follows from the empty range \"from {a} to {b}\": write its bounds in order (\"from {b} to {a}\"); change nothing here"
            ));
            continue;
        }
        let better = match d.rule.as_str() {
            "R.EffectRange" => effect_range(model, &d.element, &d.message),
            "R.RangeEmpty" => range_empty(model, &d.element, &d.message),
            "B.Contract" if d.message.contains("empty range") => {
                range_empty(model, &d.element, &d.message)
            }
            "R.InitialRange" => initial_range(model, &d.element),
            "SM.Exclusive" => exclusive(model, &d.element, &d.message),
            "SM.Reachable" => reachable(model, &d.element),
            _ => None,
        };
        if let Some(h) = better {
            d.hint = Some(h);
        }
    }
}

/// The first `from A to B` in a message with A above B, as written.
fn empty_range(message: &str) -> Option<(String, String)> {
    let number = |w: &str| -> Option<i64> {
        match w.strip_prefix("negative ") {
            Some(n) => n.parse::<i64>().ok().map(|n| -n),
            None => w.parse().ok(),
        }
    };
    // A number as written: `12` or `negative 12`.
    let take = |t: &str| -> Option<String> {
        let (sign, rest) = match t.strip_prefix("negative ") {
            Some(r) => ("negative ", r),
            None => ("", t),
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty()).then(|| format!("{sign}{digits}"))
    };
    let mut rest = message;
    while let Some(at) = rest.find("from ") {
        let after = &rest[at + "from ".len()..];
        if let Some(a) = take(after)
            && let Some(tail) = after[a.len()..].strip_prefix(" to ")
            && let Some(b) = take(tail)
            && let (Some(x), Some(y)) = (number(&a), number(&b))
            && x > y
        {
            return Some((a, b));
        }
        rest = after;
    }
    None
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
                    // Neither side is the attribute (`the sum of the readings
                    // plus the value`): bound the whole calculation.
                    (BinaryOp::Add | BinaryOp::Sub, _, _) => {
                        let v = qed_model::tuml::value_text(&a.value).ok()?;
                        conditions.push(if *op == BinaryOp::Add {
                            format!("{v} is at most {max}")
                        } else {
                            format!("{v} is at least {min}")
                        });
                        continue;
                    }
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

/// The opposite of a part of a condition, where it has one: a comparison
/// with a number, or `there is` against `for each`.
fn opposite(e: &Expr) -> Option<Expr> {
    let neg = |op: &BinaryOp| match op {
        BinaryOp::Lt => Some(BinaryOp::Ge),
        BinaryOp::Le => Some(BinaryOp::Gt),
        BinaryOp::Gt => Some(BinaryOp::Le),
        BinaryOp::Ge => Some(BinaryOp::Lt),
        BinaryOp::Eq => Some(BinaryOp::Ne),
        BinaryOp::Ne => Some(BinaryOp::Eq),
        _ => None,
    };
    match e {
        Expr::Binary { op, lhs, rhs }
            if matches!(**lhs, Expr::IntLit { .. }) || matches!(**rhs, Expr::IntLit { .. }) =>
        {
            Some(Expr::Binary {
                op: neg(op)?,
                lhs: lhs.clone(),
                rhs: rhs.clone(),
            })
        }
        Expr::Exists { var, list, body } | Expr::ForAll { var, list, body } => {
            let Expr::Binary { op, lhs, rhs } = &**body else {
                return None;
            };
            // Under a quantifier the gate relates only orderings.
            if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
                return None;
            }
            let body = Box::new(Expr::Binary {
                op: neg(op)?,
                lhs: lhs.clone(),
                rhs: rhs.clone(),
            });
            let (var, list) = (var.clone(), list.clone());
            Some(if matches!(e, Expr::Exists { .. }) {
                Expr::ForAll { var, list, body }
            } else {
                Expr::Exists { var, list, body }
            })
        }
        _ => None,
    }
}

fn conjuncts(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Binary {
            op: BinaryOp::And,
            lhs,
            rhs,
        } => {
            let mut v = conjuncts(lhs);
            v.extend(conjuncts(rhs));
            v
        }
        _ => vec![e],
    }
}

/// `SM.Exclusive`: add to this transition the opposite of the first part of
/// its rival's condition that has one.
fn exclusive(model: &Model, element: &str, message: &str) -> Option<String> {
    let transitions = || {
        model
            .classes
            .iter()
            .filter_map(|c| c.statemachine.as_ref())
            .flat_map(|sm| &sm.transitions)
    };
    let t = transitions().find(|t| t.id == element)?;
    let rival = transitions().find(|u| {
        u.id != t.id
            && u.source == t.source
            && u.event.name == t.event.name
            && message.contains(&format!(
                "\"on {}, {} becomes {}\"",
                u.event.name,
                last_segment(&u.source),
                last_segment(&u.target)
            ))
    })?;
    let part = conjuncts(rival.guard.as_ref()?)
        .into_iter()
        .find_map(opposite)?;
    let text = qed_model::tuml::condition_text(&part).ok()?;
    Some(match &t.guard {
        None => format!("add the condition \"if {text}\" before \", then\""),
        Some(_) => {
            format!("add \"and {text}\" to its condition (in parentheses if it uses \"or\")")
        }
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

/// Whether an event is named after a state (`deliver` and `Delivered`,
/// `filter` and `Filtering`, `pause` and `Paused`).
fn named_after(event: &str, state: &str) -> bool {
    let (e, s) = (event.to_lowercase(), state.to_lowercase());
    let stem = e.strip_suffix('e').unwrap_or(&e);
    e.len() >= 4 && !e.contains(' ') && s.starts_with(stem)
}

/// A state no transition reaches: one reached from another such state
/// follows from it; otherwise, when exactly one transition has an event
/// named after the state and goes elsewhere, it is the likely one (a target
/// written wrong).
fn reachable(model: &Model, element: &str) -> Option<String> {
    let m = model
        .classes
        .iter()
        .filter_map(|c| c.statemachine.as_ref())
        .find(|m| m.states.iter().any(|s| s.id == element))?;
    let name = |id: &str| m.states.iter().find(|s| s.id == id).map(|s| s.name.clone());
    let lost = name(element)?;
    // Reached from another state, which no transition reaches either: that
    // one is the problem.
    if let Some(t) = m
        .transitions
        .iter()
        .find(|t| t.target == element && t.source != element)
    {
        let from = name(&t.source)?;
        return Some(format!(
            "this follows from {from}, which cannot be reached either (on {}, {from} becomes {lost}); change nothing here",
            t.event.name
        ));
    }
    let mut near = m
        .transitions
        .iter()
        .filter(|t| t.target != element && named_after(&t.event.name, &lost));
    let t = near.next()?;
    if near.next().is_some() {
        return None;
    }
    let (from, to) = (name(&t.source)?, name(&t.target)?);
    Some(format!(
        "in the transition on {}, write \"{from} becomes {lost}\" instead of \"{from} becomes {to}\", or add a transition that ends in {lost}",
        t.event.name
    ))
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
    fn problems_that_follow_from_an_empty_range_say_so() {
        let m = tuml::parse(M).unwrap();
        let mut d = [diag(
            "Tank.Use[Open->Open on fill]",
            "R.EffectRange",
            "the level may become anything from 1 to 20, outside its range (from 20 to negative 3)",
        )];
        concrete(&m, &mut d);
        assert_eq!(
            d[0].hint.as_deref(),
            Some(
                "this follows from the empty range \"from 20 to negative 3\": write its bounds in order (\"from negative 3 to 20\"); change nothing here"
            )
        );
        assert_eq!(empty_range("outside its range (from 0 to 1200)"), None);
        assert_eq!(
            empty_range(
                "median may give anything from 0 to 4095, but the filtered holds values from 4095 to 0"
            ),
            Some(("4095".into(), "0".into()))
        );
    }

    #[test]
    fn rivals_get_the_opposite_of_a_part_of_the_other_condition() {
        let m = tuml::parse(include_str!("../../../model/fixtures/gate/rivals.tuml")).unwrap();
        let mut d = [
            diag(
                "Tank.Use[Open->Open on fill]",
                "SM.Exclusive",
                "\"on fill, Open becomes Open\" and \"on fill, Open becomes Full\" may both be able to happen",
            ),
            diag(
                "Tank.Use[Full->Open on close]",
                "SM.Exclusive",
                "\"on close, Full becomes Open\" and \"on close, Full becomes Full\" may both be able to happen",
            ),
        ];
        concrete(&m, &mut d);
        assert_eq!(
            d[0].hint.as_deref(),
            Some(
                "add \"and the level is less than 90\" to its condition (in parentheses if it uses \"or\")"
            )
        );
        assert_eq!(
            d[1].hint.as_deref(),
            Some("add the condition \"if the level is greater than 10\" before \", then\"")
        );
    }

    #[test]
    fn an_unreachable_state_points_at_the_transition_named_after_it() {
        let m = tuml::parse(
            "Model M, version 1.\n\nAn Order has:\n  - total: integer\n\nState machine Life for an Order:\n  - states: Draft (initial), Placed, Delivered (final)\n  - on place, Draft becomes Placed\n  - on deliver, Placed becomes Draft\n",
        )
        .unwrap();
        let mut d = [diag("Order.Life.Delivered", "SM.Reachable", "unreachable")];
        concrete(&m, &mut d);
        assert_eq!(
            d[0].hint.as_deref(),
            Some(
                "in the transition on deliver, write \"Placed becomes Delivered\" instead of \"Placed becomes Draft\", or add a transition that ends in Delivered"
            )
        );
        let m = tuml::parse(
            "Model M, version 1.\n\nAn Order has:\n  - total: integer\n\nState machine Life for an Order:\n  - states: Draft (initial), Placed, Delivered (final)\n  - on deliver, Placed becomes Delivered\n",
        )
        .unwrap();
        let mut d = [diag("Order.Life.Delivered", "SM.Reachable", "unreachable")];
        concrete(&m, &mut d);
        assert_eq!(
            d[0].hint.as_deref(),
            Some(
                "this follows from Placed, which cannot be reached either (on deliver, Placed becomes Delivered); change nothing here"
            )
        );
        assert!(named_after("pause", "Paused") && named_after("sample", "Sampling"));
        assert!(!named_after("pay", "Paid") && !named_after("tick", "Running"));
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
