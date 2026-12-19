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
mod dispatch;
pub mod python;
pub mod rust;
mod rust_lift;
pub use rust_lift::{lift_rust, rust_language};

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use c::{Ex, Func, St, Unit};
use qed_model::binding::{Assumption, Binding, EventBinding, FieldBinding, Results, StateBinding};
use qed_model::target::{Idiom, StorageType, Target};

mod units;
use units::*;

mod fields;
use fields::*;

mod paths;
use paths::*;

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
