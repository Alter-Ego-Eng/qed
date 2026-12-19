//! The dispatch of an event on the state, shared by the readers of Python
//! and Rust (steps 20d, 18d): each event is read state by state, its tests
//! of the state decided for each, so an `if` chain, a guard clause and a
//! `match` all become the dispatch the C lifter reads from a `switch`.

use crate::c::{Error, Ex, Result, St};

fn err<X>(line: u32, m: impl Into<String>) -> Result<X> {
    Err(Error {
        line,
        message: m.into(),
    })
}

pub(crate) fn reads_field(e: &Ex, field: &str) -> bool {
    match e {
        Ex::Field(f) => f == field,
        Ex::Un(_, x) => reads_field(x, field),
        Ex::Bin(_, l, r) => reads_field(l, field) || reads_field(r, field),
        _ => false,
    }
}

/// A condition decided for one state, or what is left of it.
pub(crate) enum Pe {
    K(bool),
    E(Ex),
}

pub(crate) fn decide(e: &Ex, state: &str, s: &str, line: u32) -> Result<Pe> {
    let is_state = |x: &Ex| matches!(x, Ex::Field(f) if f == state);
    Ok(match e {
        Ex::Bin(op, l, r) if (op == "==" || op == "!=") && (is_state(l) || is_state(r)) => {
            let other = if is_state(l) { r } else { l };
            let Ex::Name(m) = &**other else {
                return err(
                    line,
                    "the state compared with something other than one of its members",
                );
            };
            Pe::K((m == s) == (op == "=="))
        }
        Ex::Un('!', x) => match decide(x, state, s, line)? {
            Pe::K(b) => Pe::K(!b),
            Pe::E(x) => Pe::E(Ex::Un('!', Box::new(x))),
        },
        Ex::Bin(op, l, r) if op == "&&" || op == "||" => {
            let and = op == "&&";
            match (decide(l, state, s, line)?, decide(r, state, s, line)?) {
                (Pe::K(a), _) if a != and => Pe::K(a),
                (_, Pe::K(b)) if b != and => Pe::K(b),
                (Pe::K(_), x) | (x, Pe::K(_)) => x,
                (Pe::E(a), Pe::E(b)) => Pe::E(Ex::Bin(op.clone(), Box::new(a), Box::new(b))),
            }
        }
        _ if reads_field(e, state) => {
            return err(
                line,
                "the state is read other than compared with its members: not lifted yet",
            );
        }
        _ => Pe::E(e.clone()),
    })
}

/// The statements of an event for one state: its tests of the state are
/// decided. `assigned` tells whether the state was set on the way: a test
/// after that would read the new state, which the dispatch does not.
pub(crate) fn specialise(
    body: &[St],
    state: &str,
    s: &str,
    assigned: &mut bool,
    out: &mut Vec<St>,
) -> Result<()> {
    for st in body {
        match st {
            St::Assign(f, _, _) => {
                if f == state {
                    *assigned = true;
                }
                out.push(st.clone());
            }
            St::If(c, a, b, line) => {
                if *assigned && reads_field(c, state) {
                    return err(*line, "the state is tested after it is set: not lifted yet");
                }
                match decide(c, state, s, *line)? {
                    Pe::K(true) => specialise(a, state, s, assigned, out)?,
                    Pe::K(false) => {
                        if let Some(b) = b {
                            specialise(b, state, s, assigned, out)?;
                        }
                    }
                    Pe::E(c) => {
                        let (mut x, mut y) = (*assigned, *assigned);
                        let mut ta = Vec::new();
                        specialise(a, state, s, &mut x, &mut ta)?;
                        let tb = match b {
                            Some(b) => {
                                let mut tb = Vec::new();
                                specialise(b, state, s, &mut y, &mut tb)?;
                                Some(tb)
                            }
                            None => None,
                        };
                        *assigned = x || y;
                        out.push(St::If(c, ta, tb, *line));
                    }
                }
            }
            _ => out.push(st.clone()),
        }
    }
    Ok(())
}

pub(crate) fn returns_bool(body: &[St]) -> bool {
    body.iter().any(|s| match s {
        St::Return(Some(Ex::Bool(_)), _) => true,
        St::If(_, a, b, _) => returns_bool(a) || b.as_deref().is_some_and(returns_bool),
        _ => false,
    })
}

/// An event's body as a `switch` on the state: the body specialised for
/// each state, states with the same statements grouped, each ended by
/// `end` (what falling off the body returns).
pub(crate) fn dispatch(
    body: &[St],
    state: &str,
    members: &[String],
    end: &St,
    line: u32,
) -> Result<St> {
    let mut groups: Vec<(Vec<Option<String>>, Vec<St>)> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for s in members {
        let mut out = Vec::new();
        let mut assigned = false;
        specialise(body, state, s, &mut assigned, &mut out)?;
        out.push(end.clone());
        let key = format!("{out:?}");
        match keys.iter().position(|k| *k == key) {
            Some(i) => groups[i].0.push(Some(s.clone())),
            None => {
                keys.push(key);
                groups.push((vec![Some(s.clone())], out));
            }
        }
    }
    Ok(St::Switch(Ex::Field(state.to_string()), groups, line))
}
