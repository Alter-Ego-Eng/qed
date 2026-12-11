//! Behaviour lift of hand-written embedded C (step 20a): the
//! `switch`-on-state idiom becomes a qed model, and a binding says how the
//! model maps onto the C, so that `qed conform` can run the tests derived
//! from the model on the C itself.
//!
//! The C must keep an object in a structure with one field of an
//! enumeration type, its state. A function whose first parameter points to
//! the structure and whose name ends in `init` starts an object; every
//! other such function is an event: a `switch` on the state, each `case` a
//! source state. Inside a case, every path through the `if`s is a
//! transition, its condition the conjunction of the conditions met on the
//! way (C's `else` is the negation), its effects the assignments made, each
//! read as the value before the event: an assignment that reads a field
//! assigned earlier on the path reads the value assigned, as C does. A path
//! that changes nothing and returns `false` is no transition.
//!
//! What C leaves open the model states as an **assumption**, with its
//! evidence: the range of an integer field or parameter is its C type's;
//! a field the starting function does not set starts at zero. The gate then
//! checks the model, and conformance checks the assumptions on the C.
//! Everything else is refused with its line: nothing is lifted by a guess.

pub mod c;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use c::{Ex, Func, St, Unit};
use qed_model::binding::{Assumption, Binding, EventBinding, FieldBinding, Results, StateBinding};
use qed_model::target::{StorageType, Target};

/// A refusal, at a line of a file of the C.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub file: String,
    pub line: u32,
    pub message: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for Refusal {}

type Result<T> = std::result::Result<T, Refusal>;

/// A file of the C: its name and text.
pub struct File<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

/// The model (canonical `.tuml` text) and its binding to the C.
#[derive(Debug, Clone)]
pub struct Lifted {
    pub model: String,
    pub binding: Binding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int(i64, i64),
    Bool,
}

/// The C language model (`model/targets/c.tuml`, step 20b): C's integer
/// types, their other spellings (`int` for `int32_t`) and what overflow does.
/// The Lean target gate checks it; the C cartridge reads the same model.
static C: LazyLock<Target> = LazyLock::new(|| {
    qed_model::tuml::target::parse(include_str!("../../../model/targets/c.tuml"))
        .unwrap_or_else(|e| panic!("model/targets/c.tuml: {e}"))
});

/// The C language model.
pub fn c_language() -> &'static Target {
    &C
}

/// The C integer type a name in code stands for: its name or another
/// spelling (the Lean gate's `lookup`, proved sound by `lookup_sound`).
fn c_type(ty: &str) -> Option<&'static StorageType> {
    C.types
        .iter()
        .find(|t| t.name == ty || t.spellings.iter().any(|s| s == ty))
}

/// Whether a C type's range fits the 32 signed bits a model calculates in.
fn fits(t: &StorageType) -> bool {
    t.min >= i64::from(i32::MIN) && t.max <= i64::from(i32::MAX)
}

/// How the C language model describes a type: `uint8_t (unsigned 8 bits in
/// the C language model)`.
fn described(ty: &str, t: &StorageType) -> String {
    let sign = if t.signed { "signed" } else { "unsigned" };
    if ty == t.name {
        format!("{ty} ({sign} {} bits in the C language model)", t.bits)
    } else {
        format!(
            "{ty} (read as {}, {sign} {} bits, in the C language model)",
            t.name, t.bits
        )
    }
}

/// What C does when a calculation leaves its type, from the language
/// model's facts: `unsigned overflow wraps; signed overflow is undefined`.
pub fn c_overflow() -> String {
    let words: Vec<String> = C
        .facts
        .iter()
        .filter(|f| f.unsigned_overflow.is_some() || f.signed_overflow.is_some())
        .map(qed_model::tuml::target::fact_words)
        .collect();
    words.join("; ")
}

/// Words reserved by the language: a name made of one of them could not be
/// referred to.
const RESERVED: [&str; 50] = [
    "a",
    "an",
    "the",
    "is",
    "not",
    "and",
    "or",
    "plus",
    "minus",
    "times",
    "negative",
    "to",
    "if",
    "then",
    "with",
    "set",
    "on",
    "true",
    "false",
    "of",
    "number",
    "sum",
    "length",
    "before",
    "event",
    "result",
    "refuse",
    "add",
    "clear",
    "becomes",
    "afterwards",
    "such",
    "that",
    "there",
    "for",
    "each",
    "from",
    "initially",
    "list",
    "at",
    "most",
    "least",
    "greater",
    "less",
    "than",
    "equal",
    "contains",
    "gives",
    "has",
    "nothing",
];

/// The words of a C identifier: `alarm_count`, `alarmCount` → `alarm count`.
fn words(ident: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in ident.chars() {
        if ch == '_' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && prev_lower && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        cur.push(ch.to_ascii_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn upper(words: &[String]) -> String {
    words
        .iter()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn camel(words: &[String]) -> String {
    let mut s = words.first().cloned().unwrap_or_default();
    s.push_str(&upper(&words[1.min(words.len())..]));
    s
}

/// Lower-case words of a model name, or why the identifier cannot be one.
fn name_words(ident: &str) -> std::result::Result<Vec<String>, String> {
    let w = words(ident);
    if w.is_empty() || w[0].starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("{ident} gives no name a model can use"));
    }
    if let Some(r) = w.iter().find(|x| RESERVED.contains(&x.as_str())) {
        return Err(format!(
            "{ident}: the word \"{r}\" is reserved in models; rename it in the C"
        ));
    }
    Ok(w)
}

/// The part of `names` shared by all, cut after its last `_`.
fn common_prefix(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let mut n = first.len();
    for x in names {
        n = n.min(
            first
                .bytes()
                .zip(x.bytes())
                .take_while(|(a, b)| a == b)
                .count(),
        );
    }
    let p = &first[..n];
    p.rfind('_').map_or(String::new(), |i| p[..=i].to_string())
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

struct Ctx {
    file: String,
    /// The fields of the object: C name, model words, kind.
    fields: Vec<(String, Vec<String>, Kind)>,
    state_field: String,
    /// The state constants of the C, in order, and their model names.
    states: Vec<(String, String)>,
    /// The event's parameters: C name, model words, kind.
    params: Vec<(String, Vec<String>, Kind)>,
}

impl Ctx {
    fn refuse<T>(&self, line: u32, message: impl Into<String>) -> Result<T> {
        Err(Refusal {
            file: self.file.clone(),
            line,
            message: message.into(),
        })
    }

    fn kind_of(&self, e: &Ex) -> Option<Kind> {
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
    fn value(&self, e: &Ex, line: u32) -> Result<String> {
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
                None => return self.refuse(line, format!("the object has no field {f}")),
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

    fn factor(&self, e: &Ex, line: u32) -> Result<String> {
        match e {
            Ex::Bin(o, _, _) if matches!(o.as_str(), "+" | "-") => {
                Ok(format!("({})", self.value(e, line)?))
            }
            _ => self.value(e, line),
        }
    }

    /// A condition, or its negation.
    fn cond(&self, e: &Ex, positive: bool, line: u32) -> Result<Cond> {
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
enum Cond {
    Atom(String),
    And(Vec<Cond>),
    Or(Vec<Cond>),
}

impl Cond {
    fn flatten(self) -> Cond {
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

    fn text(&self) -> String {
        match self {
            Cond::Atom(s) => s.clone(),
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
fn subst(e: &Ex, env: &[(String, Ex)]) -> Ex {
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
enum End {
    Return(Option<Ex>),
    Break,
    FellOff,
}

/// One path through a `case`: the conditions met, the assignments made (in
/// order, each with the value before the event substituted), the state
/// assigned, and how it ends.
#[derive(Debug, Clone, Default)]
struct Path {
    conds: Vec<(Ex, bool, u32)>,
    effects: Vec<(String, Ex, u32)>,
    target: Option<String>,
    end: Option<End>,
    line: u32,
}

const MAX_PATHS: usize = 512;

fn run(ctx: &Ctx, k: &[&[St]], mut path: Path, out: &mut Vec<Path>) -> Result<()> {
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
                    return ctx.refuse(*line, format!("the object has no field {f}"));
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
        St::Break(_) => {
            path.end = Some(End::Break);
            out.push(path);
            Ok(())
        }
        St::Switch(_, _, line) => ctx.refuse(*line, "a switch inside a case: not lifted yet"),
    }
}

/// What the C of an event returns.
fn results_of(f: &Func, file: &str) -> Result<Results> {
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
fn taken(ctx: &Ctx, end: &Option<Ex>, results: &Results, line: u32) -> Result<bool> {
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

/// Lift the C (headers first) into a model and its binding.
pub fn lift(files: &[File<'_>]) -> Result<Lifted> {
    let mut units: Vec<(String, Unit)> = Vec::new();
    for f in files {
        let toks = c::tokens(f.text).map_err(|e| Refusal {
            file: f.name.into(),
            line: e.line,
            message: e.message,
        })?;
        let u = c::parse(&toks).map_err(|e| Refusal {
            file: f.name.into(),
            line: e.line,
            message: e.message,
        })?;
        units.push((f.name.to_string(), u));
    }
    let source = files.last().map_or("", |f| f.name).to_string();
    let header = files
        .iter()
        .rev()
        .find(|f| f.name.ends_with(".h"))
        .map_or_else(|| source.clone(), |f| f.name.to_string());
    let enums: Vec<(&str, &c::Enum)> = units
        .iter()
        .flat_map(|(f, u)| u.enums.iter().map(move |e| (f.as_str(), e)))
        .collect();
    let enum_of = |ty: &str| enums.iter().find(|(_, e)| e.names.iter().any(|n| n == ty));
    // The object: the first structure with a field of an enumeration type.
    let (sfile, st, state_field) = units
        .iter()
        .flat_map(|(f, u)| u.structs.iter().map(move |s| (f.as_str(), s)))
        .find_map(|(f, s)| {
            s.fields
                .iter()
                .find(|x| enum_of(&x.ty).is_some())
                .map(|x| (f, s, x.clone()))
        })
        .ok_or_else(|| Refusal {
            file: source.clone(),
            line: 1,
            message: "no structure has a field of an enumeration type: the switch-on-state idiom needs one, the state".into(),
        })?;
    let (_, state_enum) = enum_of(&state_field.ty).expect("found above");
    let structure = st
        .names
        .iter()
        .find(|n| !n.starts_with("struct "))
        .or(st.names.first())
        .cloned()
        .unwrap_or_default();
    let class_words = words(
        structure
            .trim_start_matches("struct ")
            .trim_end_matches("_t")
            .trim_end_matches("_s"),
    );
    let class = upper(&class_words);
    if class.is_empty() {
        return Err(Refusal {
            file: sfile.into(),
            line: st.line,
            message: "the structure has no name a model can use".into(),
        });
    }
    let refuse_at = |file: &str, line: u32, m: String| Refusal {
        file: file.into(),
        line,
        message: m,
    };
    let mut fields = Vec::new();
    for f in &st.fields {
        if f.name == state_field.name {
            continue;
        }
        let kind = if matches!(f.ty.as_str(), "bool" | "_Bool") {
            Kind::Bool
        } else if let Some(t) = c_type(&f.ty).filter(|t| fits(t)) {
            Kind::Int(t.min, t.max)
        } else if let Some(t) = c_type(&f.ty) {
            return Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} is a {}: a fixed-size model stores integers within 32 signed bits; give it a narrower type or a range",
                    f.name,
                    described(&f.ty, t)
                ),
            ));
        } else if enum_of(&f.ty).is_some() {
            return Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} is a second enumeration: only the state is lifted from an enumeration yet",
                    f.name
                ),
            ));
        } else {
            return Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} has the type {}, which is not lifted",
                    f.name, f.ty
                ),
            ));
        };
        let w = name_words(&f.name).map_err(|m| refuse_at(sfile, f.line, m))?;
        fields.push((f.name.clone(), w, kind));
    }
    let constants: Vec<&str> = state_enum.constants.iter().map(String::as_str).collect();
    let prefix = common_prefix(&constants);
    let mut states = Vec::new();
    for k in &constants {
        let name = upper(&words(&k[prefix.len()..]));
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(refuse_at(
                sfile,
                state_enum.line,
                format!("the constant {k} gives no state name"),
            ));
        }
        states.push(((*k).to_string(), name));
    }
    // The functions of the object.
    let pointer_to = |p: &c::Param| p.pointer && st.names.contains(&p.ty);
    let funcs: Vec<(&str, &Func)> = units
        .iter()
        .flat_map(|(f, u)| u.funcs.iter().map(move |x| (f.as_str(), x)))
        .filter(|(_, f)| f.params.first().is_some_and(pointer_to))
        .collect();
    let names: Vec<&str> = funcs.iter().map(|(_, f)| f.name.as_str()).collect();
    let fprefix = common_prefix(&names);
    let (ifile, init) = funcs
        .iter()
        .find(|(_, f)| f.name.ends_with("init"))
        .copied()
        .ok_or_else(|| Refusal {
            file: source.clone(),
            line: 1,
            message: format!(
                "no function starts an object: one taking a {structure} * whose name ends in init"
            ),
        })?;
    // Initial values.
    let mut initial_state = None;
    let mut initial: Vec<(String, Ex)> = Vec::new();
    for s in &init.body {
        match s {
            St::Assign(f, e, line) if *f == state_field.name => match e {
                Ex::Name(c) if states.iter().any(|x| &x.0 == c) => initial_state = Some(c.clone()),
                _ => return Err(refuse_at(ifile, *line, "the starting function sets the state to something other than one of its constants".into())),
            },
            St::Assign(f, e @ (Ex::Num(_) | Ex::Bool(_)), _) => {
                initial.retain(|(g, _)| g != f);
                initial.push((f.clone(), e.clone()));
            }
            St::Assign(_, _, line) => {
                return Err(refuse_at(ifile, *line, "the starting function sets a field to something other than a constant".into()));
            }
            St::If(.., line) | St::Return(_, line) | St::Break(line) | St::Switch(.., line) => {
                return Err(refuse_at(ifile, *line, "the starting function does more than set fields to constants".into()));
            }
        }
    }
    let initial_state = initial_state.ok_or_else(|| {
        refuse_at(
            ifile,
            init.line,
            format!("{} does not set the state", init.name),
        )
    })?;
    let mut assumptions = Vec::new();
    let mut text = format!(
        "Model {class}, version 1.\n> Lifted from {source} by `qed translate` (step 20a). Ranges and initial\n> values the C leaves open are assumptions, marked as such below.\n\nA {class} has:\n"
    );
    if fields.is_empty() {
        return Err(refuse_at(
            sfile,
            st.line,
            "the structure has no field besides the state: not lifted yet".into(),
        ));
    }
    for (cname, w, kind) in &fields {
        let f = st
            .fields
            .iter()
            .find(|x| &x.name == cname)
            .expect("a field");
        let set = initial
            .iter()
            .find(|(g, _)| g == cname)
            .map(|(_, e)| e.clone());
        let (ty, init_text, says) = match kind {
            Kind::Bool => {
                let v = match &set {
                    Some(Ex::Bool(b)) => *b,
                    Some(Ex::Num(n)) => *n != 0,
                    _ => false,
                };
                ("boolean".to_string(), v.to_string(), None)
            }
            Kind::Int(a, b) => {
                let v = match &set {
                    Some(Ex::Num(n)) => *n,
                    _ => 0,
                };
                let range = format!(
                    "integer from {} to {}",
                    if *a < 0 {
                        format!("negative {}", a.unsigned_abs())
                    } else {
                        a.to_string()
                    },
                    b
                );
                let v = if v < 0 {
                    format!("negative {}", v.unsigned_abs())
                } else {
                    v.to_string()
                };
                (
                    range,
                    v,
                    Some(format!(
                        "the range of {}, the C type of the field {}",
                        c_type(&f.ty).map_or_else(|| f.ty.clone(), |t| described(&f.ty, t)),
                        f.name
                    )),
                )
            }
        };
        let _ = std::fmt::Write::write_fmt(
            &mut text,
            format_args!("  - {}: {ty}, initially {init_text}\n", w.join(" ")),
        );
        let mut notes = Vec::new();
        if let Some(s) = &says {
            notes.push(format!("Assumed: {s}."));
            assumptions.push(Assumption {
                element: format!("{class}.{}", camel(w)),
                says: ty.clone(),
                evidence: s.clone(),
            });
        }
        if set.is_none() {
            notes.push(format!("Assumed: initially {init_text}, as {} does not set it and the object starts zeroed.", init.name));
            assumptions.push(Assumption {
                element: format!("{class}.{}", camel(w)),
                says: format!("initially {init_text}"),
                evidence: format!(
                    "{} does not set {}; the object starts zeroed",
                    init.name, f.name
                ),
            });
        }
        if !notes.is_empty() {
            let _ =
                std::fmt::Write::write_fmt(&mut text, format_args!("    > {}\n", notes.join(" ")));
        }
    }
    let _ = std::fmt::Write::write_fmt(
        &mut text,
        format_args!(
            "\nState machine Behaviour for {} {class}:\n  - states: {}\n",
            article(&class),
            states
                .iter()
                .map(|(c, n)| if *c == initial_state {
                    format!("{n} (initial)")
                } else {
                    n.clone()
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    let mut results: Option<Results> = None;
    let mut events = Vec::new();
    let mut transitions = 0;
    for (file, f) in &funcs {
        if f.name == init.name {
            continue;
        }
        let r = results_of(f, file)?;
        if results.as_ref().is_some_and(|x| *x != r) {
            return Err(refuse_at(file, f.line, "some event functions return bool and others void: the outcome of an event must be shown alike".into()));
        }
        results = Some(r.clone());
        let ev_words =
            name_words(&f.name[fprefix.len()..]).map_err(|m| refuse_at(file, f.line, m))?;
        let mut params = Vec::new();
        for p in &f.params[1..] {
            let kind = if p.pointer {
                return Err(refuse_at(
                    file,
                    f.line,
                    format!("the parameter {} is a pointer: not lifted yet", p.name),
                ));
            } else if matches!(p.ty.as_str(), "bool" | "_Bool") {
                Kind::Bool
            } else if let Some(t) = c_type(&p.ty).filter(|t| fits(t)) {
                Kind::Int(t.min, t.max)
            } else {
                return Err(refuse_at(
                    file,
                    f.line,
                    format!(
                        "the parameter {} has the type {}, which is not lifted",
                        p.name, p.ty
                    ),
                ));
            };
            let w = name_words(&p.name).map_err(|m| refuse_at(file, f.line, m))?;
            if fields.iter().any(|x| x.1 == w) {
                return Err(refuse_at(
                    file,
                    f.line,
                    format!("the parameter {} has the name of a field", p.name),
                ));
            }
            params.push((p.name.clone(), w, kind));
        }
        let ctx = Ctx {
            file: (*file).to_string(),
            fields: fields.clone(),
            state_field: state_field.name.clone(),
            states: states.clone(),
            params: params.clone(),
        };
        let with = if params.is_empty() {
            String::new()
        } else {
            let mut ps = Vec::new();
            for (pc, w, k) in &params {
                let ty = match k {
                    Kind::Bool => "boolean".to_string(),
                    Kind::Int(a, b) => {
                        assumptions.push(Assumption {
                            element: format!("{class}.{}.{}", camel(&ev_words), camel(w)),
                            says: format!("from {a} to {b}"),
                            evidence: {
                                let ty = f
                                    .params
                                    .iter()
                                    .find(|x| x.name == *pc)
                                    .map_or_else(String::new, |x| x.ty.clone());
                                format!(
                                    "the range of {}, the C type of the parameter {pc} of {}",
                                    c_type(&ty).map_or_else(|| ty.clone(), |t| described(&ty, t)),
                                    f.name
                                )
                            },
                        });
                        format!(
                            "integer from {} to {b}",
                            if *a < 0 {
                                format!("negative {}", a.unsigned_abs())
                            } else {
                                a.to_string()
                            }
                        )
                    }
                };
                ps.push(format!("{} ({ty})", w.join(" ")));
            }
            format!(" with {}", ps.join(" and "))
        };
        // The body: a switch on the state, then what a `break` returns.
        let (groups, tail) = match f.body.split_first() {
            Some((St::Switch(Ex::Field(s), groups, _), tail)) if *s == state_field.name => {
                (groups, tail)
            }
            _ => {
                return ctx.refuse(
                    f.line,
                    format!(
                        "{} is not a switch on the state: only that idiom is lifted yet",
                        f.name
                    ),
                );
            }
        };
        let after = match tail {
            [] => None,
            [St::Return(e, _)] => e.clone(),
            [s, ..] => {
                let line = match s {
                    St::Assign(_, _, l)
                    | St::If(.., l)
                    | St::Return(_, l)
                    | St::Break(l)
                    | St::Switch(.., l) => *l,
                };
                return ctx.refuse(line, "statements after the switch other than one return");
            }
        };
        let listed: BTreeSet<&str> = groups
            .iter()
            .flat_map(|(ls, _)| ls.iter().flatten().map(String::as_str))
            .collect();
        // Source, target, conditions (any of them), effects, and the
        // conditions met by the first path (line, whether it held).
        #[allow(clippy::type_complexity)]
        let mut moves: Vec<(String, String, Vec<Cond>, Vec<String>, Vec<(u32, bool)>)> = Vec::new();
        for (gi, (labels, body)) in groups.iter().enumerate() {
            let mut sources = Vec::new();
            for l in labels {
                match l {
                    Some(c) => match states.iter().find(|s| &s.0 == c) {
                        Some(s) => sources.push(s.clone()),
                        None => return ctx.refuse(f.line, format!("case {c} is not a state")),
                    },
                    None => sources.extend(
                        states
                            .iter()
                            .filter(|s| !listed.contains(s.0.as_str()))
                            .cloned(),
                    ),
                }
            }
            let mut paths = Vec::new();
            run(
                &ctx,
                &[body.as_slice()],
                Path {
                    line: f.line,
                    ..Path::default()
                },
                &mut paths,
            )?;
            for p in paths {
                let end = match p.end.clone().expect("ended") {
                    End::Return(e) => e,
                    End::Break => after.clone(),
                    End::FellOff if gi + 1 == groups.len() => after.clone(),
                    End::FellOff => {
                        return ctx.refuse(
                            p.line,
                            "a case falls through to the next one: not lifted yet",
                        );
                    }
                };
                let took = taken(&ctx, &end, &r, p.line)?;
                let changes = !p.effects.is_empty() || p.target.is_some();
                if !took {
                    if changes {
                        return ctx.refuse(p.line, "a path changes the object and returns false: the model keeps an event's changes exactly when it is taken");
                    }
                    continue;
                }
                if r == Results::Nothing && !changes {
                    continue;
                }
                let mut cond = Vec::new();
                for (e, pos, line) in &p.conds {
                    cond.push(ctx.cond(e, *pos, *line)?);
                }
                let mut effects = Vec::new();
                for (fname, e, line) in &p.effects {
                    let w = &fields.iter().find(|x| &x.0 == fname).expect("checked").1;
                    effects.push(format!(
                        "set the {} to {}",
                        w.join(" "),
                        ctx.value(e, *line)?
                    ));
                }
                for (sc, sn) in &sources {
                    let target = p.target.as_ref().unwrap_or(sc);
                    let tn = states
                        .iter()
                        .find(|s| &s.0 == target)
                        .expect("a state")
                        .1
                        .clone();
                    // A transition is known by its source, target and event:
                    // paths between the same states are one transition,
                    // taken when any of their conditions holds, if they do
                    // the same.
                    match moves.iter_mut().find(|m| m.0 == *sn && m.1 == tn) {
                        Some(m) if m.3 == effects => m.2.push(Cond::And(cond.clone())),
                        Some(m) => {
                            // Where the two paths part: the first condition
                            // one meets and the other does not.
                            let parts =
                                m.4.iter()
                                    .zip(&p.conds)
                                    .find(|(a, b)| a.0 != b.2 || a.1 != b.1)
                                    .map_or(p.line, |(a, _)| a.0);
                            return ctx.refuse(parts, format!(
                                "the paths from {sn} to {tn} that part here do different things: a transition's effects cannot depend on a condition in a model yet; give each path its own target state"
                            ));
                        }
                        None => moves.push((
                            sn.clone(),
                            tn,
                            vec![Cond::And(cond.clone())],
                            effects.clone(),
                            p.conds.iter().map(|c| (c.2, c.1)).collect(),
                        )),
                    }
                }
            }
        }
        for (sn, tn, guards, effects, _) in &moves {
            let guard = if guards
                .iter()
                .any(|g| matches!(g, Cond::And(xs) if xs.is_empty()))
            {
                String::new()
            } else {
                format!(" if {}", Cond::Or(guards.clone()).flatten().text())
            };
            let then = if effects.is_empty() {
                String::new()
            } else {
                format!(", then {}", effects.join(" and "))
            };
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "  - on {}{with}, {sn} becomes {tn}{guard}{then}\n",
                    ev_words.join(" ")
                ),
            );
            transitions += 1;
        }
        events.push(EventBinding {
            event: camel(&ev_words),
            function: f.name.clone(),
            parameters: f.params[1..].iter().map(|p| p.ty.clone()).collect(),
        });
    }
    if transitions == 0 {
        return Err(Refusal {
            file: source.clone(),
            line: 1,
            message: "no transition was found".into(),
        });
    }
    let model = qed_model::tuml::parse(&text).map_err(|e| Refusal {
        file: source.clone(),
        line: 1,
        message: format!(
            "the lifted model does not read ({e}); this is a defect of the lifter:\n{text}"
        ),
    })?;
    let model_text = qed_model::tuml::print(&model).map_err(|e| Refusal {
        file: source.clone(),
        line: 1,
        message: format!("the lifted model does not print: {e}"),
    })?;
    Ok(Lifted {
        model: model_text,
        binding: Binding {
            model: class.clone(),
            class: class.clone(),
            header,
            source,
            structure,
            init: init.name.clone(),
            state: state_field.name.clone(),
            results: results.unwrap_or(Results::Truth),
            states: states
                .iter()
                .map(|(c, n)| StateBinding {
                    state: n.clone(),
                    constant: c.clone(),
                })
                .collect(),
            events,
            attributes: fields
                .iter()
                .map(|(c, w, _)| FieldBinding {
                    attribute: camel(w),
                    field: c.clone(),
                })
                .collect(),
            assumptions,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "typedef enum { LOCK_OPEN, LOCK_CLOSED, LOCK_BLOCKED } lock_state_t;\n\
        typedef struct { lock_state_t state; uint8_t tries; bool alarm; } lock_t;\n\
        void lock_init(lock_t *l);\nbool lock_close(lock_t *l);\nbool lock_unlock(lock_t *l, int16_t code);\n";
    const C: &str = "#include \"lock.h\"\n\
        void lock_init(lock_t *l) { l->state = LOCK_OPEN; l->tries = 0; }\n\
        bool lock_close(lock_t *l) {\n  switch (l->state) {\n  case LOCK_OPEN: l->state = LOCK_CLOSED; return true;\n  default: break;\n  }\n  return false;\n}\n\
        bool lock_unlock(lock_t *l, int16_t code) {\n  switch (l->state) {\n  case LOCK_CLOSED:\n    if (code == 42) { l->state = LOCK_OPEN; l->tries = 0; return true; }\n    else if (l->tries < 2) { l->tries++; return true; }\n    else { l->tries = l->tries + 1; l->alarm = true; l->state = LOCK_BLOCKED; return true; }\n  default: break;\n  }\n  return false;\n}\n";

    #[test]
    fn lifts_the_switch_on_state_idiom() {
        let l = lift(&[
            File {
                name: "lock.h",
                text: H,
            },
            File {
                name: "lock.c",
                text: C,
            },
        ])
        .unwrap();
        let m = &l.model;
        assert!(m.contains("A Lock has:"), "{m}");
        assert!(
            m.contains("- tries: integer from 0 to 255, initially 0"),
            "{m}"
        );
        assert!(m.contains("- alarm: boolean, initially false"), "{m}");
        assert!(m.contains("states: Open (initial), Closed, Blocked"), "{m}");
        assert!(m.contains("on close, Open becomes Closed\n"), "{m}");
        assert!(m.contains("on unlock with code (integer from negative 32768 to 32767), Closed becomes Open if the code is equal to 42, then set the tries to 0"), "{m}");
        assert!(m.contains("Closed becomes Closed if the code is not equal to 42 and the tries is less than 2, then set the tries to the tries plus 1"), "{m}");
        assert!(m.contains("Closed becomes Blocked if the code is not equal to 42 and the tries is at least 2, then set the tries to the tries plus 1 and set the alarm to true"), "{m}");
        assert_eq!(l.binding.results, Results::Truth);
        assert_eq!(l.binding.states[2].constant, "LOCK_BLOCKED");
        assert_eq!(l.binding.events[1].function, "lock_unlock");
        assert!(
            l.binding
                .assumptions
                .iter()
                .any(|a| a.element == "Lock.alarm" && a.says == "initially false")
        );
    }

    #[test]
    fn later_assignments_read_earlier_ones() {
        let c = "typedef enum { S_A } s_t;\ntypedef struct { s_t state; int8_t x; int8_t y; } o_t;\n\
            void o_init(o_t *o) { o->state = S_A; }\n\
            void o_go(o_t *o) { switch (o->state) { case S_A: if (o->x < 10) { o->x = o->x + 1; o->y = o->x; } break; } }\n";
        let l = lift(&[File {
            name: "o.c",
            text: c,
        }])
        .unwrap();
        assert!(
            l.model
                .contains("then set the x to the x plus 1 and set the y to the x plus 1"),
            "{}",
            l.model
        );
        assert_eq!(l.binding.results, Results::Nothing);
    }

    #[test]
    fn c_types_come_from_the_c_language_model() {
        let with = |ty: &str| {
            format!(
                "typedef enum {{ S_A }} s_t;\ntypedef struct {{ s_t state; {ty} x; }} o_t;\n\
                 void o_init(o_t *o) {{ o->state = S_A; o->x = 0; }}\n\
                 void o_go(o_t *o) {{ switch (o->state) {{ case S_A: if (o->x < 9) {{ o->x = o->x + 1; }} break; }} }}\n"
            )
        };
        let lifted = |ty: &str| {
            lift(&[File {
                name: "o.c",
                text: &with(ty),
            }])
        };
        // Another spelling of a type, as the C language model lists it.
        let l = lifted("unsigned char").unwrap();
        assert!(
            l.model.contains("- x: integer from 0 to 255"),
            "{}",
            l.model
        );
        assert_eq!(
            l.binding.assumptions[0].evidence,
            "the range of unsigned char (read as uint8_t, unsigned 8 bits, in the C language model), the C type of the field x"
        );
        // A type wider than a model calculates in.
        let e = lifted("unsigned int").unwrap_err();
        assert!(
            e.message.contains(
                "unsigned int (read as uint32_t, unsigned 32 bits, in the C language model)"
            ),
            "{e}"
        );
        // A type the language model does not list.
        assert!(lifted("long").is_err());
    }

    #[test]
    fn overflow_facts_come_from_the_c_language_model() {
        assert_eq!(
            c_overflow(),
            "unsigned overflow wraps; signed overflow is undefined"
        );
    }

    #[test]
    fn refusals_point_at_the_c() {
        let c = "typedef enum { S_A } s_t;\ntypedef struct { s_t state; int8_t x; } o_t;\n\
            void o_init(o_t *o) { o->state = S_A; }\n\
            void o_go(o_t *o) { switch (o->state) { case S_A: o->x = o->x / 2; break; } }\n";
        let e = lift(&[File {
            name: "o.c",
            text: c,
        }])
        .unwrap_err();
        assert_eq!((e.file.as_str(), e.line), ("o.c", 4));
        assert!(e.message.contains("operator `/`"), "{e}");
    }
}

#[cfg(test)]
mod refusals {
    use super::*;

    #[test]
    fn paths_between_the_same_states_that_differ_are_refused_where_they_part() {
        let c = "typedef enum { S_A, S_B } s_t;\ntypedef struct { s_t state; int8_t x; } o_t;\n\
            void o_init(o_t *o) { o->state = S_A; }\n\
            bool o_go(o_t *o) { switch (o->state) { case S_A:\n\
            if (o->x < 5) {\n o->x = o->x + 1;\n }\n o->state = S_B; return true;\n default: break; } return false; }\n";
        let e = lift(&[File {
            name: "o.c",
            text: c,
        }])
        .unwrap_err();
        assert_eq!(e.line, 5, "{e}");
        assert!(e.message.contains("from A to B"), "{e}");
    }

    #[test]
    fn paths_that_do_the_same_are_one_transition() {
        let c = "typedef enum { S_A, S_B } s_t;\ntypedef struct { s_t state; int8_t x; } o_t;\n\
            void o_init(o_t *o) { o->state = S_A; }\n\
            bool o_go(o_t *o, bool k) { switch (o->state) { case S_A:\n\
            if (o->x < 5 && k) { o->state = S_B; return true; }\n\
            if (o->x > 7) { o->state = S_B; return true; }\n\
            break;\n default: break; } return false; }\n";
        let l = lift(&[File {
            name: "o.c",
            text: c,
        }])
        .unwrap();
        assert!(
            l.model.contains("A becomes B if (the x is less than 5 and the k is equal to true) or ((the x is at least 5 or the k is equal to false) and the x is greater than 7)\n"),
            "{}",
            l.model
        );
    }
}
