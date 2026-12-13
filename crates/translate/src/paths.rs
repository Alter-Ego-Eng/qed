//! Conditions and paths: the values and conditions of the source, and the
//! paths through a function that become transitions.

use super::*;

#[derive(Clone)]
pub(super) struct Ctx {
    pub(super) file: String,
    /// The fields of the object: C name, model words, kind.
    pub(super) fields: Vec<(String, Vec<String>, Kind)>,
    pub(super) state_field: String,
    /// The state constants of the C, in order, and their model names.
    pub(super) states: Vec<(String, String)>,
    /// The event's parameters: C name, model words, kind.
    pub(super) params: Vec<(String, Vec<String>, Kind)>,
    /// Fields outside the model, and why.
    pub(super) unlifted: Vec<(String, String)>,
}

impl Ctx {
    /// Why a field is not one of the model's.
    pub(super) fn no_field(&self, f: &str) -> String {
        match self.unlifted.iter().find(|(g, _)| g == f) {
            Some((_, why)) => format!("an event uses a field outside the model: {why}"),
            None => format!("the object has no field {f}"),
        }
    }

    pub(super) fn refuse<T>(&self, line: u32, message: impl Into<String>) -> Result<T> {
        Err(Refusal {
            file: self.file.clone(),
            line,
            message: message.into(),
        })
    }

    pub(super) fn kind_of(&self, e: &Ex) -> Option<Kind> {
        match e {
            Ex::Field(f) => self.fields.iter().find(|x| &x.0 == f).map(|x| x.2),
            Ex::Name(n) => self.params.iter().find(|x| &x.0 == n).map(|x| x.2),
            Ex::Bool(_) => Some(Kind::Bool),
            Ex::Num(_) | Ex::Un('-', _) => Some(Kind::Int(0, 0)),
            Ex::Bin(op, _, _) if matches!(op.as_str(), "+" | "-" | "*") => Some(Kind::Int(0, 0)),
            _ => None,
        }
    }

    /// A value in the model's words.
    pub(super) fn value(&self, e: &Ex, line: u32) -> Result<String> {
        Ok(match e {
            Ex::Num(n) if *n < 0 => format!("negative {}", n.unsigned_abs()),
            Ex::Num(n) => n.to_string(),
            Ex::Bool(b) => b.to_string(),
            Ex::Field(f) if *f == self.state_field => {
                return self.refuse(
                    line,
                    "the state is read outside the switch on it: not lifted yet",
                );
            }
            Ex::Field(f) => match self.fields.iter().find(|x| &x.0 == f) {
                Some((_, w, _)) => format!("the {}", w.join(" ")),
                None => return self.refuse(line, self.no_field(f)),
            },
            Ex::Name(n) => match self.params.iter().find(|x| &x.0 == n) {
                Some((_, w, _)) => format!("the {}", w.join(" ")),
                None => {
                    return self.refuse(
                        line,
                        format!("{n} is not a parameter of the event: constants and globals are not lifted yet"),
                    );
                }
            },
            Ex::Un('-', x) => format!("negative {}", self.factor(x, line)?),
            Ex::Bin(op, l, r) if matches!(op.as_str(), "+" | "-") => {
                let word = if op == "+" { "plus" } else { "minus" };
                let right = match &**r {
                    Ex::Bin(o, _, _) if matches!(o.as_str(), "+" | "-") => {
                        format!("({})", self.value(r, line)?)
                    }
                    _ => self.value(r, line)?,
                };
                format!("{} {word} {right}", self.value(l, line)?)
            }
            Ex::Bin(op, l, r) if op == "*" => {
                format!("{} times {}", self.factor(l, line)?, self.factor(r, line)?)
            }
            _ => {
                return self.refuse(line, "a condition used as a value: not lifted yet");
            }
        })
    }

    pub(super) fn factor(&self, e: &Ex, line: u32) -> Result<String> {
        match e {
            Ex::Bin(o, _, _) if matches!(o.as_str(), "+" | "-") => {
                Ok(format!("({})", self.value(e, line)?))
            }
            _ => self.value(e, line),
        }
    }

    /// The range of a field or parameter read alone.
    pub(super) fn range(&self, e: &Ex) -> Option<(i64, i64)> {
        match e {
            Ex::Field(_) | Ex::Name(_) => match self.kind_of(e) {
                Some(Kind::Int(a, b)) => Some((a, b)),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value of `l op r` when the range of one side decides it.
    pub(super) fn decided(&self, op: &str, l: &Ex, r: &Ex) -> Option<bool> {
        let (var, k, flip) = match (l, r) {
            (_, Ex::Num(k)) => (self.range(l)?, *k, false),
            (Ex::Num(k), _) => (self.range(r)?, *k, true),
            _ => return None,
        };
        let holds = |v: i64| {
            let (a, b) = if flip { (k, v) } else { (v, k) };
            match op {
                "==" => a == b,
                "!=" => a != b,
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                _ => a >= b,
            }
        };
        // Order comparisons are monotone, so the ends decide them; an
        // equality only when the range is one value.
        let (lo, hi) = var;
        let monotone = !matches!(op, "==" | "!=") || lo == hi;
        (monotone && holds(lo) == holds(hi)).then(|| holds(lo))
    }

    /// A condition, or its negation.
    pub(super) fn cond(&self, e: &Ex, positive: bool, line: u32) -> Result<Cond> {
        Ok(match e {
            Ex::Un('!', x) => self.cond(x, !positive, line)?,
            Ex::Bin(op, l, r) if op == "&&" || op == "||" => {
                let (a, b) = (self.cond(l, positive, line)?, self.cond(r, positive, line)?);
                if (op == "&&") == positive {
                    Cond::And(vec![a, b])
                } else {
                    Cond::Or(vec![a, b])
                }
            }
            Ex::Bin(op, l, r) if matches!(op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") => {
                let rel = match (op.as_str(), positive) {
                    ("==", true) | ("!=", false) => "equal to",
                    ("!=", true) | ("==", false) => "not equal to",
                    ("<", true) | (">=", false) => "less than",
                    (">=", true) | ("<", false) => "at least",
                    (">", true) | ("<=", false) => "greater than",
                    _ => "at most",
                };
                if let (Some(Kind::Bool), Some(Kind::Int(..)))
                | (Some(Kind::Int(..)), Some(Kind::Bool)) = (self.kind_of(l), self.kind_of(r))
                {
                    return self.refuse(line, "a boolean compared with an integer");
                }
                // Decided by the range of a field or parameter (as an
                // `assert` that bounds a parameter is): the gate keeps
                // every value in its range.
                if let Some(b) = self.decided(op, l, r) {
                    return Ok(Cond::Const(b == positive));
                }
                Cond::Atom(format!(
                    "{} is {rel} {}",
                    self.value(l, line)?,
                    self.value(r, line)?
                ))
            }
            Ex::Bool(_) => {
                return self.refuse(line, "a condition that is always true or always false");
            }
            _ => match self.kind_of(e) {
                Some(Kind::Bool) => {
                    Cond::Atom(format!("{} is equal to {positive}", self.value(e, line)?))
                }
                Some(Kind::Int(..)) => Cond::Atom(format!(
                    "{} is {} 0",
                    self.value(e, line)?,
                    if positive { "not equal to" } else { "equal to" }
                )),
                None => return self.refuse(line, "a condition that is not read"),
            },
        })
    }
}

/// A condition as the model writes it: `and` and `or` never mixed without
/// parentheses.
#[derive(Debug, Clone)]
pub(super) enum Cond {
    /// Decided by the ranges: dropped from the guard.
    Const(bool),
    Atom(String),
    And(Vec<Cond>),
    Or(Vec<Cond>),
}

impl Cond {
    /// Without its decided parts: `Const` only if the whole is decided.
    pub(super) fn simplify(self) -> Cond {
        match self {
            Cond::And(xs) => {
                let mut out = Vec::new();
                for x in xs.into_iter().map(Cond::simplify) {
                    match x {
                        Cond::Const(true) => {}
                        Cond::Const(false) => return Cond::Const(false),
                        x => out.push(x),
                    }
                }
                if out.is_empty() {
                    Cond::Const(true)
                } else {
                    Cond::And(out)
                }
            }
            Cond::Or(xs) => {
                let mut out = Vec::new();
                for x in xs.into_iter().map(Cond::simplify) {
                    match x {
                        Cond::Const(false) => {}
                        Cond::Const(true) => return Cond::Const(true),
                        x => out.push(x),
                    }
                }
                if out.is_empty() {
                    Cond::Const(false)
                } else {
                    Cond::Or(out)
                }
            }
            a => a,
        }
    }

    pub(super) fn flatten(self) -> Cond {
        match self {
            Cond::And(xs) => Cond::And(
                xs.into_iter()
                    .map(Cond::flatten)
                    .flat_map(|x| match x {
                        Cond::And(ys) => ys,
                        x => vec![x],
                    })
                    .collect(),
            ),
            Cond::Or(xs) => Cond::Or(
                xs.into_iter()
                    .map(Cond::flatten)
                    .flat_map(|x| match x {
                        Cond::Or(ys) => ys,
                        x => vec![x],
                    })
                    .collect(),
            ),
            a => a,
        }
    }

    pub(super) fn text(&self) -> String {
        match self {
            Cond::Atom(s) => s.clone(),
            Cond::Const(b) => b.to_string(),
            Cond::And(xs) if xs.len() == 1 => xs[0].text(),
            Cond::Or(xs) if xs.len() == 1 => xs[0].text(),
            Cond::And(xs) => xs
                .iter()
                .map(|x| match x {
                    Cond::Or(_) => format!("({})", x.text()),
                    _ => x.text(),
                })
                .collect::<Vec<_>>()
                .join(" and "),
            Cond::Or(xs) => xs
                .iter()
                .map(|x| match x {
                    Cond::And(_) => format!("({})", x.text()),
                    _ => x.text(),
                })
                .collect::<Vec<_>>()
                .join(" or "),
        }
    }
}

/// Replace each field read by the value it was given earlier on the path.
pub(super) fn subst(e: &Ex, env: &[(String, Ex)]) -> Ex {
    match e {
        Ex::Field(f) => env
            .iter()
            .find(|(g, _)| g == f)
            .map_or_else(|| e.clone(), |(_, v)| v.clone()),
        Ex::Un(o, x) => Ex::Un(*o, Box::new(subst(x, env))),
        Ex::Bin(o, l, r) => Ex::Bin(o.clone(), Box::new(subst(l, env)), Box::new(subst(r, env))),
        _ => e.clone(),
    }
}

/// How a path through an event function ends.
#[derive(Debug, Clone)]
pub(super) enum End {
    Return(Option<Ex>),
    Break,
    FellOff,
    Raise,
}

/// One path through a `case`: the conditions met, the assignments made (in
/// order, each with the value before the event substituted), the state
/// assigned, and how it ends.
#[derive(Debug, Clone, Default)]
pub(super) struct Path {
    pub(super) conds: Vec<(Ex, bool, u32)>,
    pub(super) effects: Vec<(String, Ex, u32)>,
    pub(super) target: Option<String>,
    pub(super) end: Option<End>,
    pub(super) line: u32,
}

pub(super) const MAX_PATHS: usize = 512;

pub(super) fn run(ctx: &Ctx, k: &[&[St]], mut path: Path, out: &mut Vec<Path>) -> Result<()> {
    let Some(pos) = k.iter().position(|s| !s.is_empty()) else {
        path.end = Some(End::FellOff);
        out.push(path);
        return Ok(());
    };
    if out.len() > MAX_PATHS {
        return ctx.refuse(path.line, "too many paths through the event function");
    }
    let (first, rest) = k[pos].split_first().expect("not empty");
    let mut k2: Vec<&[St]> = vec![rest];
    k2.extend_from_slice(&k[pos + 1..]);
    match first {
        St::Assign(f, e, line) => {
            path.line = *line;
            if *f == ctx.state_field {
                match e {
                    Ex::Name(c) if ctx.states.iter().any(|s| &s.0 == c) => {
                        path.target = Some(c.clone());
                    }
                    _ => {
                        return ctx.refuse(
                            *line,
                            "the state is set to something other than one of its constants",
                        );
                    }
                }
            } else {
                if !ctx.fields.iter().any(|x| &x.0 == f) {
                    return ctx.refuse(*line, ctx.no_field(f));
                }
                let env: Vec<(String, Ex)> = path
                    .effects
                    .iter()
                    .map(|(a, b, _)| (a.clone(), b.clone()))
                    .collect();
                let v = subst(e, &env);
                match path.effects.iter_mut().find(|(g, _, _)| g == f) {
                    Some(x) => {
                        x.1 = v;
                        x.2 = *line;
                    }
                    None => path.effects.push((f.clone(), v, *line)),
                }
            }
            run(ctx, &k2, path, out)
        }
        St::If(c, then, other, line) => {
            let env: Vec<(String, Ex)> = path
                .effects
                .iter()
                .map(|(a, b, _)| (a.clone(), b.clone()))
                .collect();
            let c = subst(c, &env);
            let mut yes = path.clone();
            yes.conds.push((c.clone(), true, *line));
            let mut ky: Vec<&[St]> = vec![then.as_slice()];
            ky.extend_from_slice(&k2);
            run(ctx, &ky, yes, out)?;
            let mut no = path;
            no.conds.push((c, false, *line));
            let mut kn: Vec<&[St]> = vec![other.as_deref().unwrap_or(&[])];
            kn.extend_from_slice(&k2);
            run(ctx, &kn, no, out)
        }
        St::Return(e, line) => {
            path.line = *line;
            path.end = Some(End::Return(e.clone()));
            out.push(path);
            Ok(())
        }
        St::Raise(line) => {
            path.line = *line;
            path.end = Some(End::Raise);
            out.push(path);
            Ok(())
        }
        St::Break(_) => {
            path.end = Some(End::Break);
            out.push(path);
            Ok(())
        }
        St::Switch(_, _, line) => ctx.refuse(*line, "a switch inside a case: not lifted yet"),
    }
}

/// What the C of an event returns.
pub(super) fn results_of(f: &Func, file: &str) -> Result<Results> {
    match f.ret.as_str() {
        "bool" | "_Bool" => Ok(Results::Truth),
        "void" => Ok(Results::Nothing),
        other => Err(Refusal {
            file: file.into(),
            line: f.line,
            message: format!(
                "{} returns {other}: only event functions returning bool (taken or not) or void are lifted",
                f.name
            ),
        }),
    }
}

/// Whether a path's end means the event was taken.
pub(super) fn taken(ctx: &Ctx, end: &Option<Ex>, results: &Results, line: u32) -> Result<bool> {
    match (results, end) {
        (Results::Nothing, None) => Ok(true),
        (Results::Truth, Some(Ex::Bool(b))) => Ok(*b),
        (Results::Truth, Some(Ex::Num(n))) => Ok(*n != 0),
        _ => ctx.refuse(
            line,
            "a return value other than true or false (or nothing, in a void function)",
        ),
    }
}
