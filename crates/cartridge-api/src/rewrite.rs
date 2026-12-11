//! Rewrites between procedures (step 21d): what a target language lacks is
//! emulated by rewriting procedures, values and selections into forms the
//! language has, before printing. The target model chooses them
//! (`Emulated:` in `model/targets/*.tuml`); printers then translate the
//! result and decide nothing.
//!
//! **Lists unrolled** (`Rewrite::UnrolledLists`): a list of at most N is
//! stored as N values, one per position, and a count. Every reading of the
//! list becomes a reading of its positions:
//! - `the sum of L` is `(0 < count ? L[0] : 0) + … + (N-1 < count ? L[N-1] : 0)`;
//! - `there is an x of L such that C` is
//!   `(0 < count and C[x := L[0]]) or … or (N-1 < count and C[x := L[N-1]])`;
//! - `for each x of L, C` is `(0 >= count or C[x := L[0]]) and …`;
//! - adding a value stores it at the position equal to the count, then
//!   stores the count plus 1; emptying the list stores a count of 0.
//!
//! A position at or beyond the count is never read unguarded, so what it
//! holds does not matter. `qed-sim` checks the rewrite back to back with the
//! model on every model of the repository.

use std::collections::BTreeMap;

use qed_model::ir::Model;
use qed_model::procedure::{Branch, Operator, Procedures, Store, Value};
use qed_model::target::{Rewrite, Target};

use crate::CartridgeError;
use crate::bounded::unsupported;

/// The most elements of each list attribute with a maximum, by id.
pub type Capacities = BTreeMap<String, i64>;

/// The capacities of the lists of a model.
pub fn capacities(model: &Model) -> Capacities {
    model
        .classes
        .iter()
        .flat_map(|c| &c.attrs)
        .filter_map(|a| match (a.multiplicity.lower, a.multiplicity.upper) {
            (1, Some(1)) | (0, Some(1)) => None,
            (_, Some(n)) => Some((a.id.clone(), n)),
            _ => None,
        })
        .collect()
}

/// Whether the target unrolls lists.
pub fn unrolls(target: &Target) -> bool {
    target
        .emulations
        .iter()
        .any(|e| e.rewrite == Rewrite::UnrolledLists)
}

/// The target's rewrites applied to procedures, in the order it lists them.
pub fn procedures(
    model: &Model,
    target: &Target,
    mut p: Procedures,
) -> Result<Procedures, CartridgeError> {
    for e in &target.emulations {
        match e.rewrite {
            Rewrite::UnrolledLists => p = unrolled(model, p)?,
        }
    }
    Ok(p)
}

/// Procedures with their lists unrolled, whatever the target.
pub fn unrolled(model: &Model, mut p: Procedures) -> Result<Procedures, CartridgeError> {
    let caps = capacities(model);
    for m in &mut p.machines {
        for procedure in &mut m.procedures {
            for b in &mut procedure.branches {
                *b = branch(&caps, b)?;
            }
        }
    }
    Ok(p)
}

/// The target's rewrites applied to one value (a rule, a range check).
pub fn value(model: &Model, target: &Target, v: &Value) -> Value {
    let mut v = v.clone();
    for e in &target.emulations {
        match e.rewrite {
            Rewrite::UnrolledLists => v = unroll(&capacities(model), &v),
        }
    }
    v
}

fn int(value: i64) -> Value {
    Value::Constant { value }
}

fn binary(operator: Operator, left: Value, right: Value) -> Value {
    Value::Binary {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn count(list: &str) -> Value {
    Value::Count {
        list: list.to_string(),
    }
}

fn element(list: &str, position: i64) -> Value {
    Value::Element {
        list: list.to_string(),
        position,
    }
}

/// Whether position `i` holds an element: `i < count`.
pub fn held(list: &str, i: i64) -> Value {
    binary(Operator::Lt, int(i), count(list))
}

/// `parts` joined by `operator`, left to right; `empty` when there are none.
fn chain(operator: Operator, parts: Vec<Value>, empty: Value) -> Value {
    parts
        .into_iter()
        .reduce(|l, r| binary(operator.clone(), l, r))
        .unwrap_or(empty)
}

/// For each position of a list, whether its element is held and meets a
/// condition naming it `variable`: how a query of a list is answered when
/// lists are unrolled.
pub fn selection(
    caps: &Capacities,
    list: &str,
    variable: &str,
    condition: Option<&Value>,
) -> Vec<Value> {
    let n = caps.get(list).copied().unwrap_or(0);
    (0..n)
        .map(|i| match condition {
            None => held(list, i),
            Some(c) => binary(
                Operator::And,
                held(list, i),
                substitute(&unroll(caps, c), variable, &element(list, i)),
            ),
        })
        .collect()
}

/// A value with its lists unrolled.
pub fn unroll(caps: &Capacities, v: &Value) -> Value {
    let go = |x: &Value| Box::new(unroll(caps, x));
    match v {
        Value::Total { list } => {
            let n = caps.get(list).copied().unwrap_or(0);
            chain(
                Operator::Add,
                (0..n)
                    .map(|i| Value::Choice {
                        condition: Box::new(held(list, i)),
                        chosen: Box::new(element(list, i)),
                        other: Box::new(int(0)),
                    })
                    .collect(),
                int(0),
            )
        }
        Value::Exists {
            variable,
            list,
            condition,
        } => chain(
            Operator::Or,
            selection(caps, list, variable, Some(condition)),
            Value::Truth { value: false },
        ),
        Value::ForAll {
            variable,
            list,
            condition,
        } => {
            let n = caps.get(list).copied().unwrap_or(0);
            let body = unroll(caps, condition);
            chain(
                Operator::And,
                (0..n)
                    .map(|i| {
                        binary(
                            Operator::Or,
                            binary(Operator::Ge, int(i), count(list)),
                            substitute(&body, variable, &element(list, i)),
                        )
                    })
                    .collect(),
                Value::Truth { value: true },
            )
        }
        Value::Unary { operator, operand } => Value::Unary {
            operator: operator.clone(),
            operand: go(operand),
        },
        Value::Binary {
            operator,
            left,
            right,
        } => Value::Binary {
            operator: operator.clone(),
            left: go(left),
            right: go(right),
        },
        Value::Length { text } => Value::Length { text: go(text) },
        Value::Contains { text, part } => Value::Contains {
            text: go(text),
            part: go(part),
        },
        Value::Choice {
            condition,
            chosen,
            other,
        } => Value::Choice {
            condition: go(condition),
            chosen: go(chosen),
            other: go(other),
        },
        other => other.clone(),
    }
}

/// `v` with every reading of the name replaced by `by`. Quantifiers are
/// unrolled first, so no inner one rebinds the name.
fn substitute(v: &Value, name: &str, by: &Value) -> Value {
    let go = |x: &Value| Box::new(substitute(x, name, by));
    match v {
        Value::Name { name: n } if n == name => by.clone(),
        Value::Unary { operator, operand } => Value::Unary {
            operator: operator.clone(),
            operand: go(operand),
        },
        Value::Binary {
            operator,
            left,
            right,
        } => Value::Binary {
            operator: operator.clone(),
            left: go(left),
            right: go(right),
        },
        Value::Length { text } => Value::Length { text: go(text) },
        Value::Contains { text, part } => Value::Contains {
            text: go(text),
            part: go(part),
        },
        Value::Choice {
            condition,
            chosen,
            other,
        } => Value::Choice {
            condition: go(condition),
            chosen: go(chosen),
            other: go(other),
        },
        Value::Exists {
            variable,
            list,
            condition,
        } if variable != name => Value::Exists {
            variable: variable.clone(),
            list: list.clone(),
            condition: go(condition),
        },
        Value::ForAll {
            variable,
            list,
            condition,
        } if variable != name => Value::ForAll {
            variable: variable.clone(),
            list: list.clone(),
            condition: go(condition),
        },
        other => other.clone(),
    }
}

/// A branch with its lists unrolled: its values, and its updates as stores.
fn branch(caps: &Capacities, b: &Branch) -> Result<Branch, CartridgeError> {
    let mut out = b.clone();
    let u = |v: &Value| unroll(caps, v);
    out.condition = b.condition.as_ref().map(u);
    out.afterwards = b.afterwards.as_ref().map(u);
    for w in &mut out.writes {
        w.value = u(&w.value);
    }
    for c in &mut out.calls {
        c.arguments = c.arguments.iter().map(u).collect();
    }
    for (n, up) in b.updates.iter().enumerate() {
        if b.updates[..n].iter().any(|x| x.list == up.list) {
            return Err(unsupported(
                &b.transition,
                format!(
                    "changes the list {} twice in one event, which cannot be unrolled",
                    up.list
                ),
            ));
        }
        match &up.value {
            None => out.stores.push(Store {
                list: up.list.clone(),
                position: None,
                when: None,
                value: int(0),
            }),
            Some(v) => {
                let v = u(v);
                let n = caps.get(&up.list).copied().unwrap_or(0);
                for i in 0..n {
                    out.stores.push(Store {
                        list: up.list.clone(),
                        position: Some(i),
                        when: Some(binary(Operator::Eq, count(&up.list), int(i))),
                        value: v.clone(),
                    });
                }
                out.stores.push(Store {
                    list: up.list.clone(),
                    position: None,
                    when: None,
                    value: binary(Operator::Add, count(&up.list), int(1)),
                });
            }
        }
    }
    out.updates.clear();
    Ok(out)
}
