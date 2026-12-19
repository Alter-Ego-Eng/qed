//! A reader for the subset of Rust that types in the state idiom use (step
//! 18d): an `enum` of unit variants for the states, a `struct` with a field
//! of that type, a constructor (`fn new() -> Self` or `Default`) that
//! builds the structure from constants, and `pub fn` methods taking
//! `&mut self` made of `if`, `else`, `match`, assignments to fields
//! (`=`, `+=`, `-=`), `return`, tail values, `assert!` and `panic!`.
//! Constants (`const LIMIT: u8 = 10;`) stand for their numbers.
//!
//! A method returns whether the event was taken: `bool`, or
//! `Result<_, _>` (`Ok` taken, `Err` not), or nothing (`()`); a panic, as a
//! failed `assert!`, means it was not taken. A `match` on the state is read
//! as the chain of tests it stands for (arms in order, guards included),
//! then each event is decided state by state as Python's are. Anything
//! else in an event is refused with its line; methods taking `&self`,
//! private methods, free functions, traits and other types stay outside
//! the model and are listed.

use crate::c::{Define, Enum, Error, Ex, Field, Func, Param, Result, St, Struct, Tk, Tok, Unit};

mod body;
mod lexer;

use body::{block, expr};
pub use lexer::tokens;

fn err<X>(line: u32, m: impl Into<String>) -> Result<X> {
    Err(Error {
        line,
        message: m.into(),
    })
}

/// What a method returns, as the lift reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Returns {
    Nothing,
    Bool,
    /// `Result<_, _>`: `Ok` is taken, `Err` is not.
    Result,
    Other,
}

struct P<'a> {
    t: &'a [Tk],
    i: usize,
    /// The methods read where they are called.
    inline: Option<&'a Inline>,
    /// The `let` bindings in scope, innermost last.
    lets: Vec<Let>,
    /// How deep in inlined methods: a method that calls itself is refused.
    depth: u32,
}

/// A `let` binding, read as its value wherever its name is used.
#[derive(Clone)]
struct Let {
    name: String,
    value: Ex,
    /// A field its value reads was assigned since: the name no longer
    /// stands for its value.
    stale: Option<String>,
}

/// The methods of the object read where they are called: queries
/// (`&self`, one value) and helpers (`&mut self`, returning nothing).
#[derive(Default)]
struct Inline {
    queries: std::collections::BTreeMap<String, (Vec<String>, usize)>,
    helpers: std::collections::BTreeMap<String, (Vec<String>, usize)>,
}

impl<'a> P<'a> {
    fn new(t: &'a [Tk], i: usize) -> Self {
        P {
            t,
            i,
            inline: None,
            lets: Vec::new(),
            depth: 0,
        }
    }
}

impl P<'_> {
    fn line(&self) -> u32 {
        self.t.get(self.i).or(self.t.last()).map_or(1, |t| t.line)
    }
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|t| &t.t)
    }
    fn peek_at(&self, k: usize) -> Option<&Tok> {
        self.t.get(self.i + k).map(|t| &t.t)
    }
    fn is_op(&self, o: &str) -> bool {
        matches!(self.peek(), Some(Tok::Op(x)) if x == o)
    }
    fn is_id(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == w)
    }
    fn eat_op(&mut self, o: &str) -> bool {
        if self.is_op(o) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn eat_id(&mut self, w: &str) -> bool {
        if self.is_id(w) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect_op(&mut self, o: &str) -> Result<()> {
        if self.eat_op(o) {
            Ok(())
        } else {
            err(self.line(), format!("expected `{o}`"))
        }
    }
    fn ident(&mut self) -> Result<String> {
        match self.peek() {
            Some(Tok::Id(w)) => {
                let w = w.clone();
                self.i += 1;
                Ok(w)
            }
            _ => err(self.line(), "expected a name"),
        }
    }
    /// Past a balanced group that starts at the current `(`, `[`, `{` or
    /// `<`.
    fn skip_group(&mut self) -> Result<()> {
        let (open, close) = match self.peek() {
            Some(Tok::Op(o)) if o == "(" => ("(", ")"),
            Some(Tok::Op(o)) if o == "[" => ("[", "]"),
            Some(Tok::Op(o)) if o == "{" => ("{", "}"),
            Some(Tok::Op(o)) if o == "<" => ("<", ">"),
            _ => return err(self.line(), "expected a group"),
        };
        let start = self.line();
        let mut depth = 0i32;
        while let Some(t) = self.peek() {
            match t {
                Tok::Op(o) if o == open => depth += 1,
                Tok::Op(o) if o == close => depth -= 1,
                Tok::Op(o) if open == "<" && o == "->" => {}
                _ => {}
            }
            self.i += 1;
            if depth == 0 {
                return Ok(());
            }
        }
        err(start, format!("`{open}` is not closed"))
    }
    /// The tokens of a type, up to (not including) a `,`, `)`, `{`, `;`,
    /// `=` or `>` outside brackets, joined without spaces.
    fn ty(&mut self) -> Result<String> {
        let mut s = String::new();
        let mut depth = 0i32;
        while let Some(t) = self.peek() {
            match t {
                Tok::Op(o)
                    if depth == 0
                        && [",", ")", "{", "}", ";", "=", ">", "]"].contains(&o.as_str()) =>
                {
                    break;
                }
                Tok::Id(w) if depth == 0 && (w == "for" || w == "where") => break,
                Tok::Op(o) if ["<", "(", "["].contains(&o.as_str()) => depth += 1,
                Tok::Op(o) if [">", ")", "]"].contains(&o.as_str()) => depth -= 1,
                _ => {}
            }
            match t {
                Tok::Id(w) => {
                    if s.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        s.push(' ');
                    }
                    s.push_str(w);
                }
                Tok::Num(n) => s.push_str(&n.to_string()),
                Tok::Op(o) => s.push_str(o),
                Tok::Str => s.push('\''),
            }
            self.i += 1;
        }
        if s.is_empty() {
            err(self.line(), "expected a type")
        } else {
            Ok(s)
        }
    }
    fn skip_attributes(&mut self) -> Result<()> {
        while self.is_op("#") {
            self.i += 1;
            self.eat_op("!");
            self.skip_group()?;
        }
        Ok(())
    }
    /// Past an item this reader does not read: to its `;` or past its body.
    fn skip_item(&mut self) -> Result<()> {
        while let Some(t) = self.peek() {
            match t {
                Tok::Op(o) if o == ";" => {
                    self.i += 1;
                    return Ok(());
                }
                Tok::Op(o) if o == "{" => {
                    self.skip_group()?;
                    self.eat_op(";");
                    return Ok(());
                }
                Tok::Op(o) if o == "(" || o == "[" => self.skip_group()?,
                _ => self.i += 1,
            }
        }
        Ok(())
    }
}

/// A method of the type, as written.
struct Method {
    name: String,
    public: bool,
    /// `&mut self`, `&self`, or none.
    receiver: Option<bool>,
    params: Vec<(String, String)>,
    returns: Returns,
    ret_text: String,
    line: u32,
    body_at: usize,
    trait_impl: Option<String>,
}

/// What the reader found: the object, as the C lifter reads one, and what
/// stays outside the model.
pub struct Lowered {
    pub unit: Unit,
    pub structure: String,
    pub state_enum: String,
    pub state_field: String,
    /// How an object is made: `Kettle::new()` or `Kettle::default()`.
    pub constructor: String,
    pub defines: Vec<Define>,
    pub outside: Vec<String>,
}

/// The field values a constructor's structure literal gives
/// (`Kettle { mode: Mode::Empty, water: 0, … }`), as assignments.
fn literal(p: &mut P<'_>, names: &[&str]) -> Result<Vec<St>> {
    let line = p.line();
    let ty = p.ident()?;
    if !names.contains(&ty.as_str()) {
        return err(line, format!("the constructor builds {ty}, not the object"));
    }
    p.expect_op("{")?;
    let mut out = Vec::new();
    while !p.eat_op("}") {
        let fline = p.line();
        if p.eat_op("..") {
            return err(fline, "`..` in the constructor: give every field its value");
        }
        let f = p.ident()?;
        let value = if p.eat_op(":") {
            expr(p)?
        } else {
            Ex::Name(f.clone())
        };
        out.push(St::Assign(f, value, fline));
        if !p.eat_op(",") && !p.is_op("}") {
            return err(p.line(), "expected `,` between fields");
        }
    }
    Ok(out)
}

/// The constructor's body: a structure literal, possibly the tail of the
/// block (`Self { … }` or `Kettle { … }`).
fn constructor_body(p: &mut P<'_>, structure: &str) -> Result<Vec<St>> {
    p.expect_op("{")?;
    if p.is_id("let") {
        return err(
            p.line(),
            "a constructor with local variables: not lifted yet",
        );
    }
    let body = literal(p, &["Self", structure])?;
    p.eat_op(";");
    p.expect_op("}")?;
    Ok(body)
}

/// Read a Rust source: the object in the state idiom, as the C lifter reads
/// one.
pub fn read(src: &str) -> Result<Lowered> {
    let toks = tokens(src)?;
    let mut p = P::new(&toks, 0);
    let mut enums: Vec<(Enum, bool)> = Vec::new();
    let mut structs: Vec<Struct> = Vec::new();
    let mut methods: Vec<(String, Method)> = Vec::new();
    let mut defines = Vec::new();
    let mut outside = Vec::new();
    while p.peek().is_some() {
        p.skip_attributes()?;
        if p.peek().is_none() {
            break;
        }
        let line = p.line();
        if p.eat_id("pub") && p.is_op("(") {
            p.skip_group()?;
        }
        if p.eat_id("const") && !p.is_id("fn") {
            let name = p.ident()?;
            p.expect_op(":")?;
            let _ = p.ty()?;
            p.expect_op("=")?;
            let neg = p.eat_op("-");
            match (p.peek().cloned(), p.peek_at(1).cloned()) {
                (Some(Tok::Num(n)), Some(Tok::Op(o))) if o == ";" => {
                    p.i += 2;
                    defines.push(Define {
                        name,
                        value: if neg { -n } else { n },
                        line,
                    });
                }
                _ => {
                    p.skip_item()?;
                    outside.push(format!("the constant {name} (not a number)"));
                }
            }
        } else if p.eat_id("enum") {
            let name = p.ident()?;
            if p.is_op("<") {
                p.skip_group()?;
            }
            p.expect_op("{")?;
            let (mut constants, mut values, mut data) = (Vec::new(), Vec::new(), false);
            while !p.eat_op("}") {
                p.skip_attributes()?;
                if p.eat_op("}") {
                    break;
                }
                constants.push(p.ident()?);
                if p.is_op("(") || p.is_op("{") {
                    data = true;
                    p.skip_group()?;
                }
                if p.eat_op("=") {
                    let neg = p.eat_op("-");
                    match p.peek().cloned() {
                        Some(Tok::Num(n)) => {
                            p.i += 1;
                            values.push(Some(if neg { -n } else { n }));
                        }
                        _ => return err(p.line(), "a variant's value other than a number"),
                    }
                } else {
                    values.push(None);
                }
                p.eat_op(",");
            }
            enums.push((
                Enum {
                    names: vec![name],
                    constants,
                    values,
                    line,
                },
                data,
            ));
        } else if p.eat_id("struct") {
            let name = p.ident()?;
            if p.is_op("<") {
                p.skip_group()?;
            }
            if !p.is_op("{") {
                p.skip_item()?;
                outside.push(format!("the structure {name}"));
                continue;
            }
            p.i += 1;
            let mut fields = Vec::new();
            while !p.eat_op("}") {
                p.skip_attributes()?;
                let fline = p.line();
                if p.eat_id("pub") && p.is_op("(") {
                    p.skip_group()?;
                }
                let f = p.ident()?;
                p.expect_op(":")?;
                let ty = p.ty()?;
                fields.push(Field {
                    ty,
                    name: f,
                    line: fline,
                });
                p.eat_op(",");
            }
            structs.push(Struct {
                names: vec![name],
                fields,
                skipped: Vec::new(),
                line,
            });
        } else if p.eat_id("impl") {
            if p.is_op("<") {
                p.skip_group()?;
            }
            let first = p.ty()?;
            let (target, trait_name) = if p.eat_id("for") {
                (p.ty()?, Some(first))
            } else {
                (first, None)
            };
            if p.is_id("where") {
                while !p.is_op("{") && p.peek().is_some() {
                    p.i += 1;
                }
            }
            p.expect_op("{")?;
            while !p.eat_op("}") {
                p.skip_attributes()?;
                if p.eat_op("}") {
                    break;
                }
                let mline = p.line();
                let public = p.eat_id("pub");
                if public && p.is_op("(") {
                    p.skip_group()?;
                }
                for q in ["const", "async", "unsafe"] {
                    p.eat_id(q);
                }
                if !p.eat_id("fn") {
                    p.skip_item()?;
                    continue;
                }
                let name = p.ident()?;
                if p.is_op("<") {
                    p.skip_group()?;
                }
                p.expect_op("(")?;
                let mut receiver = None;
                let mut params = Vec::new();
                while !p.eat_op(")") {
                    if p.is_op("&")
                        || p.is_id("self")
                        || p.is_id("mut") && matches!(p.peek_at(1), Some(Tok::Id(w)) if w == "self")
                    {
                        let amp = p.eat_op("&");
                        if p.is_op("'") {
                            p.i += 1;
                        }
                        let m = p.eat_id("mut");
                        if p.eat_id("self") {
                            receiver = Some(amp && m || !amp);
                            if p.eat_op(":") {
                                let _ = p.ty()?;
                            }
                        } else {
                            // `&` of a parameter's pattern: refused below.
                            params.push(("&".into(), String::new()));
                        }
                    } else {
                        p.eat_id("mut");
                        let n = p.ident()?;
                        p.expect_op(":")?;
                        let t = p.ty()?;
                        params.push((n, t));
                    }
                    p.eat_op(",");
                }
                let mut ret_text = String::new();
                if p.eat_op("->") {
                    ret_text = p.ty()?;
                }
                if p.is_id("where") {
                    while !p.is_op("{") && p.peek().is_some() {
                        p.i += 1;
                    }
                }
                let returns = match ret_text.as_str() {
                    "" | "()" => Returns::Nothing,
                    "bool" => Returns::Bool,
                    t if t.starts_with("Result<") => Returns::Result,
                    _ => Returns::Other,
                };
                let body_at = p.i;
                if p.is_op("{") {
                    p.skip_group()?;
                } else {
                    p.eat_op(";");
                }
                methods.push((
                    target.clone(),
                    Method {
                        name,
                        public: public || trait_name.is_some(),
                        receiver,
                        params,
                        returns,
                        ret_text,
                        line: mline,
                        body_at,
                        trait_impl: trait_name.clone(),
                    },
                ));
            }
        } else if p.eat_id("fn") {
            let name = p.ident()?;
            p.skip_item()?;
            outside.push(format!("the function {name}"));
        } else if p.is_id("use") || p.is_id("mod") || p.is_id("extern") {
            p.skip_item()?;
        } else if let Some(Tok::Id(w)) = p.peek().cloned() {
            p.i += 1;
            let name = match p.peek() {
                Some(Tok::Id(n)) => n.clone(),
                _ => String::new(),
            };
            p.skip_item()?;
            outside.push(format!("the {w} {name}").trim_end().to_string());
        } else {
            return err(line, "an item this reader does not know");
        }
    }
    // The object: the structure with a field of a unit-only enumeration.
    let state_of = |s: &Struct| {
        s.fields.iter().find_map(|f| {
            enums
                .iter()
                .find(|(e, data)| !data && e.names[0] == f.ty)
                .map(|(e, _)| (f.name.clone(), e.names[0].clone()))
        })
    };
    let Some((structure, (state_field, state_enum))) = structs
        .iter()
        .find_map(|s| state_of(s).map(|x| (s.names[0].clone(), x)))
    else {
        return err(
            1,
            "no structure has a field of an enumeration of unit variants: the state idiom needs one, the state",
        );
    };
    let members = enums
        .iter()
        .find(|(e, _)| e.names[0] == state_enum)
        .map(|(e, _)| e.constants.clone())
        .unwrap_or_default();
    for s in &structs {
        if s.names[0] != structure {
            outside.push(format!("the structure {}", s.names[0]));
        }
    }
    for (e, _) in &enums {
        if e.names[0] != state_enum {
            outside.push(format!("the enumeration {}", e.names[0]));
        }
    }
    let self_param = Param {
        ty: structure.clone(),
        name: "self".into(),
        pointer: true,
    };
    let mut funcs = Vec::new();
    // The constructor: `new`, else `Default::default`.
    let ctor = methods
        .iter()
        .filter(|(t, m)| {
            (*t == structure || *t == "Self")
                && m.receiver.is_none()
                && m.params.is_empty()
                && (m.ret_text == "Self" || m.ret_text == structure)
        })
        .min_by_key(|(_, m)| match (m.name.as_str(), m.trait_impl.as_deref()) {
            ("new", None) => 0,
            ("default", Some("Default")) => 1,
            _ => 2,
        });
    let Some((_, ctor)) = ctor else {
        return err(
            1,
            format!(
                "{structure} has no constructor taking no parameters (`fn new() -> Self` or `Default`)"
            ),
        );
    };
    let mut cp = P::new(&toks, ctor.body_at);
    let constructor = format!("{structure}::{}", ctor.name);
    let body = constructor_body(&mut cp, &structure).map_err(|e| Error {
        line: e.line,
        message: format!("the constructor {}: {}", ctor.name, e.message),
    })?;
    funcs.push(Func {
        ret: "void".into(),
        name: "init".into(),
        params: vec![self_param.clone()],
        body,
        line: ctor.line,
        error: None,
        calls: Vec::new(),
    });
    // Queries and helpers, read where events call them.
    let mut inline = Inline::default();
    for (t, m) in &methods {
        if (*t != structure && *t != "Self") || m.trait_impl.is_some() || std::ptr::eq(m, ctor) {
            continue;
        }
        let names = m.params.iter().map(|(n, _)| n.clone()).collect();
        match m.receiver {
            Some(false) if m.returns != Returns::Nothing => {
                inline.queries.insert(m.name.clone(), (names, m.body_at));
            }
            Some(true) if m.returns == Returns::Nothing => {
                inline.helpers.insert(m.name.clone(), (names, m.body_at));
            }
            _ => {}
        }
    }
    for (t, m) in &methods {
        if *t != structure && *t != "Self" {
            outside.push(format!("the method {} of {t}", m.name));
            continue;
        }
        if std::ptr::eq(m, ctor) {
            continue;
        }
        if let Some(tr) = &m.trait_impl {
            outside.push(format!("the method {} of the trait {tr}", m.name));
            continue;
        }
        match m.receiver {
            Some(true) if m.public => {}
            Some(false) => {
                outside.push(if m.returns == Returns::Nothing {
                    format!("the method {} (it takes `&self` and returns nothing)", m.name)
                } else {
                    format!(
                        "the method {} (it takes `&self`: a query; events that call it read its value)",
                        m.name
                    )
                });
                continue;
            }
            None => {
                outside.push(format!("the function {}", m.name));
                continue;
            }
            _ => {
                outside.push(if m.returns == Returns::Nothing {
                    format!(
                        "the method {} (private; events that call it read its statements)",
                        m.name
                    )
                } else {
                    format!("the method {} (private)", m.name)
                });
                continue;
            }
        }
        let mut params = vec![self_param.clone()];
        let mut perr = None;
        for (n, ty) in &m.params {
            if n == "&" || ty.starts_with('&') {
                perr = Some(Error {
                    line: m.line,
                    message: format!("the method {} takes a reference: not lifted yet", m.name),
                });
            }
            params.push(Param {
                ty: ty.clone(),
                name: n.clone(),
                pointer: false,
            });
        }
        let mut bp = P::new(&toks, m.body_at);
        bp.inline = Some(&inline);
        let read = match perr {
            Some(e) => Err(e),
            None => block(&mut bp, m.returns, true, &state_field).and_then(|b| {
                if m.returns == Returns::Other {
                    return err(m.line, format!("the method {} returns {}: an event returns `bool`, `Result` or nothing", m.name, m.ret_text));
                }
                crate::dispatch::dispatch(
                    &b,
                    &state_field,
                    &members,
                    &if m.returns == Returns::Nothing {
                        St::Return(None, m.line)
                    } else {
                        St::Return(Some(Ex::Bool(false)), m.line)
                    },
                    m.line,
                )
            }),
        };
        let truth = m.returns != Returns::Nothing;
        match read {
            Ok(s) => funcs.push(Func {
                ret: if truth { "bool" } else { "void" }.into(),
                name: m.name.clone(),
                params,
                body: vec![s],
                line: m.line,
                error: None,
                calls: Vec::new(),
            }),
            Err(e) => funcs.push(Func {
                ret: "void".into(),
                name: m.name.clone(),
                params: vec![self_param.clone()],
                body: Vec::new(),
                line: m.line,
                error: Some(e),
                calls: Vec::new(),
            }),
        }
    }
    Ok(Lowered {
        unit: Unit {
            enums: enums
                .into_iter()
                .map(|(e, _)| e)
                .filter(|e| e.names[0] == state_enum)
                .collect(),
            structs: structs
                .into_iter()
                .filter(|s| s.names[0] == structure)
                .collect(),
            funcs,
        },
        structure,
        state_enum,
        state_field,
        constructor,
        defines,
        outside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_strings_lifetimes_and_comments_are_one_token_each() {
        let t = tokens(
            "let x = 1_000u16 + 0x1F; /* a /* nested */ b */ r#\"raw \" s\"# 'a' &'b u8 // end",
        )
        .unwrap();
        let shown: Vec<String> = t
            .iter()
            .map(|t| match &t.t {
                Tok::Id(w) => w.clone(),
                Tok::Num(n) => n.to_string(),
                Tok::Op(o) => o.clone(),
                Tok::Str => "S".into(),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "let", "x", "=", "1000", "+", "31", ";", "S", "S", "&", "'", "u8"
            ]
        );
        assert!(tokens("let f = 1.5;").is_err());
    }

    #[test]
    fn a_match_on_the_state_becomes_the_dispatch() {
        let src = "enum S { A, B }\nstruct O { s: S, n: u8 }\nimpl O {\n    fn new() -> Self { O { s: S::A, n: 0 } }\n    pub fn go(&mut self) -> bool {\n        match self.s {\n            S::A if self.n < 3 => { self.n += 1; true }\n            S::A => { self.s = S::B; true }\n            _ => false,\n        }\n    }\n}\n";
        let l = read(src).unwrap();
        assert_eq!(
            (
                l.structure.as_str(),
                l.state_field.as_str(),
                l.state_enum.as_str()
            ),
            ("O", "s", "S")
        );
        assert_eq!(l.constructor, "O::new");
        let go = l.unit.funcs.iter().find(|f| f.name == "go").unwrap();
        assert!(go.error.is_none(), "{:?}", go.error);
        let St::Switch(_, groups, _) = &go.body[0] else {
            panic!("{:?}", go.body)
        };
        // A and B behave differently: two groups.
        assert_eq!(groups.len(), 2, "{groups:?}");
    }

    /// The event `go` of an object `O { s: S, n: u8 }` whose `impl` also
    /// holds `more`: its error, if it is refused.
    fn go(body: &str, more: &str) -> Option<String> {
        let src = format!(
            "enum S {{ A, B }}\nstruct O {{ s: S, n: u8 }}\nimpl O {{\n    fn new() -> Self {{ O {{ s: S::A, n: 0 }} }}\n    pub fn go(&mut self, k: u8) -> bool {{\n{body}\n    }}\n{more}\n}}\n"
        );
        let l = read(&src).unwrap();
        let f = l.unit.funcs.iter().find(|f| f.name == "go").unwrap();
        f.error.as_ref().map(|e| e.message.clone())
    }

    #[test]
    fn lets_queries_helpers_and_matches_are_read_where_used() {
        let q = "    fn small(&self, m: u8) -> bool { let t = self.n + m; t < 9 }\n    fn bump(&mut self, by: u8) { self.n += by; }\n    fn here(&self) -> bool { matches!(self.s, S::A | S::B if self.n < 9) }";
        let ok = "if !self.here() { return false; }\nlet twice = k + k;\nif self.small(twice) { self.bump(twice); true } else { let m = self.n; self.s = S::B; m < 3 }";
        assert_eq!(go(ok, q), None);
        // A branch's assignment does not reach the other branch.
        let branches =
            "let m = self.n + k;\nif k > 1 { self.n = 0; true } else { self.n = m; true }";
        assert_eq!(go(branches, ""), None);
    }

    #[test]
    fn what_inlining_cannot_read_faithfully_is_refused() {
        let refused = |body: &str, more: &str, why: &str| {
            let e = go(body, more).unwrap_or_default();
            assert!(e.contains(why), "{body}: {e}");
        };
        refused(
            "let m = self.n;\nself.n = 1;\nm < 3",
            "",
            "read after the field n",
        );
        refused(
            "let m = self.n;\nself.bump();\nm < 3",
            "    fn bump(&mut self) { self.n += 1; }",
            "read after the field n",
        );
        refused("let mut m = 1;\ntrue", "", "`let mut`");
        refused(
            "self.again();\ntrue",
            "    fn again(&mut self) { self.again(); }",
            "calls itself",
        );
        refused(
            "self.early();\ntrue",
            "    fn early(&mut self) { if self.n > 1 { return; } self.n = 1; }",
            "returns early",
        );
        refused(
            "self.f(1)",
            "    fn f(&self) -> bool { true }",
            "takes 0 values, called with 1",
        );
    }
}
