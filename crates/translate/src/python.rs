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

mod lower;
pub use lower::*;

mod productions;
use productions::*;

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
