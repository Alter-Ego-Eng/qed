//! A reader for the subset of Python that classes in the state idiom use
//! (step 20d): an `Enum` of states, a class whose `__init__` sets a field
//! to one of them and its other fields to constants, and methods made of
//! `if`, `elif`, `else`, `match`, assignments to fields, `return`, `raise`,
//! `assert` and `pass`. Module and class constants (`LIMIT = 10`) stand
//! for their numbers. Anything else in a method is refused with its line;
//! methods whose names start with `_`, decorated methods, functions and
//! other classes stay outside the model and are listed.
//!
//! Each event is read state by state: its tests of the state are decided
//! for each state, so an `if`/`elif` chain, a guard clause
//! (`if self.state != State.IDLE: return False`) and a `match` all become
//! the same dispatch, the one the C lifter reads from a `switch`.

use std::collections::{BTreeMap, BTreeSet};

use crate::c::{Define, Enum, Ex, Field, Func, Param, St, Struct, Unit};

#[derive(Debug, Clone, PartialEq, Eq)]
enum T {
    Name(String),
    Int(i64),
    Float,
    Str,
    Op(String),
    Newline,
    Indent,
    Dedent,
}

#[derive(Debug, Clone)]
struct Tk {
    t: T,
    line: u32,
}

/// An error with the line of the Python it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: u32,
    pub message: String,
}

type R<X> = std::result::Result<X, Error>;

fn err<X>(line: u32, m: impl Into<String>) -> R<X> {
    Err(Error {
        line,
        message: m.into(),
    })
}

const OPS3: [&str; 5] = ["**=", "//=", ">>=", "<<=", "..."];
const OPS2: [&str; 19] = [
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "->", "**", "//", "<<", ">>", ":=", "&=",
    "|=", "^=", "@=",
];

fn tokens(src: &str) -> R<Vec<Tk>> {
    let c: Vec<char> = src.chars().collect();
    let mut out: Vec<Tk> = Vec::new();
    let mut indents = vec![0usize];
    let (mut i, mut line, mut depth, mut start) = (0usize, 1u32, 0i32, true);
    while i < c.len() {
        if start && depth == 0 {
            // The indentation of a logical line; blank and comment lines
            // have none.
            let mut col = 0;
            let mut j = i;
            while j < c.len() && (c[j] == ' ' || c[j] == '\t') {
                col = if c[j] == '\t' {
                    (col / 8 + 1) * 8
                } else {
                    col + 1
                };
                j += 1;
            }
            if j >= c.len() || c[j] == '\n' || c[j] == '#' || c[j] == '\r' {
                while j < c.len() && c[j] != '\n' {
                    j += 1;
                }
                i = j + 1;
                line += 1;
                continue;
            }
            let top = *indents.last().expect("never empty");
            if col > top {
                indents.push(col);
                out.push(Tk { t: T::Indent, line });
            }
            while col < *indents.last().expect("never empty") {
                indents.pop();
                out.push(Tk { t: T::Dedent, line });
            }
            if col != *indents.last().expect("never empty") {
                return err(line, "an indentation that matches no outer block");
            }
            i = j;
            start = false;
            continue;
        }
        let ch = c[i];
        if ch == '\n' {
            if depth == 0 && out.last().is_some_and(|t| t.t != T::Newline) {
                out.push(Tk {
                    t: T::Newline,
                    line,
                });
            }
            line += 1;
            i += 1;
            // Inside brackets a line goes on.
            start = depth == 0;
            continue;
        }
        if ch == '\\' && c.get(i + 1) == Some(&'\n') {
            line += 1;
            i += 2;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // A string, with its prefix (`r`, `b`, `f`, ...).
        let mut q = i;
        while q < c.len() && q - i < 2 && matches!(c[q].to_ascii_lowercase(), 'r' | 'b' | 'f' | 'u')
        {
            q += 1;
        }
        if q < c.len() && (c[q] == '"' || c[q] == '\'') {
            let quote = c[q];
            let triple = c.get(q + 1) == Some(&quote) && c.get(q + 2) == Some(&quote);
            let at = line;
            let mut j = q + if triple { 3 } else { 1 };
            loop {
                if j >= c.len() {
                    return err(at, "a string that does not end");
                }
                if c[j] == '\\' {
                    if c.get(j + 1) == Some(&'\n') {
                        line += 1;
                    }
                    j += 2;
                    continue;
                }
                if c[j] == '\n' {
                    if !triple {
                        return err(at, "a string that does not end on its line");
                    }
                    line += 1;
                }
                if c[j] == quote
                    && (!triple || (c.get(j + 1) == Some(&quote) && c.get(j + 2) == Some(&quote)))
                {
                    j += if triple { 3 } else { 1 };
                    break;
                }
                j += 1;
            }
            out.push(Tk {
                t: T::Str,
                line: at,
            });
            i = j;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tk {
                t: T::Name(c[s..i].iter().collect()),
                line,
            });
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let s = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '.') {
                i += 1;
            }
            let text: String = c[s..i].iter().filter(|x| **x != '_').collect();
            let lower = text.to_ascii_lowercase();
            let n = if let Some(h) = lower.strip_prefix("0x") {
                i64::from_str_radix(h, 16).ok()
            } else if let Some(o) = lower.strip_prefix("0o") {
                i64::from_str_radix(o, 8).ok()
            } else if let Some(b) = lower.strip_prefix("0b") {
                i64::from_str_radix(b, 2).ok()
            } else {
                text.parse::<i64>().ok()
            };
            match n {
                Some(n) => out.push(Tk { t: T::Int(n), line }),
                None if lower.contains(['.', 'e', 'j']) => out.push(Tk { t: T::Float, line }),
                None => return err(line, format!("the number {text} is not read")),
            }
            continue;
        }
        if !ch.is_ascii() {
            return err(line, format!("the character {ch:?} is not read"));
        }
        let three: String = c[i..(i + 3).min(c.len())].iter().collect();
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        let op = if OPS3.contains(&three.as_str()) {
            three
        } else if OPS2.contains(&two.as_str()) {
            two
        } else {
            ch.to_string()
        };
        match op.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        i += op.len();
        out.push(Tk { t: T::Op(op), line });
    }
    if out.last().is_some_and(|t| t.t != T::Newline) {
        out.push(Tk {
            t: T::Newline,
            line,
        });
    }
    while indents.len() > 1 {
        indents.pop();
        out.push(Tk { t: T::Dedent, line });
    }
    Ok(out)
}

/// A method of a class, as written.
#[derive(Debug, Clone)]
pub struct Method {
    pub name: String,
    /// Its parameters after `self`, with their annotations.
    pub params: Vec<(String, Option<String>)>,
    pub ret: Option<String>,
    pub body: Vec<St>,
    /// The annotations of `self.x: T = ...`.
    pub annotations: Vec<(String, String)>,
    pub decorated: bool,
    pub line: u32,
    /// Why its body is not read, if it is not: it matters only if the
    /// method is an event.
    pub error: Option<Error>,
    /// `__init__` only: fields set to what cannot be read (a call, text,
    /// a parameter's value), with why and where; they stay outside the
    /// model.
    pub opaque: Vec<(String, String, u32)>,
    /// `__init__` only: statements set aside (calls, local variables,
    /// loops), with why and where.
    pub aside: Vec<(String, u32)>,
    /// Calls made as statements, on something other than self and not
    /// given self (`log.debug(...)`): what they call, and where. They are
    /// assumed not to change the object.
    pub calls: Vec<(String, u32)>,
}

/// A class, as written: an enumeration (its members) or a class of objects.
#[derive(Debug, Clone)]
pub struct Class {
    pub name: String,
    pub bases: Vec<String>,
    pub members: Vec<String>,
    pub constants: Vec<Define>,
    pub methods: Vec<Method>,
    pub line: u32,
    /// Decorated (`@dataclass`, ...): its fields are not those `__init__`
    /// sets as written.
    pub decorated: bool,
    /// Why its body is not read, if it is not: it matters only if the
    /// class is the object.
    pub error: Option<Error>,
    /// Class attributes that are not constants: name, why, line.
    pub attributes: Vec<(String, String, u32)>,
}

impl Class {
    /// Whether it is an enumeration (`Enum`, `IntEnum`, `StrEnum`).
    pub fn is_enum(&self) -> bool {
        self.bases.iter().any(|b| {
            matches!(
                b.rsplit('.').next().unwrap_or(""),
                "Enum" | "IntEnum" | "StrEnum"
            )
        })
    }
}

/// A module, as written.
#[derive(Debug, Clone, Default)]
pub struct Module {
    pub classes: Vec<Class>,
    pub constants: Vec<Define>,
    /// Functions and other statements outside classes, by name and line.
    pub outside: Vec<(String, u32)>,
}

struct P {
    t: Vec<Tk>,
    i: usize,
    /// Reading `__init__`: what cannot be read is set aside, not refused.
    lenient: bool,
    /// Fields `__init__` sets to what cannot be read, with why.
    opaque: Vec<(String, String, u32)>,
    /// Statements of `__init__` set aside, with why.
    aside: Vec<(String, u32)>,
    /// Calls made as statements in the method being read.
    calls: Vec<(String, u32)>,
}

impl P {
    fn peek(&self) -> &T {
        self.t.get(self.i).map_or(&T::Newline, |t| &t.t)
    }

    fn peek_at(&self, k: usize) -> &T {
        self.t.get(self.i + k).map_or(&T::Newline, |t| &t.t)
    }

    fn line(&self) -> u32 {
        self.t.get(self.i).or(self.t.last()).map_or(1, |t| t.line)
    }

    fn done(&self) -> bool {
        self.i >= self.t.len()
    }

    fn next(&mut self) -> T {
        let t = self.peek().clone();
        self.i += 1;
        t
    }

    fn is_op(&self, o: &str) -> bool {
        matches!(self.peek(), T::Op(x) if x == o)
    }

    fn is_name(&self, n: &str) -> bool {
        matches!(self.peek(), T::Name(x) if x == n)
    }

    fn eat_op(&mut self, o: &str) -> bool {
        if self.is_op(o) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn eat_name(&mut self, n: &str) -> bool {
        if self.is_name(n) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn op(&mut self, o: &str) -> R<()> {
        if self.eat_op(o) {
            Ok(())
        } else {
            err(self.line(), format!("expected \"{o}\""))
        }
    }

    fn name(&mut self) -> R<String> {
        match self.next() {
            T::Name(n) => Ok(n),
            _ => {
                self.i -= 1;
                err(self.line(), "expected a name")
            }
        }
    }

    /// The end of a simple statement: a newline or `;`.
    fn end_simple(&mut self) -> R<()> {
        if self.eat_op(";") {
            return Ok(());
        }
        match self.peek() {
            T::Newline => {
                self.i += 1;
                Ok(())
            }
            T::Dedent => Ok(()),
            _ => err(self.line(), "expected the end of the statement"),
        }
    }

    /// Skip to the end of a simple statement.
    fn skip_simple(&mut self) {
        let mut depth = 0i32;
        while !self.done() {
            match self.peek() {
                T::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => depth += 1,
                T::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => depth -= 1,
                T::Op(o) if o == ";" && depth <= 0 => {
                    self.i += 1;
                    return;
                }
                T::Newline if depth <= 0 => {
                    self.i += 1;
                    return;
                }
                T::Dedent if depth <= 0 => return,
                _ => {}
            }
            self.i += 1;
        }
    }

    /// Skip a compound statement: its header, then its block.
    fn skip_compound(&mut self) {
        let mut depth = 0i32;
        while !self.done() {
            match self.next() {
                T::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => depth += 1,
                T::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => depth -= 1,
                T::Op(o) if o == ":" && depth == 0 => break,
                _ => {}
            }
        }
        if *self.peek() == T::Newline {
            self.i += 1;
            if *self.peek() == T::Indent {
                self.i += 1;
                let mut n = 1;
                while !self.done() && n > 0 {
                    match self.next() {
                        T::Indent => n += 1,
                        T::Dedent => n -= 1,
                        _ => {}
                    }
                }
            }
        } else {
            self.skip_simple();
        }
        // `elif`, `else`, `except`, `finally` continue the statement.
        if ["elif", "else", "except", "finally"]
            .iter()
            .any(|k| self.is_name(k))
        {
            self.skip_compound();
        }
    }

    /// Skip a statement: a compound one (a `:` then a block) or a simple
    /// one.
    fn skip_compound_or_simple(&mut self) {
        let mut depth = 0i32;
        let mut k = self.i;
        while let Some(t) = self.t.get(k) {
            match &t.t {
                T::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => depth += 1,
                T::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => depth -= 1,
                T::Op(o)
                    if o == ":"
                        && depth == 0
                        && matches!(self.t.get(k + 1).map(|t| &t.t), Some(T::Newline)) =>
                {
                    self.skip_compound();
                    return;
                }
                T::Newline | T::Dedent if depth <= 0 => break,
                _ => {}
            }
            k += 1;
        }
        self.skip_simple();
    }

    /// An annotation, as its text: `int`, `bool`, `Optional[int]`.
    fn annotation(&mut self) -> String {
        let mut s = String::new();
        let mut depth = 0i32;
        loop {
            match self.peek() {
                T::Op(o) if matches!(o.as_str(), "[" | "(") => depth += 1,
                T::Op(o) if matches!(o.as_str(), "]" | ")") && depth > 0 => depth -= 1,
                T::Op(o) if depth == 0 && matches!(o.as_str(), "," | ")" | "=" | ":") => break,
                T::Newline | T::Dedent | T::Indent => break,
                _ => {}
            }
            match self.next() {
                T::Name(n) => s.push_str(&n),
                T::Op(o) => s.push_str(&o),
                T::Int(n) => s.push_str(&n.to_string()),
                _ => s.push('?'),
            }
        }
        s
    }
}

/// Read a module.
pub fn parse(src: &str) -> R<Module> {
    let mut p = P {
        t: tokens(src)?,
        i: 0,
        lenient: false,
        opaque: Vec::new(),
        aside: Vec::new(),
        calls: Vec::new(),
    };
    let mut m = Module::default();
    let mut decorated = false;
    while !p.done() {
        let line = p.line();
        if p.is_op("@") {
            p.skip_simple();
            decorated = true;
            continue;
        }
        match p.peek().clone() {
            T::Newline => p.i += 1,
            T::Indent | T::Dedent => return err(line, "an indented block where none belongs"),
            T::Name(n) if n == "class" => {
                let mut c = class(&mut p)?;
                c.decorated = decorated;
                m.classes.push(c);
            }
            T::Name(n) if n == "def" || n == "async" => {
                p.i += 1;
                p.eat_name("def");
                let name = p.name().unwrap_or_default();
                m.outside.push((format!("the function {name}"), line));
                p.skip_compound();
            }
            T::Name(n)
                if matches!(
                    n.as_str(),
                    "if" | "for" | "while" | "try" | "with" | "match"
                ) =>
            {
                p.skip_compound();
            }
            T::Name(n) if n == "import" || n == "from" => p.skip_simple(),
            T::Name(n) => {
                if let Some(d) = constant(&mut p, &n, line) {
                    m.constants.push(d);
                } else {
                    p.skip_simple();
                }
            }
            _ => p.skip_simple(),
        }
        decorated = false;
    }
    Ok(m)
}

/// The line of the first compound assignment (`+=`, `-=`, ...), if any.
pub fn compound_at(src: &str) -> Option<u32> {
    tokens(src).ok()?.iter().find_map(|t| match &t.t {
        T::Op(o)
            if o.len() >= 2
                && o.ends_with('=')
                && !matches!(o.as_str(), "==" | "!=" | "<=" | ">=") =>
        {
            Some(t.line)
        }
        _ => None,
    })
}

/// `NAME = 12` (also `NAME: int = -3`, `NAME = (5)`): a named constant.
/// Leaves the parser after the statement when it is one, else where it was.
fn constant(p: &mut P, name: &str, line: u32) -> Option<Define> {
    let at = p.i;
    p.i += 1;
    if p.eat_op(":") {
        let _ = p.annotation();
    }
    if p.eat_op("=") {
        let paren = p.eat_op("(");
        let neg = p.eat_op("-");
        if let T::Int(n) = p.peek().clone() {
            p.i += 1;
            if (!paren || p.eat_op(")")) && matches!(p.peek(), T::Newline | T::Dedent) {
                p.eat_op(";");
                if *p.peek() == T::Newline {
                    p.i += 1;
                }
                return Some(Define {
                    name: name.to_string(),
                    value: if neg { -n } else { n },
                    line,
                });
            }
        }
    }
    p.i = at;
    None
}

fn class(p: &mut P) -> R<Class> {
    let line = p.line();
    p.i += 1;
    let name = p.name()?;
    let mut bases = Vec::new();
    if p.eat_op("(") {
        while !p.eat_op(")") {
            let b = p.annotation();
            if !b.is_empty() {
                bases.push(b);
            }
            if !p.eat_op(",") && !p.is_op(")") {
                return err(p.line(), "expected \",\" or \")\" in the bases of a class");
            }
        }
    }
    p.op(":")?;
    let mut c = Class {
        name,
        bases,
        members: Vec::new(),
        constants: Vec::new(),
        methods: Vec::new(),
        line,
        decorated: false,
        error: None,
        attributes: Vec::new(),
    };
    if *p.peek() != T::Newline {
        p.skip_simple();
        return Ok(c);
    }
    p.i += 1;
    if *p.peek() != T::Indent {
        return err(p.line(), "expected the indented body of the class");
    }
    p.i += 1;
    let enumeration = c.is_enum();
    let mut decorated = false;
    loop {
        let line = p.line();
        match p.peek().clone() {
            T::Dedent => {
                p.i += 1;
                break;
            }
            T::Newline => p.i += 1,
            T::Str => p.skip_simple(),
            T::Name(n) if n == "pass" => p.skip_simple(),
            T::Op(o) if o == "@" => {
                p.skip_simple();
                decorated = true;
            }
            T::Name(n) if n == "async" => {
                p.i += 1;
                let at = p.i;
                p.eat_name("def");
                let name = p.name().unwrap_or_default();
                p.i = at;
                p.skip_compound();
                c.methods.push(Method {
                    name,
                    params: Vec::new(),
                    ret: None,
                    body: Vec::new(),
                    annotations: Vec::new(),
                    decorated,
                    line,
                    error: Some(Error {
                        line,
                        message: "an `async` method: not lifted yet".into(),
                    }),
                    opaque: Vec::new(),
                    aside: Vec::new(),
                    calls: Vec::new(),
                });
                decorated = false;
            }
            T::Name(n) if n == "def" => {
                let at = p.i;
                let mut m = match method(p) {
                    Ok(m) => m,
                    Err(e) => {
                        p.i = at + 1;
                        let name = p.name().unwrap_or_default();
                        p.i = at;
                        p.skip_compound();
                        Method {
                            name,
                            params: Vec::new(),
                            ret: None,
                            body: Vec::new(),
                            annotations: Vec::new(),
                            decorated: false,
                            line,
                            error: Some(e),
                            opaque: Vec::new(),
                            aside: Vec::new(),
                            calls: Vec::new(),
                        }
                    }
                };
                m.decorated = decorated;
                decorated = false;
                c.methods.push(m);
            }
            T::Name(n) if enumeration => {
                p.i += 1;
                if !p.is_op("=") {
                    return err(line, format!("{n} in an enumeration is not a member"));
                }
                p.skip_simple();
                c.members.push(n);
            }
            T::Name(n) => {
                if let Some(d) = constant(p, &n, line) {
                    c.constants.push(d);
                } else {
                    // Outside the model: an event that reads it is not
                    // lifted.
                    let why = if matches!(p.peek_at(1), T::Op(o) if o == ":") {
                        "declared at class level"
                    } else {
                        "a class attribute that is not a constant"
                    };
                    c.attributes.push((n.clone(), why.to_string(), line));
                    p.skip_compound_or_simple();
                }
            }
            T::Indent => return err(line, "an indented block where none belongs"),
            _ => {
                c.error.get_or_insert(Error {
                    line,
                    message: "a statement in the body of a class: not lifted yet".into(),
                });
                p.skip_compound_or_simple();
            }
        }
    }
    Ok(c)
}

fn method(p: &mut P) -> R<Method> {
    let line = p.line();
    p.calls.clear();
    p.i += 1;
    let name = p.name()?;
    p.op("(")?;
    let mut params = Vec::new();
    let mut first = true;
    let init = name == "__init__";
    while !p.eat_op(")") {
        if p.is_op("*") || p.is_op("**") || p.is_op("/") {
            if !init {
                return err(
                    line,
                    format!("{name} takes variable or marked parameters: not lifted yet"),
                );
            }
            // `*args`, `**kwargs`, `*`, `/`: they only set fields that
            // stay outside the model.
            p.i += 1;
            if let T::Name(_) = p.peek() {
                p.i += 1;
            }
            if p.eat_op(":") {
                let _ = p.annotation();
            }
            if !p.eat_op(",") && !p.is_op(")") {
                return err(p.line(), "expected \",\" or \")\" in the parameters");
            }
            continue;
        }
        let n = p.name()?;
        let ann = if p.eat_op(":") {
            Some(p.annotation())
        } else {
            None
        };
        if p.is_op("=") {
            if !init {
                return err(
                    line,
                    format!("the parameter {n} of {name} has a default value: not lifted yet"),
                );
            }
            // A default of `__init__`: its value is the code's business.
            p.i += 1;
            let mut depth = 0i32;
            while !p.done() {
                match p.peek() {
                    T::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => depth += 1,
                    T::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    T::Op(o) if o == "," && depth == 0 => break,
                    _ => {}
                }
                p.i += 1;
            }
        }
        if first {
            if n != "self" {
                return err(line, format!("{name} does not take self first"));
            }
            first = false;
        } else {
            params.push((n, ann));
        }
        if !p.eat_op(",") && !p.is_op(")") {
            return err(p.line(), "expected \",\" or \")\" in the parameters");
        }
    }
    if first {
        return err(line, format!("{name} takes no self: not lifted yet"));
    }
    let ret = if p.eat_op("->") {
        Some(p.annotation())
    } else {
        None
    };
    p.op(":")?;
    let mut annotations = Vec::new();
    p.lenient = init;
    let body = block(p, &mut annotations);
    p.lenient = false;
    let body = body?;
    Ok(Method {
        name,
        params,
        ret,
        body,
        annotations,
        decorated: false,
        line,
        error: None,
        opaque: std::mem::take(&mut p.opaque),
        aside: std::mem::take(&mut p.aside),
        calls: std::mem::take(&mut p.calls),
    })
}

/// A block: indented statements, or simple statements on the line of its
/// `:`.
fn block(p: &mut P, ann: &mut Vec<(String, String)>) -> R<Vec<St>> {
    let mut out = Vec::new();
    if *p.peek() != T::Newline {
        loop {
            simple(p, &mut out, ann)?;
            if matches!(
                p.t.get(p.i.saturating_sub(1)).map(|t| &t.t),
                Some(T::Newline)
            ) || matches!(p.peek(), T::Dedent)
                || p.done()
            {
                break;
            }
        }
        return Ok(out);
    }
    p.i += 1;
    if *p.peek() != T::Indent {
        return err(p.line(), "expected an indented block");
    }
    p.i += 1;
    loop {
        match p.peek() {
            T::Dedent => {
                p.i += 1;
                break;
            }
            T::Newline => p.i += 1,
            _ if p.done() => break,
            _ => {
                let at = p.i;
                match statement(p, &mut out, ann) {
                    Ok(()) => {}
                    Err(e) if p.lenient => {
                        // `self.x = <what cannot be read>` leaves x outside
                        // the model; another statement is set aside.
                        let field = match (
                            &p.t[at].t,
                            p.t.get(at + 1).map(|t| &t.t),
                            p.t.get(at + 2).map(|t| &t.t),
                            p.t.get(at + 3).map(|t| &t.t),
                        ) {
                            (T::Name(s), Some(T::Op(d)), Some(T::Name(f)), Some(T::Op(o)))
                                if s == "self" && d == "." && matches!(o.as_str(), "=" | ":") =>
                            {
                                Some(f.clone())
                            }
                            _ => None,
                        };
                        p.i = at;
                        p.skip_compound_or_simple();
                        match field {
                            Some(f) => p.opaque.push((f, e.message, e.line)),
                            None => p.aside.push((e.message, e.line)),
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    }
    Ok(out)
}

fn statement(p: &mut P, out: &mut Vec<St>, ann: &mut Vec<(String, String)>) -> R<()> {
    let line = p.line();
    if p.eat_name("if") {
        out.push(if_rest(p, line, ann)?);
        return Ok(());
    }
    if p.eat_name("match") {
        let subject = expr(p)?;
        p.op(":")?;
        if *p.peek() != T::Newline {
            return err(line, "expected the cases of the match on their own lines");
        }
        p.i += 1;
        if *p.peek() != T::Indent {
            return err(p.line(), "expected the indented cases of the match");
        }
        p.i += 1;
        let mut cases: Vec<(Option<Ex>, Vec<St>, u32)> = Vec::new();
        loop {
            match p.peek() {
                T::Dedent => {
                    p.i += 1;
                    break;
                }
                T::Newline => p.i += 1,
                _ => {
                    let cl = p.line();
                    if !p.eat_name("case") {
                        return err(cl, "expected a case");
                    }
                    if cases.last().is_some_and(|c| c.0.is_none()) {
                        return err(cl, "a case after the wildcard case _");
                    }
                    let mut alts: Vec<Ex> = Vec::new();
                    let mut wild = false;
                    loop {
                        if p.eat_name("_") {
                            wild = true;
                        } else {
                            let v = primary(p)?;
                            if !matches!(v, Ex::Name(_) | Ex::Num(_) | Ex::Bool(_)) {
                                return err(
                                    cl,
                                    "a case pattern other than a constant: not lifted yet",
                                );
                            }
                            alts.push(v);
                        }
                        if !p.eat_op("|") {
                            break;
                        }
                    }
                    if p.is_name("if") {
                        return err(cl, "a case with a guard: not lifted yet");
                    }
                    p.op(":")?;
                    let body = block(p, ann)?;
                    let cond = if wild {
                        None
                    } else {
                        alts.into_iter()
                            .map(|v| Ex::Bin("==".into(), Box::new(subject.clone()), Box::new(v)))
                            .reduce(|a, b| Ex::Bin("||".into(), Box::new(a), Box::new(b)))
                    };
                    cases.push((cond, body, cl));
                }
            }
        }
        // The cases as a chain of `if`s; no case matched does nothing.
        let mut rest: Option<Vec<St>> = None;
        for (cond, body, cl) in cases.into_iter().rev() {
            rest = Some(match cond {
                None => body,
                Some(c) => vec![St::If(c, body, rest, cl)],
            });
        }
        out.extend(rest.unwrap_or_default());
        return Ok(());
    }
    for k in [
        "for", "while", "try", "with", "def", "class", "async", "global", "nonlocal", "del",
        "import", "from", "lambda", "yield", "await",
    ] {
        if p.is_name(k) {
            return err(line, format!("`{k}` in a method: not lifted yet"));
        }
    }
    simple(p, out, ann)
}

/// `if` after its keyword (also `elif`), with its `elif`s and `else`.
fn if_rest(p: &mut P, line: u32, ann: &mut Vec<(String, String)>) -> R<St> {
    let c = expr(p)?;
    p.op(":")?;
    let then = block(p, ann)?;
    let other = if p.is_name("elif") {
        let l = p.line();
        p.i += 1;
        Some(vec![if_rest(p, l, ann)?])
    } else if p.eat_name("else") {
        p.op(":")?;
        Some(block(p, ann)?)
    } else {
        None
    };
    Ok(St::If(c, then, other, line))
}

fn simple(p: &mut P, out: &mut Vec<St>, ann: &mut Vec<(String, String)>) -> R<()> {
    let line = p.line();
    if p.eat_name("pass") {
        return p.end_simple();
    }
    if p.eat_name("return") {
        let e = if matches!(p.peek(), T::Newline | T::Dedent) || p.is_op(";") {
            None
        } else if p.is_name("None") && matches!(p.peek_at(1), T::Newline | T::Dedent) {
            p.i += 1;
            None
        } else {
            Some(expr(p)?)
        };
        out.push(St::Return(e, line));
        return p.end_simple();
    }
    if p.eat_name("raise") {
        p.skip_simple();
        out.push(St::Raise(line));
        return Ok(());
    }
    if p.eat_name("assert") {
        let c = expr(p)?;
        if p.eat_op(",") {
            p.skip_simple();
        } else {
            p.end_simple()?;
        }
        out.push(St::If(
            Ex::Un('!', Box::new(c)),
            vec![St::Raise(line)],
            None,
            line,
        ));
        return Ok(());
    }
    if p.is_name("break") || p.is_name("continue") {
        return err(line, "`break` or `continue` outside a loop");
    }
    if *p.peek() == T::Str {
        // A docstring.
        p.skip_simple();
        return Ok(());
    }
    // `self.x = e`, `self.x: T = e`, `self.x += e`.
    if p.is_name("self") && matches!(p.peek_at(1), T::Op(o) if o == ".") {
        if let T::Name(f) = p.peek_at(2).clone() {
            let assign_op = match p.peek_at(3) {
                T::Op(o) if matches!(o.as_str(), "=" | ":" | "+=" | "-=" | "*=") => Some(o.clone()),
                _ => None,
            };
            if let Some(o) = assign_op {
                p.i += 4;
                let e = match o.as_str() {
                    "=" => expr(p)?,
                    ":" => {
                        let a = p.annotation();
                        ann.push((f.clone(), a));
                        if !p.eat_op("=") {
                            return err(
                                line,
                                format!("self.{f} is annotated but not given a value"),
                            );
                        }
                        expr(p)?
                    }
                    _ => {
                        let r = expr(p)?;
                        let op = &o[..1];
                        Ex::Bin(op.into(), Box::new(Ex::Field(f.clone())), Box::new(r))
                    }
                };
                out.push(St::Assign(f, e, line));
                return p.end_simple();
            }
        }
    }
    if let Some((callee, end)) = call_statement(p) {
        p.calls.push((callee, line));
        p.i = end;
        return p.end_simple();
    }
    if let T::Name(n) = p.peek().clone()
        && matches!(p.peek_at(1), T::Op(o) if matches!(o.as_str(), "=" | "+=" | "-=" | ":"))
    {
        return err(
            line,
            format!("the local variable {n}: not lifted yet (set a field of self instead)"),
        );
    }
    let e = expr(p);
    match e {
        Ok(_) => err(
            line,
            "an expression whose value is not used: not lifted yet",
        ),
        Err(e) => Err(e),
    }
}

/// A call made as a statement, whose value is not used, on something other
/// than self and not given self: `log.debug("...", self.x)`, `print(...)`.
/// What it calls, and the position after it. Its arguments may read fields
/// but not call methods of self or pass self itself, nor assign (`:=`).
fn call_statement(p: &P) -> Option<(String, usize)> {
    let mut i = p.i;
    let mut callee = String::new();
    loop {
        match &p.t.get(i)?.t {
            T::Name(n) if n != "self" && !RESERVED_PY.contains(&n.as_str()) => callee.push_str(n),
            _ => return None,
        }
        i += 1;
        match &p.t.get(i)?.t {
            T::Op(o) if o == "." => {
                callee.push('.');
                i += 1;
            }
            T::Op(o) if o == "(" => break,
            _ => return None,
        }
    }
    let mut depth = 0i32;
    loop {
        let t = &p.t.get(i)?.t;
        match t {
            T::Op(o) if matches!(o.as_str(), "(" | "[" | "{") => depth += 1,
            T::Op(o) if matches!(o.as_str(), ")" | "]" | "}") => {
                depth -= 1;
                if depth == 0 {
                    i += 1;
                    break;
                }
            }
            T::Op(o) if o == ":=" => return None,
            T::Name(n) if n == "self" => {
                // `self.f` and `self.f.g` read; `self.m(...)`,
                // `self.f.m(...)` and `self` alone could change the object.
                let mut j = i + 1;
                while matches!(p.t.get(j).map(|t| &t.t), Some(T::Op(o)) if o == ".")
                    && matches!(p.t.get(j + 1).map(|t| &t.t), Some(T::Name(_)))
                {
                    j += 2;
                }
                let called = matches!(p.t.get(j).map(|t| &t.t), Some(T::Op(o)) if o == "(");
                if j == i + 1 || called {
                    return None;
                }
            }
            T::Newline | T::Indent | T::Dedent => return None,
            _ => {}
        }
        i += 1;
    }
    // Nothing after the call but the end of the statement.
    match p.t.get(i).map(|t| &t.t) {
        None | Some(T::Newline | T::Dedent) => Some((callee, i)),
        Some(T::Op(o)) if o == ";" => Some((callee, i)),
        _ => None,
    }
}

/// Python keywords that cannot start a call statement.
const RESERVED_PY: &[&str] = &[
    "return", "raise", "assert", "del", "global", "nonlocal", "import", "from", "pass", "yield",
    "await", "lambda", "not", "if", "while", "for", "with", "try", "class", "def", "super",
];

fn expr(p: &mut P) -> R<Ex> {
    let mut l = and_expr(p)?;
    while p.eat_name("or") {
        let r = and_expr(p)?;
        l = Ex::Bin("||".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

fn and_expr(p: &mut P) -> R<Ex> {
    let mut l = not_expr(p)?;
    while p.eat_name("and") {
        let r = not_expr(p)?;
        l = Ex::Bin("&&".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

fn not_expr(p: &mut P) -> R<Ex> {
    if p.eat_name("not") {
        return Ok(Ex::Un('!', Box::new(not_expr(p)?)));
    }
    comparison(p)
}

/// A comparison, chained as Python chains them: `a < b <= c` is
/// `a < b and b <= c`.
fn comparison(p: &mut P) -> R<Ex> {
    let line = p.line();
    let mut left = arith(p)?;
    let mut all: Option<Ex> = None;
    loop {
        let op = match p.peek().clone() {
            T::Op(o) if matches!(o.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") => {
                p.i += 1;
                o
            }
            T::Name(n) if n == "is" => {
                p.i += 1;
                if p.eat_name("not") {
                    "!=".into()
                } else {
                    "==".into()
                }
            }
            T::Name(n) if n == "in" => {
                p.i += 1;
                "in".into()
            }
            T::Name(n) if n == "not" && matches!(p.peek_at(1), T::Name(x) if x == "in") => {
                p.i += 2;
                "not in".into()
            }
            _ => break,
        };
        let (c, right) = if op == "in" || op == "not in" {
            // Membership in a literal: `x in (A, B)`.
            let close = match p.next() {
                T::Op(o) if o == "(" => ")",
                T::Op(o) if o == "[" => "]",
                T::Op(o) if o == "{" => "}",
                _ => {
                    return err(
                        line,
                        "`in` something other than a literal tuple, list or set: not lifted yet",
                    );
                }
            };
            let mut items = Vec::new();
            while !p.eat_op(close) {
                items.push(arith(p)?);
                if !p.eat_op(",") && !p.is_op(close) {
                    return err(p.line(), format!("expected \",\" or \"{close}\""));
                }
            }
            let (eq, join) = if op == "in" {
                ("==", "||")
            } else {
                ("!=", "&&")
            };
            let c = items
                .into_iter()
                .map(|v| Ex::Bin(eq.into(), Box::new(left.clone()), Box::new(v)))
                .reduce(|a, b| Ex::Bin(join.into(), Box::new(a), Box::new(b)))
                .ok_or_else(|| Error {
                    line,
                    message: "`in` an empty literal".into(),
                })?;
            (c, None)
        } else {
            let right = arith(p)?;
            if matches!(right, Ex::Name(ref n) if n == "None")
                || matches!(left, Ex::Name(ref n) if n == "None")
            {
                return err(
                    line,
                    "a comparison with None: absent values are not lifted yet",
                );
            }
            (
                Ex::Bin(op, Box::new(left.clone()), Box::new(right.clone())),
                Some(right),
            )
        };
        all = Some(match all {
            None => c,
            Some(a) => Ex::Bin("&&".into(), Box::new(a), Box::new(c)),
        });
        match right {
            Some(r) => left = r,
            None => break,
        }
    }
    Ok(all.unwrap_or(left))
}

fn arith(p: &mut P) -> R<Ex> {
    let mut l = term(p)?;
    loop {
        if p.eat_op("+") {
            let r = term(p)?;
            l = Ex::Bin("+".into(), Box::new(l), Box::new(r));
        } else if p.eat_op("-") {
            let r = term(p)?;
            l = Ex::Bin("-".into(), Box::new(l), Box::new(r));
        } else if ["|", "&", "^", "<<", ">>"].iter().any(|o| p.is_op(o)) {
            return err(p.line(), "a bitwise operator: not lifted yet");
        } else {
            return Ok(l);
        }
    }
}

fn term(p: &mut P) -> R<Ex> {
    let mut l = unary(p)?;
    loop {
        if p.eat_op("*") {
            let r = unary(p)?;
            l = Ex::Bin("*".into(), Box::new(l), Box::new(r));
        } else if ["/", "//", "%", "@"].iter().any(|o| p.is_op(o)) {
            return err(p.line(), "a division or remainder: not lifted yet");
        } else {
            return Ok(l);
        }
    }
}

fn unary(p: &mut P) -> R<Ex> {
    if p.eat_op("-") {
        return Ok(match unary(p)? {
            Ex::Num(n) => Ex::Num(-n),
            e => Ex::Un('-', Box::new(e)),
        });
    }
    if p.eat_op("+") {
        return unary(p);
    }
    let e = primary(p)?;
    if p.is_op("**") {
        return err(p.line(), "a power: not lifted yet");
    }
    Ok(e)
}

fn primary(p: &mut P) -> R<Ex> {
    let line = p.line();
    let e = match p.next() {
        T::Int(n) => Ex::Num(n),
        T::Float => return err(line, "a floating-point number: not lifted yet"),
        T::Str => return err(line, "text: not lifted yet"),
        T::Op(o) if o == "(" => {
            let e = expr(p)?;
            if p.is_op(",") {
                return err(line, "a tuple: not lifted yet");
            }
            p.op(")")?;
            e
        }
        T::Name(n) if n == "True" => Ex::Bool(true),
        T::Name(n) if n == "False" => Ex::Bool(false),
        T::Name(n) if n == "self" => {
            p.op(".")?;
            let f = p.name()?;
            Ex::Field(f)
        }
        T::Name(n) => {
            // A dotted name: an enumeration member or a class constant.
            let mut s = n;
            while p.is_op(".") && matches!(p.peek_at(1), T::Name(_)) {
                p.i += 1;
                s.push('.');
                s.push_str(&p.name()?);
            }
            Ex::Name(s)
        }
        _ => return err(line, "an expression that is not read"),
    };
    if p.is_op("(") {
        let what = match &e {
            Ex::Name(n) => format!("a call to {n}"),
            Ex::Field(f) => format!("a call to self.{f}"),
            _ => "a call".into(),
        };
        return err(line, format!("{what}: not lifted yet"));
    }
    if p.is_op("[") {
        return err(line, "an index: not lifted yet");
    }
    if p.is_op(".") {
        return err(line, "an attribute of a value: not lifted yet");
    }
    Ok(e)
}

/// Apply `f` to every expression of `body`.
fn map_ex(body: &mut [St], f: &mut dyn FnMut(&mut Ex)) {
    for s in body {
        match s {
            St::Assign(_, e, _) | St::Return(Some(e), _) => f(e),
            St::If(c, a, b, _) => {
                f(c);
                map_ex(a, f);
                if let Some(b) = b {
                    map_ex(b, f);
                }
            }
            St::Switch(e, groups, _) => {
                f(e);
                for (_, g) in groups {
                    map_ex(g, f);
                }
            }
            St::Return(None, _) | St::Break(_) | St::Raise(_) => {}
        }
    }
}

fn walk_ex(e: &mut Ex, f: &mut dyn FnMut(&mut Ex)) {
    match e {
        Ex::Un(_, x) => walk_ex(x, f),
        Ex::Bin(_, l, r) => {
            walk_ex(l, f);
            walk_ex(r, f);
        }
        _ => {}
    }
    f(e);
}

fn reads_field(e: &Ex, field: &str) -> bool {
    match e {
        Ex::Field(f) => f == field,
        Ex::Un(_, x) => reads_field(x, field),
        Ex::Bin(_, l, r) => reads_field(l, field) || reads_field(r, field),
        _ => false,
    }
}

/// A condition decided for one state, or what is left of it.
enum Pe {
    K(bool),
    E(Ex),
}

fn decide(e: &Ex, state: &str, s: &str, line: u32) -> R<Pe> {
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
fn specialise(body: &[St], state: &str, s: &str, assigned: &mut bool, out: &mut Vec<St>) -> R<()> {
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

fn returns_bool(body: &[St]) -> bool {
    body.iter().any(|s| match s {
        St::Return(Some(Ex::Bool(_)), _) => true,
        St::If(_, a, b, _) => returns_bool(a) || b.as_deref().is_some_and(returns_bool),
        _ => false,
    })
}

/// What the lowering found: the object, as the C lifter reads one, and
/// what stays outside the model.
pub struct Lowered {
    pub unit: Unit,
    pub class: String,
    pub state_enum: String,
    pub state_field: String,
    /// `self.x: T` annotations of `__init__`.
    pub annotations: Vec<(String, String)>,
    /// The events as written (before the dispatch), for the evidence.
    pub methods: Vec<Method>,
    pub init: Method,
    pub outside: Vec<String>,
}

/// The object of a module as the C lifter reads one: a structure, an
/// enumeration of states, `__init__` and one function per event, each a
/// `switch` on the state.
pub fn lower(m: &Module, constants: bool) -> R<Lowered> {
    let enums: Vec<&Class> = m.classes.iter().filter(|c| c.is_enum()).collect();
    let mut outside: Vec<String> = m.outside.iter().map(|(n, _)| n.clone()).collect();
    // The object: the first class whose __init__ sets a field to a member
    // of an enumeration.
    let mut found = None;
    for c in m.classes.iter().filter(|c| !c.is_enum()) {
        let Some(init) = c.methods.iter().find(|x| x.name == "__init__") else {
            outside.push(format!("the class {}", c.name));
            continue;
        };
        let hit = init.body.iter().find_map(|s| match s {
            St::Assign(f, Ex::Name(n), _) => n.split_once('.').and_then(|(e, mbr)| {
                enums
                    .iter()
                    .find(|x| x.name == e && x.members.iter().any(|y| y == mbr))
                    .map(|x| (f.clone(), (*x).clone()))
            }),
            _ => None,
        });
        if let Some((field, en)) = hit {
            if found.is_none() {
                found = Some((c, init, field, en));
                continue;
            }
        }
        outside.push(format!("the class {}", c.name));
    }
    let Some((c, init, state_field, en)) = found else {
        // An object whose __init__ is not read cannot be found: say so.
        if let Some(e) = m
            .classes
            .iter()
            .filter(|c| !c.is_enum())
            .flat_map(|c| c.methods.iter().filter(|x| x.name == "__init__"))
            .find_map(|x| x.error.clone())
        {
            return Err(e);
        }
        return err(
            1,
            "no class sets a field to a member of an Enum in __init__: the state idiom needs one, the state",
        );
    };
    if let Some(e) = &init.error {
        return Err(e.clone());
    }
    if let Some(e) = &c.error {
        return Err(e.clone());
    }
    if c.decorated {
        return err(c.line, "a decorated class (a dataclass?): not lifted yet");
    }
    for x in m
        .classes
        .iter()
        .filter(|x| x.is_enum() && x.name != en.name)
    {
        outside.push(format!("the enumeration {}", x.name));
    }
    let mut defines: Vec<Define> = Vec::new();
    if constants {
        defines.extend(m.constants.iter().cloned());
        defines.extend(c.constants.iter().cloned());
    }
    // Fields: what __init__ sets, in order (narrowed below to those it
    // sets to constants).
    let mut fields: Vec<Field> = Vec::new();
    for s in &init.body {
        if let St::Assign(f, _, line) = s
            && !fields.iter().any(|x| &x.name == f)
        {
            let ty = if *f == state_field {
                en.name.clone()
            } else {
                init.annotations
                    .iter()
                    .find(|(g, _)| g == f)
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default()
            };
            fields.push(Field {
                ty,
                name: f.clone(),
                line: *line,
            });
        }
    }
    let all_fields: BTreeSet<String> = fields.iter().map(|f| f.name.clone()).collect();
    // Fields outside the model: set to what cannot be read, or from a
    // parameter of __init__, or only under a condition.
    let mut opaque: Vec<(String, String, u32)> = init.opaque.clone();
    opaque.extend(
        c.attributes
            .iter()
            .filter(|(n, _, _)| !all_fields.contains(n))
            .cloned(),
    );
    let member = |n: &str| {
        n.strip_prefix(&format!("{}.", en.name))
            .filter(|m| en.members.iter().any(|x| x == m))
            .map(str::to_string)
    };
    let class_name = c.name.clone();
    let prepare = |body: &[St],
                   params: &[(String, Option<String>)],
                   field_names: &BTreeSet<String>,
                   opaque: &[(String, String, u32)]|
     -> R<Vec<St>> {
        let outside_why = |f: &str| {
            opaque
                .iter()
                .find(|(g, _, _)| g == f)
                .map(|(_, why, line)| format!("self.{f} is outside the model (line {line}: {why}): an event that uses it is not lifted yet"))
        };
        let mut b = body.to_vec();
        let mut bad: Option<(u32, String)> = None;
        let mut fix = |e: &mut Ex| {
            walk_ex(e, &mut |x: &mut Ex| {
                let named = |n: &str| defines.iter().find(|d| d.name == n).map(|d| d.value);
                match x {
                    Ex::Name(n) if params.iter().any(|(p, _)| p == n) => {}
                    Ex::Name(n) => {
                        if let Some(mbr) = member(n) {
                            *x = Ex::Name(mbr);
                        } else if let Some(v) = named(n)
                            .or_else(|| n.strip_prefix(&format!("{class_name}.")).and_then(named))
                        {
                            *x = Ex::Num(v);
                        }
                    }
                    Ex::Field(f) if !field_names.contains(f.as_str()) => {
                        if let Some(v) = c
                            .constants
                            .iter()
                            .find(|d| d.name == *f)
                            .filter(|_| constants)
                        {
                            *x = Ex::Num(v.value);
                        } else if bad.is_none() {
                            bad = Some((0, f.clone()));
                        }
                    }
                    _ => {}
                }
            });
        };
        map_ex(&mut b, &mut fix);
        // Assignments to fields __init__ does not set to a constant.
        fn check(
            b: &[St],
            fields: &BTreeSet<String>,
            why: &dyn Fn(&str) -> Option<String>,
        ) -> R<()> {
            for s in b {
                match s {
                    St::Assign(f, _, line) if !fields.contains(f.as_str()) => {
                        return err(
                            *line,
                            why(f).unwrap_or_else(|| {
                                format!(
                                    "self.{f} is set outside __init__: every field must start there"
                                )
                            }),
                        );
                    }
                    St::If(_, a, x, _) => {
                        check(a, fields, why)?;
                        if let Some(x) = x {
                            check(x, fields, why)?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        check(&b, field_names, &outside_why)?;
        if let Some((_, f)) = bad {
            return err(
                body.first().map_or(1, line_of),
                outside_why(&f)
                    .unwrap_or_else(|| format!("self.{f} is read but never set in __init__")),
            );
        }
        Ok(b)
    };
    // __init__, read: an assignment of a constant starts a field; anything
    // else leaves the field outside the model, and so does a condition.
    let read = prepare(&init.body, &init.params, &all_fields, &[])?;
    let mut kept: Vec<St> = Vec::new();
    let mut aside: Vec<(String, u32)> = init.aside.clone();
    fn assigned(b: &[St], out: &mut Vec<(String, u32)>) {
        for s in b {
            match s {
                St::Assign(f, _, l) => out.push((f.clone(), *l)),
                St::If(_, a, x, _) => {
                    assigned(a, out);
                    if let Some(x) = x {
                        assigned(x, out);
                    }
                }
                _ => {}
            }
        }
    }
    for st in &read {
        match st {
            St::Assign(f, e, line) => {
                let constant = match e {
                    Ex::Num(_) | Ex::Bool(_) => true,
                    Ex::Un('-', x) => matches!(**x, Ex::Num(_)),
                    Ex::Name(n) => *f == state_field && en.members.contains(n),
                    _ => false,
                };
                if constant {
                    kept.push(st.clone());
                } else {
                    let why = match e {
                        Ex::Name(n) if init.params.iter().any(|(p, _)| p == n) => {
                            format!("set from the parameter {n} of __init__")
                        }
                        _ => "set to a value that is not a constant".to_string(),
                    };
                    opaque.push((f.clone(), why, *line));
                }
            }
            St::If(_, _, _, line) => {
                let mut fs = Vec::new();
                assigned(std::slice::from_ref(st), &mut fs);
                for (f, l) in fs {
                    opaque.push((f, "set under a condition in __init__".into(), l));
                }
                aside.push(("a condition in __init__".into(), *line));
            }
            other => aside.push((
                "a statement of __init__ other than an assignment".into(),
                line_of(other),
            )),
        }
    }
    let field_names: BTreeSet<String> = all_fields
        .iter()
        .filter(|f| !opaque.iter().any(|(g, _, _)| g == *f))
        .cloned()
        .collect();
    if !field_names.contains(&state_field) {
        let (_, why, line) = opaque
            .iter()
            .find(|(g, _, _)| *g == state_field)
            .cloned()
            .unwrap_or_default();
        return err(
            line,
            format!("the state self.{state_field} is {why}: it must start at one member"),
        );
    }
    fields.retain(|f| field_names.contains(&f.name));
    kept.retain(|s| matches!(s, St::Assign(f, _, _) if field_names.contains(f)));
    for (f, why, line) in &opaque {
        if !opaque
            .iter()
            .take_while(|(g, _, l)| !(g == f && l == line))
            .any(|(g, _, _)| g == f)
        {
            outside.push(format!("the field {f} (line {line}: {why})"));
        }
    }
    for (why, line) in &aside {
        outside.push(format!("line {line} of __init__ ({why})"));
    }
    let self_param = Param {
        ty: c.name.clone(),
        name: "self".into(),
        pointer: true,
    };
    let mut funcs = vec![Func {
        ret: "void".into(),
        name: "__init__".into(),
        params: vec![self_param.clone()],
        body: kept,
        line: init.line,
        error: None,
        calls: Vec::new(),
    }];
    let mut methods = Vec::new();
    for x in &c.methods {
        if x.name == "__init__" {
            continue;
        }
        if x.decorated || x.name.starts_with('_') {
            outside.push(format!("the method {}", x.name));
            continue;
        }
        // A method the lift cannot read is kept with why: the shared lift
        // sets it aside.
        let read = x.error.clone().map_or_else(
            || {
                let body = prepare(&x.body, &x.params, &field_names, &opaque)?;
                for s in &en.members {
                    specialise(&body, &state_field, s, &mut false, &mut Vec::new())?;
                }
                Ok(body)
            },
            Err,
        );
        let body = match read {
            Ok(b) => b,
            Err(e) => {
                funcs.push(Func {
                    ret: "void".into(),
                    name: x.name.clone(),
                    params: vec![self_param.clone()],
                    body: Vec::new(),
                    line: x.line,
                    error: Some(crate::c::Error {
                        line: e.line,
                        message: e.message,
                    }),
                    calls: Vec::new(),
                });
                continue;
            }
        };
        let truth = returns_bool(&body) || x.ret.as_deref() == Some("bool");
        // Falling off the end returns None: not taken, or nothing.
        let end = if truth {
            St::Return(Some(Ex::Bool(false)), x.line)
        } else {
            St::Return(None, x.line)
        };
        let mut groups: Vec<(Vec<Option<String>>, Vec<St>)> = Vec::new();
        let mut keys: Vec<String> = Vec::new();
        for s in &en.members {
            let mut out = Vec::new();
            let mut assigned = false;
            specialise(&body, &state_field, s, &mut assigned, &mut out)?;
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
        let mut params = vec![self_param.clone()];
        for (n, a) in &x.params {
            params.push(Param {
                ty: a.clone().unwrap_or_default(),
                name: n.clone(),
                pointer: false,
            });
        }
        funcs.push(Func {
            ret: if truth { "bool" } else { "void" }.into(),
            name: x.name.clone(),
            params,
            body: vec![St::Switch(Ex::Field(state_field.clone()), groups, x.line)],
            line: x.line,
            error: None,
            calls: x.calls.clone(),
        });
        methods.push(Method { body, ..x.clone() });
    }
    let init_lowered = Method {
        body: funcs[0].body.clone(),
        ..init.clone()
    };
    Ok(Lowered {
        unit: Unit {
            enums: vec![Enum {
                names: vec![en.name.clone()],
                constants: en.members.clone(),
                values: (0..).take(en.members.len()).map(Some).collect(),
                line: en.line,
            }],
            structs: vec![Struct {
                names: vec![c.name.clone()],
                fields,
                skipped: Vec::new(),
                line: c.line,
            }],
            funcs,
        },
        class: c.name.clone(),
        state_enum: en.name.clone(),
        state_field,
        annotations: init.annotations.clone(),
        methods,
        init: init_lowered,
        outside,
    })
}

fn line_of(s: &St) -> u32 {
    match s {
        St::Assign(_, _, l)
        | St::If(.., l)
        | St::Return(_, l)
        | St::Break(l)
        | St::Raise(l)
        | St::Switch(.., l) => *l,
    }
}

/// What the code says of a field or a parameter: the values it is given
/// or compared with, and how it is used.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub values: BTreeSet<i64>,
    pub integer: Vec<String>,
    pub boolean: Vec<String>,
    /// Fields it is stored in, or parameters stored in it.
    pub links: BTreeSet<String>,
}

/// The evidence for every field (`x`) and parameter (`method.p`).
pub fn evidence(l: &Lowered) -> BTreeMap<String, Evidence> {
    let mut ev: BTreeMap<String, Evidence> = BTreeMap::new();
    fn key(e: &Ex, params: &[(String, Option<String>)], method: &str) -> Option<String> {
        match e {
            Ex::Field(f) => Some(f.clone()),
            Ex::Name(n) if params.iter().any(|(p, _)| p == n) => Some(format!("{method}.{n}")),
            _ => None,
        }
    }
    /// The fields (and, when it is alone, the parameter) a comparison
    /// with a constant bounds: those added, not subtracted.
    fn bounded(e: &Ex, params: &[(String, Option<String>)], method: &str, out: &mut Vec<String>) {
        if let Some(k) = key(e, params, method) {
            out.push(k);
            return;
        }
        fn fields(e: &Ex, out: &mut Vec<String>) {
            match e {
                Ex::Field(f) => out.push(f.clone()),
                Ex::Bin(op, l, r) if op == "+" => {
                    fields(l, out);
                    fields(r, out);
                }
                Ex::Bin(op, l, _) if op == "-" => fields(l, out),
                _ => {}
            }
        }
        fields(e, out);
    }
    fn reads(e: &Ex, params: &[(String, Option<String>)], method: &str, out: &mut Vec<String>) {
        if let Some(k) = key(e, params, method) {
            out.push(k);
        }
        match e {
            Ex::Un(_, x) => reads(x, params, method, out),
            Ex::Bin(_, l, r) => {
                reads(l, params, method, out);
                reads(r, params, method, out);
            }
            _ => {}
        }
    }
    fn number(e: &Ex) -> Option<i64> {
        match e {
            Ex::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn cond(
        e: &Ex,
        params: &[(String, Option<String>)],
        method: &str,
        ev: &mut BTreeMap<String, Evidence>,
    ) {
        match e {
            Ex::Bin(op, l, r) if op == "&&" || op == "||" => {
                cond(l, params, method, ev);
                cond(r, params, method, ev);
            }
            Ex::Un('!', x) => cond(x, params, method, ev),
            Ex::Bin(op, l, r) if matches!(op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") => {
                for (a, b) in [(l, r), (r, l)] {
                    if let Some(k) = number(b) {
                        let mut ks = Vec::new();
                        bounded(a, params, method, &mut ks);
                        for x in ks {
                            let v = ev.entry(x).or_default();
                            v.values.insert(k);
                            v.integer.push(format!("compared with {k} in {method}"));
                        }
                    }
                    if let Ex::Bool(t) = &**b
                        && let Some(x) = key(a, params, method)
                    {
                        ev.entry(x).or_default().boolean.push(format!(
                            "compared with {} in {method}",
                            if *t { "True" } else { "False" }
                        ));
                    }
                }
                if let (Some(a), Some(b)) = (key(l, params, method), key(r, params, method)) {
                    ev.entry(a.clone()).or_default().links.insert(b.clone());
                    ev.entry(b).or_default().links.insert(a);
                }
                if matches!(op.as_str(), "<" | "<=" | ">" | ">=") {
                    let mut rs = Vec::new();
                    reads(l, params, method, &mut rs);
                    reads(r, params, method, &mut rs);
                    for x in rs {
                        ev.entry(x)
                            .or_default()
                            .integer
                            .push(format!("ordered in {method}"));
                    }
                }
            }
            _ => {
                if let Some(x) = key(e, params, method) {
                    ev.entry(x)
                        .or_default()
                        .boolean
                        .push(format!("tested as a condition in {method}"));
                } else {
                    let mut rs = Vec::new();
                    reads(e, params, method, &mut rs);
                    for x in rs {
                        ev.entry(x)
                            .or_default()
                            .integer
                            .push(format!("calculated with in {method}"));
                    }
                }
            }
        }
    }
    fn walk(
        body: &[St],
        params: &[(String, Option<String>)],
        method: &str,
        ev: &mut BTreeMap<String, Evidence>,
    ) {
        for s in body {
            match s {
                St::Assign(f, e, _) => {
                    let v = ev.entry(f.clone()).or_default();
                    match e {
                        Ex::Num(k) => {
                            v.values.insert(*k);
                            v.integer.push(format!("given {k} in {method}"));
                        }
                        Ex::Bool(t) => v.boolean.push(format!(
                            "given {} in {method}",
                            if *t { "True" } else { "False" }
                        )),
                        _ => {
                            if let Some(k) = key(e, params, method) {
                                v.links.insert(k.clone());
                                ev.entry(k).or_default().links.insert(f.clone());
                            } else if let Ex::Un('!', _) = e {
                                v.boolean.push(format!("given a negation in {method}"));
                            } else if !matches!(e, Ex::Name(_)) {
                                v.integer.push(format!("given a calculation in {method}"));
                                let mut rs = Vec::new();
                                reads(e, params, method, &mut rs);
                                for x in rs {
                                    ev.entry(x)
                                        .or_default()
                                        .integer
                                        .push(format!("calculated with in {method}"));
                                }
                            }
                        }
                    }
                }
                St::If(c, a, b, _) => {
                    cond(c, params, method, ev);
                    walk(a, params, method, ev);
                    if let Some(b) = b {
                        walk(b, params, method, ev);
                    }
                }
                _ => {}
            }
        }
    }
    walk(&l.init.body, &[], "__init__", &mut ev);
    for m in &l.methods {
        walk(&m.body, &m.params, &m.name, &mut ev);
    }
    ev
}

#[cfg(test)]
mod tests {
    use super::*;

    const KETTLE: &str = r#"
"""A kettle."""
from enum import Enum, auto

LIMIT = 100


class State(Enum):
    OFF = auto()
    HEATING = auto()
    BOILED = auto()


class Kettle:
    STEP = 5

    def __init__(self):
        self.state = State.OFF
        self.temperature: int = 20
        self.lid_open = False

    def switch_on(self) -> bool:
        if self.state != State.OFF or self.lid_open:
            return False
        self.state = State.HEATING
        return True

    def tick(self, degrees: int) -> bool:
        assert 0 <= degrees <= 10, "too fast"
        match self.state:
            case State.HEATING:
                if self.temperature + degrees >= LIMIT:
                    self.state = State.BOILED
                    self.temperature = LIMIT
                else:
                    self.temperature += degrees * Kettle.STEP
                return True
            case _:
                return False

    def _helper(self):
        return 1
"#;

    #[test]
    fn reads_a_module() {
        let m = parse(KETTLE).unwrap();
        assert_eq!(m.constants[0].name, "LIMIT");
        assert_eq!(m.classes[0].members, ["OFF", "HEATING", "BOILED"]);
        let k = &m.classes[1];
        assert_eq!(k.constants[0].value, 5);
        let names: Vec<&str> = k.methods.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["__init__", "switch_on", "tick", "_helper"]);
        assert_eq!(
            k.methods[0].annotations,
            [("temperature".into(), "int".into())]
        );
        let l = lower(&m, true).unwrap();
        assert_eq!(l.outside, ["the method _helper"]);
        assert_eq!(l.state_field, "state");
        // switch_on: taken from Off unless the lid is open; refused
        // elsewhere. The guard clause is decided per state.
        let St::Switch(_, groups, _) = &l.unit.funcs[1].body[0] else {
            panic!()
        };
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, [Some("OFF".to_string())]);
        assert!(matches!(
            &groups[1].1[0],
            St::Return(Some(Ex::Bool(false)), _)
        ));
        let ev = evidence(&l);
        assert_eq!(
            ev["tick.degrees"]
                .values
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            [0, 10]
        );
        assert!(!ev["lid_open"].boolean.is_empty());
    }

    #[test]
    fn refuses_what_it_does_not_read() {
        for (src, what) in [
            (
                "class A:\n    def f(self):\n        for x in y:\n            pass\n",
                "`for`",
            ),
            (
                "class A:\n    def f(self):\n        x = 1\n",
                "local variable x",
            ),
            (
                "class A:\n    def f(self):\n        self.g()\n",
                "a call to self.g",
            ),
            (
                "class A:\n    def f(self, n=1):\n        pass\n",
                "default value",
            ),
            (
                "class A:\n    def f(self):\n        self.x = 1.5\n",
                "floating-point",
            ),
            (
                "class A:\n    def f(self):\n        return self.x // 2\n",
                "division",
            ),
        ] {
            // The method is kept with why its body is not read; the
            // methods after it are still read.
            let m = parse(&format!("{src}    def g(self):\n        pass\n")).unwrap();
            let e = m.classes[0].methods[0].error.as_ref().expect("refused");
            assert!(e.message.contains(what), "{src}: {}", e.message);
            assert_eq!(m.classes[0].methods[1].name, "g");
            assert!(m.classes[0].methods[1].error.is_none());
        }
        // Classes outside the object only record why they are not read.
        let m = parse("@dataclass\nclass A:\n    x: int = 0\n    y = f(1)\n\nclass B:\n    pass\n")
            .unwrap();
        assert!(m.classes[0].decorated);
        assert_eq!(m.classes[0].attributes[0].0, "y");
        assert_eq!(m.classes[1].name, "B");
    }

    #[test]
    fn indentation_strings_and_continuations() {
        let src = "class A(Enum):\n    X = 'x'\n    Y = \"\"\"y\n\n  z\"\"\"\n\nclass B:\n    def __init__(self):\n        self.s = A.X\n        self.n = (1 +\n                  2)\n";
        let m = parse(src).unwrap();
        assert_eq!(m.classes[0].members, ["X", "Y"]);
        let St::Assign(_, e, line) = &m.classes[1].methods[0].body[1] else {
            panic!()
        };
        assert_eq!(*line, 10);
        assert!(matches!(e, Ex::Bin(op, _, _) if op == "+"));
        let e = parse("class A:\n    def f(self):\n        pass\n      pass\n").unwrap_err();
        assert!(e.message.contains("indentation"), "{}", e.message);
    }
}
