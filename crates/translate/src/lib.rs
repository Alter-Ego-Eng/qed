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
pub mod python;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use c::{Ex, Func, St, Unit};
use qed_model::binding::{Assumption, Binding, EventBinding, FieldBinding, Results, StateBinding};
use qed_model::target::{Idiom, StorageType, Target};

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
    /// What stays outside the model: functions, methods and classes of the
    /// source that are not part of the object's state machine.
    pub outside: Vec<String>,
    /// Choices of the lifter a reviewer should see (names it gave).
    pub choices: Vec<String>,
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

/// Whether a word is reserved: by the parser (`qed_model::tuml::syntax::RESERVED`,
/// so that words the language reserves later are covered), or here, where
/// more words are kept out of names so that sentences stay easy to read.
fn reserved(w: &str) -> bool {
    RESERVED.contains(&w) || qed_model::tuml::syntax::RESERVED.contains(&w)
}

/// Words kept out of names besides the parser's reserved words.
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
/// Words reserved in models are left out (`is_alive` is `alive`); see
/// [`renamed`].
fn name_words(ident: &str) -> std::result::Result<Vec<String>, String> {
    let all = words(ident);
    if all.is_empty() || all[0].starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("{ident} gives no name a model can use"));
    }
    let w: Vec<String> = all.iter().filter(|x| !reserved(x)).cloned().collect();
    if w.is_empty() || w[0].starts_with(|c: char| c.is_ascii_digit()) {
        let r = all.iter().find(|x| reserved(x)).cloned();
        return Err(format!(
            "{ident}: the word \"{}\" is reserved in models, and without it no name is left; rename it in the source",
            r.unwrap_or_default()
        ));
    }
    Ok(w)
}

/// The choice to record when [`name_words`] left reserved words out of
/// the name of `what` (`the event function is_alive`).
fn renamed(what: &str, ident: &str, w: &[String]) -> Option<String> {
    let all = words(ident);
    let left: Vec<&String> = all.iter().filter(|x| !w.contains(x)).collect();
    if left.is_empty() {
        return None;
    }
    let quoted: Vec<String> = left.iter().map(|x| format!("\"{x}\"")).collect();
    Some(format!(
        "{what} `{ident}` is named `{}` in the model: {} reserved in models",
        w.join(" "),
        if quoted.len() == 1 {
            format!("{} is", quoted[0])
        } else {
            format!("{} are", and_list(&quoted))
        }
    ))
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

#[derive(Clone)]
struct Ctx {
    file: String,
    /// The fields of the object: C name, model words, kind.
    fields: Vec<(String, Vec<String>, Kind)>,
    state_field: String,
    /// The state constants of the C, in order, and their model names.
    states: Vec<(String, String)>,
    /// The event's parameters: C name, model words, kind.
    params: Vec<(String, Vec<String>, Kind)>,
    /// Fields outside the model, and why.
    unlifted: Vec<(String, String)>,
}

impl Ctx {
    /// Why a field is not one of the model's.
    fn no_field(&self, f: &str) -> String {
        match self.unlifted.iter().find(|(g, _)| g == f) {
            Some((_, why)) => format!("an event uses a field outside the model: {why}"),
            None => format!("the object has no field {f}"),
        }
    }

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

    fn factor(&self, e: &Ex, line: u32) -> Result<String> {
        match e {
            Ex::Bin(o, _, _) if matches!(o.as_str(), "+" | "-") => {
                Ok(format!("({})", self.value(e, line)?))
            }
            _ => self.value(e, line),
        }
    }

    /// The range of a field or parameter read alone.
    fn range(&self, e: &Ex) -> Option<(i64, i64)> {
        match e {
            Ex::Field(_) | Ex::Name(_) => match self.kind_of(e) {
                Some(Kind::Int(a, b)) => Some((a, b)),
                _ => None,
            },
            _ => None,
        }
    }

    /// The value of `l op r` when the range of one side decides it.
    fn decided(&self, op: &str, l: &Ex, r: &Ex) -> Option<bool> {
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
enum Cond {
    /// Decided by the ranges: dropped from the guard.
    Const(bool),
    Atom(String),
    And(Vec<Cond>),
    Or(Vec<Cond>),
}

impl Cond {
    /// Without its decided parts: `Const` only if the whole is decided.
    fn simplify(self) -> Cond {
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
    Raise,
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
    let idiom = |i: Idiom| C.idioms.iter().any(|u| u.idiom == i);
    let mut constants = Vec::new();
    for f in files {
        let toks = c::tokens(f.text).map_err(|e| Refusal {
            file: f.name.into(),
            line: e.line,
            message: e.message,
        })?;
        // Idioms are read only as the C language model's catalogue says.
        if !idiom(Idiom::CompoundAssignments)
            && let Some(t) = toks.iter().find(
                |t| matches!(&t.t, c::Tok::Op(o) if ["++", "--", "+=", "-="].contains(&o.as_str())),
            )
        {
            return Err(Refusal {
                file: f.name.into(),
                line: t.line,
                message: "a compound assignment, which the C language model does not list as an idiom: write the assignment in full".into(),
            });
        }
        if idiom(Idiom::NamedConstants) {
            constants.extend(c::defines(f.text));
        }
        let u = c::parse(&toks).map_err(|e| Refusal {
            file: f.name.into(),
            line: e.line,
            message: e.message,
        })?;
        units.push((f.name.to_string(), u));
    }
    // Named constants stand for their numbers (an idiom of the catalogue).
    for (_, u) in &mut units {
        for f in &mut u.funcs {
            let params = f.params.clone();
            c::substitute(&mut f.body, &constants, &params);
        }
    }
    let source = files.last().map_or("", |f| f.name).to_string();
    let header = files
        .iter()
        .rev()
        .find(|f| f.name.ends_with(".h"))
        .map_or_else(|| source.clone(), |f| f.name.to_string());
    let is_enum = |t: &str| {
        units
            .iter()
            .any(|(_, u)| u.enums.iter().any(|e| e.names.iter().any(|n| n == t)))
    };
    let refuse_at = |file: &str, line: u32, m: String| Refusal {
        file: file.into(),
        line,
        message: m,
    };
    // Ranges come from the C types, as the C language model gives them.
    let field = |sfile: &str, f: &c::Field| -> Result<(Kind, Option<String>)> {
        if matches!(f.ty.as_str(), "bool" | "_Bool") {
            Ok((Kind::Bool, None))
        } else if let Some(t) = c_type(&f.ty).filter(|t| fits(t)) {
            Ok((
                Kind::Int(t.min, t.max),
                Some(format!(
                    "the range of {}, the C type of the field {}",
                    described(&f.ty, t),
                    f.name
                )),
            ))
        } else if let Some(t) = c_type(&f.ty) {
            Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} is a {}: a fixed-size model stores integers within 32 signed bits; give it a narrower type or a range",
                    f.name,
                    described(&f.ty, t)
                ),
            ))
        } else if is_enum(&f.ty) {
            Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} is a second enumeration: only the state is lifted from an enumeration yet",
                    f.name
                ),
            ))
        } else {
            Err(refuse_at(
                sfile,
                f.line,
                format!(
                    "the field {} has the type {}, which is not lifted",
                    f.name, f.ty
                ),
            ))
        }
    };
    let param = |file: &str, f: &Func, p: &c::Param| -> Result<(Kind, Option<String>)> {
        if p.pointer {
            Err(refuse_at(
                file,
                f.line,
                format!("the parameter {} is a pointer: not lifted yet", p.name),
            ))
        } else if matches!(p.ty.as_str(), "bool" | "_Bool") {
            Ok((Kind::Bool, None))
        } else if let Some(t) = c_type(&p.ty).filter(|t| fits(t)) {
            Ok((
                Kind::Int(t.min, t.max),
                Some(format!(
                    "the range of {}, the C type of the parameter {} of {}",
                    described(&p.ty, t),
                    p.name,
                    f.name
                )),
            ))
        } else {
            Err(refuse_at(
                file,
                f.line,
                format!(
                    "the parameter {} has the type {}, which is not lifted",
                    p.name, p.ty
                ),
            ))
        }
    };
    lift_units(
        &units,
        source,
        header,
        &Typing {
            language: "C",
            step: "20a",
            field: &field,
            param: &param,
        },
    )
}

/// The Python language model (`model/targets/python.tuml`, step 20d):
/// typing is dynamic and integers are unbounded, so types and ranges come
/// from evidence; its idiom catalogue says what the lifter reads.
static PYTHON: LazyLock<Target> = LazyLock::new(|| {
    qed_model::tuml::target::parse(include_str!("../../../model/targets/python.tuml"))
        .unwrap_or_else(|e| panic!("model/targets/python.tuml: {e}"))
});

/// The Python language model.
pub fn python_language() -> &'static Target {
    &PYTHON
}

/// Lift a Python module (step 20d): the class in the state idiom becomes a
/// model and a binding. Python names have no types and its integers no
/// bounds, so each type and range is proposed from evidence (annotations,
/// the values the code gives, the comparisons it makes) and stated as an
/// assumption, which the gate and conformance on the Python then check.
pub fn lift_python(files: &[File<'_>]) -> Result<Lifted> {
    let f = files.last().ok_or_else(|| Refusal {
        file: String::new(),
        line: 1,
        message: "no Python file".into(),
    })?;
    let refuse = |line: u32, message: String| Refusal {
        file: f.name.into(),
        line,
        message,
    };
    let listed = |i: Idiom| PYTHON.idioms.iter().any(|u| u.idiom == i);
    if !listed(Idiom::CompoundAssignments)
        && let Some(line) = python::compound_at(f.text)
    {
        return Err(refuse(line, "a compound assignment, which the Python language model does not list as an idiom: write the assignment in full".into()));
    }
    let module = python::parse(f.text).map_err(|e| refuse(e.line, e.message))?;
    let low = python::lower(&module, listed(Idiom::NamedConstants))
        .map_err(|e| refuse(e.line, e.message))?;
    let ev = python::evidence(&low);
    let initial = |field: &str| {
        low.init.body.iter().rev().find_map(|s| match s {
            St::Assign(g, e, _) if g == field => Some(e.clone()),
            _ => None,
        })
    };
    let resolve = |key: &str,
                   ann: &str,
                   start: Option<Ex>,
                   field: bool,
                   line: u32,
                   what: &str|
     -> Result<(Kind, Option<String>)> {
        let none = python::Evidence::default();
        let e = ev.get(key).unwrap_or(&none);
        let linked = |k: &str| ev.get(k).unwrap_or(&none);
        let ann = ann.trim();
        let int_why = e.integer.first().cloned().or(match &start {
            Some(Ex::Num(n)) => Some(format!("initially {n}")),
            _ => None,
        });
        let bool_why = e.boolean.first().cloned().or(match &start {
            Some(Ex::Bool(b)) => Some(format!("initially {}", if *b { "True" } else { "False" })),
            _ => None,
        });
        let (kind_int, why) = match ann {
            "int" => (true, "annotated int".to_string()),
            "bool" => (false, "annotated bool".to_string()),
            "" => match (int_why, bool_why) {
                (Some(i), Some(b)) => {
                    return Err(refuse(
                        line,
                        format!("{what} is used both as an integer ({i}) and as a boolean ({b})"),
                    ));
                }
                (Some(i), None) => (true, i),
                (None, Some(b)) => (false, b),
                (None, None) => {
                    // The kind of what it is stored in, or stores.
                    let from = e.links.iter().find_map(|k| {
                        let l = linked(k);
                        if !l.integer.is_empty() {
                            Some((true, format!("stored with {k}, an integer")))
                        } else if !l.boolean.is_empty() {
                            Some((false, format!("stored with {k}, a boolean")))
                        } else {
                            None
                        }
                    });
                    from.ok_or_else(|| {
                        refuse(
                            line,
                            format!("nothing in the code shows the type of {what}: annotate it (int or bool)"),
                        )
                    })?
                }
            },
            other => {
                return Err(refuse(
                    line,
                    format!("{what} is annotated {other}: only int and bool are lifted yet"),
                ));
            }
        };
        if !kind_int {
            return Ok((Kind::Bool, Some(why)));
        }
        let mut values = e.values.clone();
        if let Some(Ex::Num(n)) = start {
            values.insert(n);
        }
        // A field takes the values of the parameters stored in it; a
        // parameter compared with fewer than two values, those of the
        // field it is stored in.
        if field || values.len() < 2 {
            for k in &e.links {
                values.extend(linked(k).values.iter().copied());
            }
        }
        if !field && values.len() < 2 {
            let seen = if values.is_empty() {
                "with no number".to_string()
            } else {
                format!(
                    "only with {}",
                    and_list(&values.iter().map(i64::to_string).collect::<Vec<_>>())
                )
            };
            return Err(refuse(
                line,
                format!(
                    "{what} is compared {seen}: Python integers have no bound, so state both limits (as `assert 0 <= x <= 10`)"
                ),
            ));
        }
        let (Some(&lo), Some(&hi)) = (values.first(), values.last()) else {
            return Err(refuse(
                line,
                format!("no value in the code bounds {what}: Python integers have no bound"),
            ));
        };
        if lo < i64::from(i32::MIN) || hi > i64::from(i32::MAX) {
            return Err(refuse(
                line,
                format!(
                    "{what} takes values from {lo} to {hi}: a fixed-size model stores integers within 32 signed bits"
                ),
            ));
        }
        let list: Vec<String> = values.iter().map(i64::to_string).collect();
        Ok((
            Kind::Int(lo, hi),
            Some(format!(
                "{why}; Python integers have no bound, so the range is that of the values the code gives or compares it with ({})",
                list.join(", ")
            )),
        ))
    };
    let field = |_: &str, x: &c::Field| {
        resolve(
            &x.name,
            &x.ty,
            initial(&x.name),
            true,
            x.line,
            &format!("the field {}", x.name),
        )
    };
    let param = |_: &str, func: &Func, p: &c::Param| {
        resolve(
            &format!("{}.{}", func.name, p.name),
            &p.ty,
            None,
            false,
            func.line,
            &format!("the parameter {} of {}", p.name, func.name),
        )
    };
    let mut lifted = lift_units(
        &[(f.name.to_string(), low.unit.clone())],
        f.name.to_string(),
        f.name.to_string(),
        &Typing {
            language: "Python",
            step: "20d",
            field: &field,
            param: &param,
        },
    )?;
    for st in &mut lifted.binding.states {
        st.constant = format!("{}.{}", low.state_enum, st.constant);
    }
    // The lowering knows which methods and classes it left out; the back
    // end saw only the object.
    let mut outside = low.outside.clone();
    outside.append(&mut lifted.outside);
    lifted.outside = outside;
    Ok(lifted)
}

/// A kind, and the evidence for it (and for its range) when it is an
/// assumption.
type Typed = (Kind, Option<String>);

/// What a front end knows of its language: its name, and the kind of each
/// field and parameter with the evidence for its range.
struct Typing<'a> {
    language: &'static str,
    step: &'static str,
    field: &'a dyn Fn(&str, &c::Field) -> Result<Typed>,
    param: &'a dyn Fn(&str, &Func, &c::Param) -> Result<Typed>,
}

/// The back end shared by the front ends: the object, its state machine,
/// the paths of each event, the split of reused fields, and the model.
fn lift_units(
    units: &[(String, Unit)],
    source: String,
    header: String,
    ty: &Typing<'_>,
) -> Result<Lifted> {
    let lang = ty.language;
    let enums: Vec<(&str, &c::Enum)> = units
        .iter()
        .flat_map(|(f, u)| u.enums.iter().map(move |e| (f.as_str(), e)))
        .collect();
    let enum_of = |ty: &str| enums.iter().find(|(_, e)| e.names.iter().any(|n| n == ty));
    // The object: a structure with a field of an enumeration type, the
    // state; first one that a function switches on, else the first.
    let candidates: Vec<(&str, &c::Struct, c::Field)> = units
        .iter()
        .flat_map(|(f, u)| u.structs.iter().map(move |s| (f.as_str(), s)))
        .flat_map(|(f, s)| {
            s.fields
                .iter()
                .filter(|x| enum_of(&x.ty).is_some())
                .map(move |x| (f, s, x.clone()))
        })
        .collect();
    let switched = |s: &c::Struct, field: &str| {
        units.iter().flat_map(|(_, u)| &u.funcs).any(|f| {
            f.params
                .first()
                .is_some_and(|p| p.pointer && s.names.contains(&p.ty))
                && f.body
                    .iter()
                    .any(|st| matches!(st, St::Switch(Ex::Field(x), ..) if x == field))
        })
    };
    let (sfile, st, state_field) = candidates
        .iter()
        .find(|(_, s, x)| switched(s, &x.name))
        .or(candidates.first())
        .cloned()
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
    let mut fields: Vec<(String, Vec<String>, _)> = Vec::new();
    // Names that leave out words reserved in models, as choices.
    let mut renames: Vec<String> = Vec::new();
    let mut evidence: Vec<Option<String>> = Vec::new();
    let mut unlifted: Vec<(String, String)> = Vec::new();
    for f in &st.fields {
        if f.name == state_field.name {
            continue;
        }
        // A field whose type is not lifted stays outside the model; an
        // event that uses it is refused with the reason.
        let (kind, why) = match (ty.field)(sfile, f) {
            Ok(x) => x,
            Err(e) => {
                unlifted.push((f.name.clone(), e.message));
                continue;
            }
        };
        let w = name_words(&f.name).map_err(|m| refuse_at(sfile, f.line, m))?;
        if let Some(note) = renamed("the field", &f.name, &w) {
            if let Some(other) = fields.iter().find(|x| x.1 == w) {
                return Err(refuse_at(
                    sfile,
                    f.line,
                    format!(
                        "{note}, the name of the field {}: rename one in the source",
                        other.0
                    ),
                ));
            }
            renames.push(note);
        }
        fields.push((f.name.clone(), w, kind));
        evidence.push(why);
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
    // A function of the object that is not read refuses the lift; the
    // others, and the fields that are not plain values, stay outside.
    // The starting function must be read: the model starts where it does.
    if let Some((file, f)) = funcs
        .iter()
        .find(|(_, f)| f.error.is_some() && (f.name.ends_with("init") || f.name == "__init__"))
    {
        let e = f.error.as_ref().expect("found");
        return Err(refuse_at(
            file,
            e.line,
            format!("{}: {}", f.name, e.message),
        ));
    }
    let unread: Vec<(String, Refusal)> = funcs
        .iter()
        .filter_map(|(file, f)| {
            f.error
                .as_ref()
                .map(|e| (f.name.clone(), refuse_at(file, e.line, e.message.clone())))
        })
        .collect();
    let funcs: Vec<(&str, &Func)> = funcs
        .into_iter()
        .filter(|(_, f)| f.error.is_none())
        .collect();
    let mut outside: Vec<String> = st
        .skipped
        .iter()
        .map(|x| {
            format!(
                "the field {} of {} (not a plain value: an array, a pointer, a bit field or a nested type)",
                x.name, structure
            )
        })
        .collect();
    for (name, why) in &unlifted {
        outside.push(format!("the field {name} ({why})"));
    }
    for (_, u) in units {
        for f in &u.funcs {
            if !f.params.first().is_some_and(pointer_to) {
                outside.push(format!("the function {}", f.name));
            }
        }
    }
    let names: Vec<&str> = funcs.iter().map(|(_, f)| f.name.as_str()).collect();
    let fprefix = common_prefix(&names);
    // The starting function; without one the object starts zeroed, as
    // static storage does, in the state whose constant is 0.
    let zero = Func {
        ret: "void".into(),
        name: String::new(),
        params: Vec::new(),
        body: state_enum
            .constants
            .iter()
            .zip(&state_enum.values)
            .find(|(_, v)| **v == Some(0))
            .map(|(k, _)| {
                vec![St::Assign(
                    state_field.name.clone(),
                    Ex::Name(k.clone()),
                    st.line,
                )]
            })
            .unwrap_or_default(),
        line: st.line,
        error: None,
        calls: Vec::new(),
    };
    let (ifile, init) = match funcs
        .iter()
        .find(|(_, f)| f.name.ends_with("init") || f.name == "__init__")
        .copied()
    {
        Some(x) => x,
        None if !zero.body.is_empty() => (sfile, &zero),
        None => {
            return Err(Refusal {
                file: source.clone(),
                line: 1,
                message: format!(
                    "no function starts an object (one taking a {structure} * whose name ends in init), and no state constant is 0 for an object that starts zeroed"
                ),
            });
        }
    };
    let zeroed = init.name.is_empty();
    let started_by = if zeroed {
        "no function of the C starts the object".to_string()
    } else {
        format!("{} does not set it", init.name)
    };
    // Initial values.
    let mut initial_state = None;
    let mut initial: Vec<(String, Ex)> = Vec::new();
    for s in &init.body {
        match s {
            St::Assign(f, e, line) if *f == state_field.name => match e {
                Ex::Name(c) if states.iter().any(|x| &x.0 == c) => initial_state = Some(c.clone()),
                _ => return Err(refuse_at(ifile, *line, "the starting function sets the state to something other than one of its constants".into())),
            },
            // Fields outside the model start as the code says.
            St::Assign(f, _, _) if !fields.iter().any(|x| &x.0 == f) => {}
            St::Assign(f, e @ (Ex::Num(_) | Ex::Bool(_)), _) => {
                initial.retain(|(g, _)| g != f);
                initial.push((f.clone(), e.clone()));
            }
            St::Assign(_, _, line) => {
                return Err(refuse_at(ifile, *line, "the starting function sets a field to something other than a constant".into()));
            }
            St::If(.., line)
            | St::Return(_, line)
            | St::Break(line)
            | St::Raise(line)
            | St::Switch(.., line) => {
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
    if zeroed {
        let k = states
            .iter()
            .find(|s| s.0 == initial_state)
            .map_or("", |s| s.1.as_str());
        assumptions.push(Assumption {
            element: class.clone(),
            says: format!("starts in {k}"),
            evidence: format!(
                "no function of the C starts the object: it starts zeroed (as static storage does), and {initial_state} is the state constant of value 0"
            ),
        });
    }
    let mut text = format!(
        "Model {class}, version 1.\n> Lifted from {source} by `qed translate` (step {}). Ranges and initial\n> values the {lang} leaves open are assumptions, marked as such below.\n\nA {class} has{}\n",
        ty.step,
        // Known by its states alone when no other field is lifted.
        if fields.is_empty() {
            " no attributes."
        } else {
            ":"
        }
    );
    // What each field is: its type, initial value, and the evidence for
    // them. Written after the split (below), once per meaning.
    let mut facts: Vec<FieldFacts> = Vec::new();
    for (i, (cname, _, kind)) in fields.iter().enumerate() {
        let set = initial
            .iter()
            .find(|(g, _)| g == cname)
            .map(|(_, e)| e.clone());
        let (ty, init_text, range) = match kind {
            Kind::Bool => {
                let v = match &set {
                    Some(Ex::Bool(b)) => *b,
                    Some(Ex::Num(n)) => *n != 0,
                    _ => false,
                };
                ("boolean".to_string(), v.to_string(), evidence[i].clone())
            }
            Kind::Int(a, b) => {
                let v = match &set {
                    Some(Ex::Num(n)) => *n,
                    _ => 0,
                };
                (
                    format!("integer from {} to {b}", number(*a)),
                    number(v),
                    evidence[i].clone(),
                )
            }
        };
        facts.push(FieldFacts {
            ty,
            init_text,
            range,
            unset: set.is_none(),
        });
    }
    // What event functions return, as most of them do (bool on a tie):
    // the others are set aside, as one binding shows every outcome alike.
    let mut results: Option<Results> = {
        let (mut truth, mut nothing) = (0, 0);
        for (file, f) in &funcs {
            match results_of(f, file) {
                Ok(Results::Truth) if f.name != init.name => truth += 1,
                Ok(Results::Nothing) if f.name != init.name => nothing += 1,
                _ => {}
            }
        }
        match (truth, nothing) {
            (0, 0) => None,
            (t, n) if t >= n => Some(Results::Truth),
            _ => Some(Results::Nothing),
        }
    };
    let mut events: Vec<EventBinding> = Vec::new();
    // Per event: its context (parameters), words, and `with ...` text.
    let mut evs: Vec<(Ctx, Vec<String>, String)> = Vec::new();
    let mut moves: Vec<Move> = Vec::new();
    let mut choices: Vec<String> = renames;
    // Event functions set aside, with why.
    let mut set_aside: Vec<(String, Refusal)> = unread;
    for (file, f) in &funcs {
        if f.name == init.name {
            continue;
        }
        // An event the lift cannot read stays outside the model, with
        // why; what it began to add is taken back.
        let marks = (
            results.clone(),
            events.len(),
            evs.len(),
            moves.len(),
            choices.len(),
            assumptions.len(),
        );
        let attempt = (|| -> Result<()> {
            let r = results_of(f, file)?;
            if results.as_ref().is_some_and(|x| *x != r) {
                return Err(refuse_at(
                    file,
                    f.line,
                    format!(
                        "it returns {}, and most event functions {}: one binding shows the outcome of every event alike",
                        if r == Results::Truth {
                            "bool"
                        } else {
                            "nothing"
                        },
                        if r == Results::Truth {
                            "return nothing"
                        } else {
                            "return bool"
                        }
                    ),
                ));
            }
            results = Some(r.clone());
            let ev_words =
                name_words(&f.name[fprefix.len()..]).map_err(|m| refuse_at(file, f.line, m))?;
            if let Some(note) = renamed("the event function", &f.name[fprefix.len()..], &ev_words) {
                if let Some(other) = evs.iter().position(|e| e.1 == ev_words) {
                    return Err(refuse_at(
                        file,
                        f.line,
                        format!(
                            "{note}, the name of the event of {}: rename one in the source",
                            events[other].function
                        ),
                    ));
                }
                choices.push(note);
            }
            let mut params = Vec::new();
            let mut whys = Vec::new();
            for p in &f.params[1..] {
                let (kind, why) = (ty.param)(file, f, p)?;
                whys.push(why);
                let mut w = name_words(&p.name).map_err(|m| refuse_at(file, f.line, m))?;
                if let Some(note) = renamed(&format!("the parameter of {}", f.name), &p.name, &w) {
                    choices.push(note);
                }
                if fields.iter().any(|x| x.1 == w) {
                    // `self.level = level`: the model names the parameter
                    // `new level`, and the report says so.
                    let mut n = vec!["new".to_string()];
                    n.extend(w.iter().cloned());
                    if fields.iter().any(|x| x.1 == n) {
                        return Err(refuse_at(
                            file,
                            f.line,
                            format!("the parameter {} has the name of a field", p.name),
                        ));
                    }
                    choices.push(format!(
                        "the parameter `{}` of `{}` is named `{}` in the model: a field has its name",
                        p.name,
                        f.name,
                        n.join(" ")
                    ));
                    w = n;
                }
                params.push((p.name.clone(), w, kind));
            }
            let ctx = Ctx {
                file: (*file).to_string(),
                fields: fields.clone(),
                state_field: state_field.name.clone(),
                states: states.clone(),
                params: params.clone(),
                unlifted: unlifted.clone(),
            };
            let with = if params.is_empty() {
                String::new()
            } else {
                let mut ps = Vec::new();
                for ((_, w, k), why) in params.iter().zip(&whys) {
                    let ty = match k {
                        Kind::Bool => {
                            if let Some(why) = why {
                                assumptions.push(Assumption {
                                    element: format!("{class}.{}.{}", camel(&ev_words), camel(w)),
                                    says: "boolean".into(),
                                    evidence: why.clone(),
                                });
                            }
                            "boolean".to_string()
                        }
                        Kind::Int(a, b) => {
                            if let Some(why) = why {
                                assumptions.push(Assumption {
                                    element: format!("{class}.{}.{}", camel(&ev_words), camel(w)),
                                    says: format!("from {a} to {b}"),
                                    evidence: why.clone(),
                                });
                            }
                            format!("integer from {} to {b}", number(*a))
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
                        | St::Raise(l)
                        | St::Switch(.., l) => *l,
                    };
                    return ctx.refuse(line, "statements after the switch other than one return");
                }
            };
            let listed: BTreeSet<&str> = groups
                .iter()
                .flat_map(|(ls, _)| ls.iter().flatten().map(String::as_str))
                .collect();
            let ev = evs.len();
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
                    let raised = matches!(p.end, Some(End::Raise));
                    let end = match p.end.clone().expect("ended") {
                        End::Raise => None,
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
                    let took = !raised && taken(&ctx, &end, &r, p.line)?;
                    let changes = !p.effects.is_empty() || p.target.is_some();
                    if !took {
                        if changes && raised {
                            return ctx.refuse(p.line, "a path changes the object, then raises: the model keeps an event's changes exactly when it is taken");
                        }
                        if changes {
                            return ctx.refuse(p.line, "a path changes the object and returns false: the model keeps an event's changes exactly when it is taken");
                        }
                        continue;
                    }
                    if r == Results::Nothing && !changes {
                        continue;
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
                        let same = |a: &[(String, Ex, u32)], b: &[(String, Ex, u32)]| {
                            a.len() == b.len()
                                && a.iter().zip(b).all(|(x, y)| x.0 == y.0 && x.1 == y.1)
                        };
                        match moves
                            .iter_mut()
                            .find(|m| m.event == ev && m.source == *sn && m.target == tn)
                        {
                            Some(m) if same(&m.effects, &p.effects) => {
                                m.guards.push(p.conds.clone())
                            }
                            Some(m) => {
                                // Where the two paths part: the first condition
                                // one meets and the other does not.
                                let parts = m.guards[0]
                                    .iter()
                                    .zip(&p.conds)
                                    .find(|(a, b)| a.2 != b.2 || a.1 != b.1)
                                    .map_or(p.line, |(a, _)| a.2);
                                return ctx.refuse(parts, format!(
                                    "the paths from {sn} to {tn} that part here do different things: a transition's effects cannot depend on a condition in a model yet; give each path its own target state"
                                ));
                            }
                            None => moves.push(Move {
                                event: ev,
                                source: sn.clone(),
                                target: tn,
                                guards: vec![p.conds.clone()],
                                effects: p.effects.clone(),
                            }),
                        }
                    }
                }
            }
            for (callee, line) in &f.calls {
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(&ev_words)),
                    says: format!("calling {callee} does not change the {class}"),
                    evidence: format!(
                        "{source}:{line}: a call whose value is not used, on something other than self and not given self"
                    ),
                });
            }
            evs.push((ctx, ev_words.clone(), with));
            events.push(EventBinding {
                event: camel(&ev_words),
                function: f.name.clone(),
                parameters: f.params[1..].iter().map(|p| p.ty.clone()).collect(),
            });
            Ok(())
        })();
        if let Err(e) = attempt {
            results = marks.0;
            events.truncate(marks.1);
            evs.truncate(marks.2);
            moves.truncate(marks.3);
            choices.truncate(marks.4);
            assumptions.truncate(marks.5);
            set_aside.push((f.name.clone(), e));
        }
    }
    if moves.is_empty() {
        // Without transitions, why each event was set aside is the
        // refusal, the first one first.
        let named = |(name, e): &(String, Refusal)| {
            if e.message.contains(name.as_str()) {
                e.message.clone()
            } else {
                format!("{name}: {}", e.message)
            }
        };
        let others: Vec<String> = set_aside
            .iter()
            .skip(1)
            .map(|x| format!("{} (line {})", named(x), x.1.line))
            .collect();
        return Err(match set_aside.first() {
            Some(first) => Refusal {
                message: if others.is_empty() {
                    named(first)
                } else {
                    format!("{} (also set aside: {})", named(first), others.join("; "))
                },
                ..first.1.clone()
            },
            None if evs.is_empty() => Refusal {
                file: source.clone(),
                line: 1,
                message: if ty.language == "Python" {
                    format!(
                        "no event: {structure} has no public method besides __init__ (methods whose names start with _ and decorated ones stay outside)"
                    )
                } else {
                    format!(
                        "no event function: no function other than the starting one takes a {structure} * first and switches on its {}",
                        state_field.name
                    )
                },
            },
            None => Refusal {
                file: source.clone(),
                line: 1,
                message: "no transition was found".into(),
            },
        });
    }
    // States no transition read reaches from the initial one stay outside
    // the model: the tests drive the events read from the start, so the
    // code is never in them there (their transitions go too).
    {
        let initial_name = &states
            .iter()
            .find(|s| s.0 == initial_state)
            .expect("a state")
            .1;
        let mut reached: Vec<String> = vec![initial_name.clone()];
        loop {
            let more: Vec<String> = moves
                .iter()
                .filter(|m| reached.contains(&m.source) && !reached.contains(&m.target))
                .map(|m| m.target.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            for t in more {
                if !reached.contains(&t) {
                    reached.push(t);
                }
            }
        }
        let why = if set_aside.is_empty() {
            "no transition reaches it".to_string()
        } else {
            "no transition read reaches it (an event set aside may)".to_string()
        };
        for (c, n) in states.iter().filter(|s| !reached.contains(&s.1)) {
            outside.push(format!("the state {n} ({c}): {why}"));
        }
        states.retain(|s| reached.contains(&s.1));
        moves.retain(|m| reached.contains(&m.source));
    }
    let states_line = states
        .iter()
        .map(|(c, n)| {
            if *c == initial_state {
                format!("{n} (initial)")
            } else {
                n.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    // Fields the C reuses for unrelated meanings become one attribute per
    // meaning (step 20c).
    let state_names: Vec<String> = states.iter().map(|s| s.1.clone()).collect();
    let initial_name = states
        .iter()
        .find(|s| s.0 == initial_state)
        .expect("a state")
        .1
        .clone();
    let field_names: Vec<String> = fields.iter().map(|f| f.0.clone()).collect();
    // The starting values: set by the starting function, or zero.
    let starts: Vec<Ex> = fields
        .iter()
        .map(|(c, _, k)| {
            initial
                .iter()
                .find(|(g, _)| g == c)
                .map(|(_, e)| e.clone())
                .unwrap_or(match k {
                    Kind::Bool => Ex::Bool(false),
                    Kind::Int(..) => Ex::Num(0),
                })
        })
        .collect();
    let split = split_fields(&field_names, &starts, &state_names, &initial_name, &moves);
    // Names: unsplit fields keep theirs; each meaning of a split field is
    // named after the first state it is held in (`fault code`).
    let mut names: Vec<Vec<Vec<String>>> = Vec::new();
    for (i, (cname, w, _)) in fields.iter().enumerate() {
        let webs = &split.webs[i];
        if webs.len() == 1 {
            names.push(vec![w.clone()]);
            continue;
        }
        let mut ns = Vec::new();
        for web in webs {
            let Some(first) = web.held.first() else {
                return Err(refuse_at(
                    sfile,
                    st.line,
                    format!("the field {cname} has a meaning held in no state: not lifted yet"),
                ));
            };
            let k = states.iter().position(|s| s.1 == *first).expect("a state");
            let state = &states[k].0[prefix.len()..];
            let mut n = name_words(state).map_err(|m| {
                refuse_at(
                    sfile,
                    st.line,
                    format!("the field {cname} is reused, and its meaning in {first} is named after the state: {m}"),
                )
            })?;
            n.extend(w.iter().cloned());
            ns.push(n);
        }
        names.push(ns);
    }
    {
        let mut all: Vec<&Vec<String>> = names.iter().flatten().collect();
        let n = all.len();
        all.sort();
        all.dedup();
        if all.len() != n {
            return Err(refuse_at(
                sfile,
                st.line,
                "two meanings of reused fields get the same name: not lifted yet".into(),
            ));
        }
    }
    // Attributes.
    let mut attributes = Vec::new();
    for (i, (cname, _, _)) in fields.iter().enumerate() {
        let ff = &facts[i];
        let webs = &split.webs[i];
        for (j, web) in webs.iter().enumerate() {
            let w = &names[i][j];
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "  - {}: {}, initially {}\n",
                    w.join(" "),
                    ff.ty,
                    ff.init_text
                ),
            );
            let mut notes = Vec::new();
            if webs.len() > 1 {
                notes.push(format!(
                    "Split from the {lang} field {cname}, which the {lang} reuses: this is its value in {}.",
                    and_list(&web.held)
                ));
            }
            if let Some(s) = &ff.range {
                notes.push(format!("Assumed: {s}."));
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(w)),
                    says: ff.ty.clone(),
                    evidence: s.clone(),
                });
            }
            if web.initial && ff.unset {
                notes.push(format!(
                    "Assumed: initially {}, as {started_by} and the object starts zeroed.",
                    ff.init_text
                ));
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(w)),
                    says: format!("initially {}", ff.init_text),
                    evidence: if zeroed {
                        format!("no function of the C starts the object, so {cname} starts zeroed")
                    } else {
                        format!(
                            "{} does not set {}; the object starts zeroed",
                            init.name, cname
                        )
                    },
                });
            } else if !web.initial {
                notes.push(format!(
                    "Its initial value is never read: the {lang} sets {cname} before reading it in {}.",
                    and_list(&web.held)
                ));
            }
            if !notes.is_empty() {
                let _ = std::fmt::Write::write_fmt(
                    &mut text,
                    format_args!("    > {}\n", notes.join(" ")),
                );
            }
            attributes.push(FieldBinding {
                attribute: camel(w),
                field: cname.clone(),
                states: if webs.len() > 1 {
                    web.held.clone()
                } else {
                    Vec::new()
                },
            });
        }
    }
    let _ = std::fmt::Write::write_fmt(
        &mut text,
        format_args!(
            "\nState machine Behaviour for {} {class}:\n  - states: {states_line}\n",
            article(&class)
        ),
    );
    // Transitions, event by event: reads name the meaning that reaches the
    // source state, assignments their own.
    for (ev, (ctx, ev_words, with)) in evs.iter().enumerate() {
        for (k, m) in moves.iter().enumerate().filter(|(_, m)| m.event == ev) {
            let mut c = ctx.clone();
            for (i, fld) in c.fields.iter_mut().enumerate() {
                fld.1 = names[i][split.read[k][i]].clone();
            }
            let always = m.guards.iter().any(Vec::is_empty);
            let guard = if always {
                String::new()
            } else {
                let mut any = Vec::new();
                for g in &m.guards {
                    let mut all = Vec::new();
                    for (e, pos, line) in g {
                        all.push(c.cond(e, *pos, *line)?);
                    }
                    any.push(Cond::And(all));
                }
                match Cond::Or(any).simplify() {
                    Cond::Const(true) => String::new(),
                    // Never taken within the ranges.
                    Cond::Const(false) => continue,
                    g => format!(" if {}", g.flatten().text()),
                }
            };
            let mut effects = Vec::new();
            for (fname, e, line) in &m.effects {
                let i = fields.iter().position(|x| &x.0 == fname).expect("checked");
                effects.push(format!(
                    "set the {} to {}",
                    names[i][split.write[k][i]].join(" "),
                    c.value(e, *line)?
                ));
            }
            let then = if effects.is_empty() {
                String::new()
            } else {
                format!(", then {}", effects.join(" and "))
            };
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "  - on {}{with}, {} becomes {}{guard}{then}\n",
                    ev_words.join(" "),
                    m.source,
                    m.target
                ),
            );
        }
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
            attributes,
            assumptions,
        },
        outside: {
            outside.extend(set_aside.into_iter().map(|(name, e)| {
                format!(
                    "the event function {name}, not read ({}:{}: {})",
                    e.file, e.line, e.message
                )
            }));
            outside
        },
        choices,
    })
}

/// A number as the model writes it.
fn number(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

/// `A`, `A and B`, `A, B and C`.
fn and_list(xs: &[String]) -> String {
    match xs {
        [] => String::new(),
        [x] => x.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// What the C says of a field: its model type and initial value, and the
/// evidence for them.
struct FieldFacts {
    ty: String,
    init_text: String,
    range: Option<String>,
    /// The starting function does not set the field.
    unset: bool,
}

/// A transition, before it is written: its event (index), source and target
/// states (model names), its conditions (any of these paths; each the
/// conditions met), and its assignments with the values before the event.
struct Move {
    event: usize,
    source: String,
    target: String,
    guards: Vec<Vec<(Ex, bool, u32)>>,
    effects: Vec<(String, Ex, u32)>,
}

/// One meaning of a field: a set of assignments that reach the same reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Web {
    /// The states the field holds this meaning in: every assignment that
    /// reaches the state belongs to it.
    held: Vec<String>,
    /// It contains the starting function's value.
    initial: bool,
}

/// The meanings of each field, and for each transition, which meaning each
/// field's reads and assignments are of (indices into `webs[field]`).
struct Split {
    webs: Vec<Vec<Web>>,
    read: Vec<Vec<usize>>,
    write: Vec<Vec<usize>>,
}

/// The fields read by an expression.
fn reads(e: &Ex, out: &mut BTreeSet<String>) {
    match e {
        Ex::Field(f) => {
            out.insert(f.clone());
        }
        Ex::Un(_, x) => reads(x, out),
        Ex::Bin(_, l, r) => {
            reads(l, out);
            reads(r, out);
        }
        _ => {}
    }
}

/// An expression with the field itself marked, so that `x + 1` reads alike
/// wherever it is written.
fn own(e: &Ex, field: &str) -> Ex {
    match e {
        Ex::Field(f) if f == field => Ex::Name("@itself".into()),
        Ex::Un(o, x) => Ex::Un(*o, Box::new(own(x, field))),
        Ex::Bin(o, l, r) => Ex::Bin(o.clone(), Box::new(own(l, field)), Box::new(own(r, field))),
        _ => e.clone(),
    }
}

fn root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Live-range splitting over the state machine (step 20c), as compilers
/// rename variables on the way to static single assignment. Each assignment
/// of a field (and the starting value) is a definition; definitions reach
/// states along transitions until the field is assigned again; the
/// definitions reaching a read are one meaning. Meanings never read join the
/// first one that is.
///
/// Ranges that never meet are not always two meanings: a counter reset in
/// two phases is one. Ranges are told apart by the evidence of the values
/// the C gives them: those whose assignments share a value (the field itself
/// read as such: `x - 1` alike everywhere) are one meaning; booleans, with
/// two values, are never split. Joining ranges is always
/// sound: where every assignment that reaches a state belongs to one
/// attribute, the attribute and the field hold the same value there.
fn split_fields(
    fields: &[String],
    starts: &[Ex],
    states: &[String],
    initial: &str,
    moves: &[Move],
) -> Split {
    let nf = fields.len();
    let ns = states.len();
    let si = |s: &str| states.iter().position(|x| x == s).expect("a state");
    // Definitions: 0..nf are the starting values; then each assignment.
    let mut def_field: Vec<usize> = (0..nf).collect();
    let mut def_at: Vec<Vec<Option<usize>>> = vec![vec![None; nf]; moves.len()];
    for (k, m) in moves.iter().enumerate() {
        for (f, _, _) in &m.effects {
            let i = fields.iter().position(|x| x == f).expect("a field");
            def_at[k][i] = Some(def_field.len());
            def_field.push(i);
        }
    }
    // Reaching definitions at each state, to a fixed point.
    let mut reach: Vec<Vec<BTreeSet<usize>>> = vec![vec![BTreeSet::new(); nf]; ns];
    for (i, r) in reach[si(initial)].iter_mut().enumerate() {
        r.insert(i);
    }
    loop {
        let mut changed = false;
        for (k, m) in moves.iter().enumerate() {
            let (s, t) = (si(&m.source), si(&m.target));
            for i in 0..nf {
                let out: BTreeSet<usize> = match def_at[k][i] {
                    Some(d) => std::iter::once(d).collect(),
                    None => reach[s][i].clone(),
                };
                for d in out {
                    changed |= reach[t][i].insert(d);
                }
            }
        }
        if !changed {
            break;
        }
    }
    // The definitions reaching a read are one meaning.
    let nd = def_field.len();
    let mut parent: Vec<usize> = (0..nd).collect();
    let mut read_any = vec![false; nd];
    for m in moves {
        let mut rs = BTreeSet::new();
        for g in &m.guards {
            for (e, _, _) in g {
                reads(e, &mut rs);
            }
        }
        for (_, e, _) in &m.effects {
            reads(e, &mut rs);
        }
        let s = si(&m.source);
        for f in &rs {
            let Some(i) = fields.iter().position(|x| x == f) else {
                continue;
            };
            let ds: Vec<usize> = reach[s][i].iter().copied().collect();
            for d in &ds {
                read_any[*d] = true;
            }
            for w in ds.windows(2) {
                let (a, b) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
                parent[b.max(a)] = a.min(b);
            }
        }
    }
    // Per field: its meanings, in order of their first definition; those
    // never read join the first that is (or the starting value's).
    let mut web_of = vec![0usize; nd];
    let mut webs: Vec<Vec<Web>> = Vec::new();
    for i in 0..nf {
        let defs: Vec<usize> = (0..nd).filter(|d| def_field[*d] == i).collect();
        let mut roots: Vec<usize> = Vec::new();
        for d in &defs {
            let r = root(&mut parent, *d);
            if !roots.contains(&r) {
                roots.push(r);
            }
        }
        let read_roots: Vec<usize> = roots
            .iter()
            .copied()
            .filter(|r| {
                defs.iter()
                    .any(|d| read_any[*d] && root(&mut parent.clone(), *d) == *r)
            })
            .collect();
        let main = read_roots.first().copied().unwrap_or(roots[0]);
        let mut kept: Vec<usize> = Vec::new();
        for d in &defs {
            let r = root(&mut parent, *d);
            let r = if read_roots.contains(&r) { r } else { main };
            let k = match kept.iter().position(|x| *x == r) {
                Some(k) => k,
                None => {
                    kept.push(r);
                    kept.len() - 1
                }
            };
            web_of[*d] = k;
        }
        // Ranges given a common value are one meaning (and booleans, whose
        // two values are no evidence of two meanings, are never split).
        let value = |d: usize| -> String {
            let e = if d < nf {
                starts[d].clone()
            } else {
                let (k, _) = def_at
                    .iter()
                    .enumerate()
                    .find(|(_, row)| row[i] == Some(d))
                    .expect("a definition");
                moves[k]
                    .effects
                    .iter()
                    .find(|(f, _, _)| *f == fields[i])
                    .expect("an assignment")
                    .1
                    .clone()
            };
            format!("{:?}", own(&e, &fields[i]))
        };
        let signatures: Vec<BTreeSet<String>> = (0..kept.len())
            .map(|k| {
                defs.iter()
                    .filter(|d| web_of[**d] == k)
                    .map(|d| value(*d))
                    .collect()
            })
            .collect();
        let boolean = matches!(starts[i], Ex::Bool(_));
        let mut group: Vec<usize> = (0..kept.len()).collect();
        for a in 0..kept.len() {
            for b in 0..a {
                if boolean || !signatures[a].is_disjoint(&signatures[b]) {
                    let (ra, rb) = (root(&mut group, a), root(&mut group, b));
                    group[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let same: Vec<usize> = (0..kept.len()).map(|k| root(&mut group, k)).collect();
        let mut renumber: Vec<usize> = Vec::new();
        for k in &same {
            if !renumber.contains(k) {
                renumber.push(*k);
            }
        }
        let kept: Vec<usize> = renumber.clone();
        for d in &defs {
            web_of[*d] = renumber
                .iter()
                .position(|x| *x == same[web_of[*d]])
                .expect("a group");
        }
        let mut ws = Vec::new();
        for k in 0..kept.len() {
            let held: Vec<String> = (0..ns)
                .filter(|s| {
                    !reach[*s][i].is_empty() && reach[*s][i].iter().all(|d| web_of[*d] == k)
                })
                .map(|s| states[s].clone())
                .collect();
            ws.push(Web {
                held,
                initial: web_of[i] == k,
            });
        }
        webs.push(ws);
    }
    let mut read = Vec::new();
    let mut write = Vec::new();
    for (k, m) in moves.iter().enumerate() {
        let s = si(&m.source);
        read.push(
            (0..nf)
                .map(|i| reach[s][i].iter().next().map_or(web_of[i], |d| web_of[*d]))
                .collect(),
        );
        write.push(
            (0..nf)
                .map(|i| def_at[k][i].map_or(0, |d| web_of[d]))
                .collect(),
        );
    }
    Split { webs, read, write }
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
    fn what_is_not_read_stays_outside_the_model() {
        // No starting function (the object starts zeroed, in the state of
        // value 0), a field of a type not lifted, a string, an event that
        // is not a switch on the state, and one that is.
        let src = "typedef enum { OFF, ON } s_t;\n\
                   typedef struct { s_t state; char *name; size_t n; } o_t;\n\
                   static const char *label = \"o\";\n\
                   void o_log(o_t *o) { for (;;) {} }\n\
                   void o_rename(o_t *o) { o->n = 2; }\n\
                   void o_toggle(o_t *o) { switch (o->state) { case OFF: o->state = ON; break; case ON: o->state = OFF; break; } }\n";
        let l = lift(&[File {
            name: "o.c",
            text: src,
        }])
        .unwrap();
        assert!(l.model.contains("An O has no attributes."), "{}", l.model);
        assert!(
            l.model.contains("- states: Off (initial), On"),
            "{}",
            l.model
        );
        assert!(l.model.contains("on toggle, Off becomes On"), "{}", l.model);
        let outside = l.outside.join("\n");
        for what in [
            "the field name of o_t (not a plain value",
            "the field n (",
            "the event function o_log, not read (o.c:4: `for`",
            "the event function o_rename, not read (o.c:5: o_rename is not a switch on the state",
        ] {
            assert!(outside.contains(what), "{what}\n{outside}");
        }
        assert!(
            l.binding
                .assumptions
                .iter()
                .any(|a| a.says == "starts in Off" && a.evidence.contains("starts zeroed")),
            "{:?}",
            l.binding.assumptions
        );
        // Without events left, the first one's reason is the refusal.
        let e = lift(&[File {
            name: "o.c",
            text: "typedef enum { OFF, ON } s_t;\ntypedef struct { s_t state; } o_t;\nvoid o_log(o_t *o) { for (;;) {} }\n",
        }])
        .unwrap_err();
        assert!(e.message.starts_with("o_log: `for`"), "{e}");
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
    fn reused_fields_are_split_by_the_values_they_are_given() {
        // `x` counts down while running and holds a code once failed; `f`
        // is a flag raised and cleared in both: one meaning.
        let c = "typedef enum { S_RUNNING, S_FAILED, S_IDLE } s_t;\n\
            typedef struct { s_t state; uint8_t x; bool f; } o_t;\n\
            void o_init(o_t *o) { o->state = S_IDLE; o->x = 0; o->f = false; }\n\
            bool o_start(o_t *o) { switch (o->state) { case S_IDLE: o->x = 3; o->f = true; o->state = S_RUNNING; return true; default: break; } return false; }\n\
            bool o_step(o_t *o) { switch (o->state) { case S_RUNNING: if (o->x > 0) { o->x = o->x - 1; return true; } break; default: break; } return false; }\n\
            bool o_fail(o_t *o, uint8_t code) { switch (o->state) { case S_RUNNING: if (o->f) { o->x = code; o->f = false; o->state = S_FAILED; return true; } break; default: break; } return false; }\n\
            bool o_resume(o_t *o) { switch (o->state) { case S_FAILED: if (o->x != 9 && !o->f) { o->f = true; o->state = S_IDLE; return true; } break; default: break; } return false; }\n";
        let l = lift(&[File {
            name: "o.c",
            text: c,
        }])
        .unwrap();
        let m = &l.model;
        assert!(m.contains("- running x: integer from 0 to 255"), "{m}");
        assert!(m.contains("- failed x: integer from 0 to 255"), "{m}");
        assert!(m.contains("- f: boolean"), "{m}");
        assert!(
            m.contains("then set the running x to the running x minus 1"),
            "{m}"
        );
        assert!(m.contains("then set the failed x to the code"), "{m}");
        assert!(m.contains("if the failed x is not equal to 9"), "{m}");
        let held: Vec<(&str, Vec<String>)> = l
            .binding
            .attributes
            .iter()
            .map(|a| (a.attribute.as_str(), a.states.clone()))
            .collect();
        assert_eq!(
            held,
            [
                ("runningX", vec!["Running".to_string()]),
                ("failedX", vec!["Failed".to_string()]),
                ("f", vec![]),
            ]
        );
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
