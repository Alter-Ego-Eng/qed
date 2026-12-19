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

fn err<X>(line: u32, m: impl Into<String>) -> Result<X> {
    Err(Error {
        line,
        message: m.into(),
    })
}

const OPS3: [&str; 4] = ["..=", "...", "<<=", ">>="];
const OPS2: [&str; 17] = [
    "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "..", "^=",
    "|=",
];

/// The tokens of a Rust source: comments dropped, strings, characters and
/// lifetimes read as one token each, numbers without `_` or a type suffix.
pub fn tokens(src: &str) -> Result<Vec<Tk>> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1u32);
    let push = |out: &mut Vec<Tk>, t: Tok, line: u32| out.push(Tk { t, line });
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && c.get(i + 1) == Some(&'*') {
            let mut depth = 0;
            while i < c.len() {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == '"'
            || (ch == 'b' && c.get(i + 1) == Some(&'"'))
            || (matches!(ch, 'r' | 'b') && matches!(c.get(i + 1), Some('#' | '"')) && {
                let mut j = i + 1;
                if ch == 'b' && c.get(j) == Some(&'r') {
                    j += 1;
                }
                while c.get(j) == Some(&'#') {
                    j += 1;
                }
                c.get(j) == Some(&'"')
            })
        {
            let start = line;
            // Raw strings end at `"` and as many `#` as they began with.
            let raw = ch == 'r' || (ch == 'b' && c.get(i + 1) == Some(&'r'));
            if raw {
                while c[i] != '#' && c[i] != '"' {
                    i += 1;
                }
                let mut hashes = 0;
                while c[i] == '#' {
                    hashes += 1;
                    i += 1;
                }
                i += 1;
                loop {
                    if i >= c.len() {
                        return err(start, "a string that does not end");
                    }
                    if c[i] == '"' && (0..hashes).all(|k| c.get(i + 1 + k) == Some(&'#')) {
                        i += 1 + hashes;
                        break;
                    }
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            } else {
                i += if ch == 'b' { 2 } else { 1 };
                loop {
                    match c.get(i) {
                        None => return err(start, "a string that does not end"),
                        Some('\\') => i += 2,
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some('\n') => {
                            line += 1;
                            i += 1;
                        }
                        Some(_) => i += 1,
                    }
                }
            }
            push(&mut out, Tok::Str, start);
        } else if ch == '\'' || (ch == 'b' && c.get(i + 1) == Some(&'\'')) {
            let j = if ch == 'b' { i + 1 } else { i };
            // A character (`'a'`, `'\n'`) or a lifetime (`'a`).
            if c.get(j + 1) == Some(&'\\') {
                let mut k = j + 2;
                while k < c.len() && c[k] != '\'' {
                    k += 1;
                }
                i = k + 1;
                push(&mut out, Tok::Str, line);
            } else if c.get(j + 2) == Some(&'\'') {
                i = j + 3;
                push(&mut out, Tok::Str, line);
            } else {
                let mut k = j + 1;
                while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                    k += 1;
                }
                i = k;
                push(&mut out, Tok::Op("'".into()), line);
            }
        } else if ch.is_ascii_digit() {
            let mut k = i;
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                k += 1;
            }
            // A decimal point followed by a digit makes a float.
            if c.get(k) == Some(&'.') && c.get(k + 1).is_some_and(char::is_ascii_digit) {
                return err(line, "a floating-point number: not lifted");
            }
            let text: String = c[i..k].iter().filter(|x| **x != '_').collect();
            let (digits, radix) = if let Some(h) = text.strip_prefix("0x") {
                (h.to_string(), 16)
            } else if let Some(b) = text.strip_prefix("0b") {
                (b.to_string(), 2)
            } else if let Some(o) = text.strip_prefix("0o") {
                (o.to_string(), 8)
            } else {
                (text.clone(), 10)
            };
            let digits: String = digits.chars().take_while(|x| x.is_digit(radix)).collect();
            let suffix: String = text
                .chars()
                .skip(if radix == 10 { 0 } else { 2 } + digits.len())
                .collect();
            if radix == 10 && suffix.starts_with('f') {
                return err(line, "a floating-point number: not lifted");
            }
            let n = i64::from_str_radix(&digits, radix).map_err(|_| Error {
                line,
                message: format!("the number {text} does not fit 64 bits"),
            })?;
            push(&mut out, Tok::Num(n), line);
            i = k;
        } else if ch.is_alphabetic() || ch == '_' {
            let mut k = i;
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                k += 1;
            }
            let mut word: String = c[i..k].iter().collect();
            // `r#match` is the name `match`.
            if word == "r" && c.get(k) == Some(&'#') {
                let mut m = k + 1;
                while m < c.len() && (c[m].is_alphanumeric() || c[m] == '_') {
                    m += 1;
                }
                word = c[k + 1..m].iter().collect();
                k = m;
            }
            push(&mut out, Tok::Id(word), line);
            i = k;
        } else {
            let rest: String = c[i..(i + 3).min(c.len())].iter().collect();
            let op = OPS3
                .iter()
                .find(|o| rest.starts_with(**o))
                .or_else(|| OPS2.iter().find(|o| rest.starts_with(**o)))
                .map_or_else(|| ch.to_string(), |o| (*o).to_string());
            i += op.chars().count();
            push(&mut out, Tok::Op(op), line);
        }
    }
    Ok(out)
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

/// An expression's value read as whether the event was taken, for a
/// method that returns one: `true`, `false`, `Ok(…)`, `Err(…)`.
fn verdict(p: &mut P<'_>, returns: Returns) -> Result<Option<Ex>> {
    let line = p.line();
    match returns {
        Returns::Result => {
            if p.eat_id("Ok") || p.eat_id("Err") {
                let ok = matches!(&p.t[p.i - 1].t, Tok::Id(w) if w == "Ok");
                if p.is_op("(") {
                    p.skip_group()?;
                }
                Ok(Some(Ex::Bool(ok)))
            } else {
                err(
                    line,
                    "a value of a method returning `Result` other than `Ok(…)` or `Err(…)`: not lifted yet",
                )
            }
        }
        Returns::Bool => Ok(Some(expr(p)?)),
        Returns::Nothing => {
            if p.eat_op("(") {
                p.expect_op(")")?;
                Ok(None)
            } else {
                err(line, "a value in a method that returns nothing")
            }
        }
        Returns::Other => err(
            line,
            "a method whose result is neither `bool`, `Result` nor `()`: not lifted yet",
        ),
    }
}

/// A block `{ … }`; `tail` when its value is the method's result.
fn block(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<Vec<St>> {
    p.expect_op("{")?;
    let mut out = Vec::new();
    loop {
        if p.eat_op("}") {
            return Ok(out);
        }
        if p.peek().is_none() {
            return err(p.line(), "a block that does not end");
        }
        statement(p, returns, tail, st, &mut out)?;
    }
}

/// Whether the statement just read ends its block (it is then the tail).
fn at_end(p: &P<'_>) -> bool {
    p.is_op("}")
}

fn statement(
    p: &mut P<'_>,
    returns: Returns,
    tail: bool,
    st: &str,
    out: &mut Vec<St>,
) -> Result<()> {
    let line = p.line();
    if p.eat_op(";") {
        return Ok(());
    }
    if p.is_id("if") {
        let s = if_statement(p, returns, tail, st)?;
        out.push(s);
        return Ok(());
    }
    if p.is_id("match") {
        let s = match_statement(p, returns, tail, st)?;
        p.eat_op(";");
        out.push(s);
        return Ok(());
    }
    if p.eat_id("return") {
        if p.eat_op(";") || at_end(p) {
            out.push(St::Return(None, line));
            return Ok(());
        }
        let v = verdict(p, returns)?;
        p.eat_op(";");
        out.push(St::Return(v, line));
        return Ok(());
    }
    if p.is_id("let") {
        return err(line, "a local variable (`let`): not lifted yet");
    }
    for word in ["while", "loop", "for", "unsafe"] {
        if p.is_id(word) {
            return err(line, format!("`{word}`: not lifted"));
        }
    }
    // Macros: `assert!`, `panic!`, output.
    if let (Some(Tok::Id(m)), Some(Tok::Op(bang))) = (p.peek().cloned(), p.peek_at(1).cloned())
        && bang == "!"
    {
        p.i += 2;
        match m.as_str() {
            "assert" | "debug_assert" => {
                p.expect_op("(")?;
                let c = expr(p)?;
                // The message, if any.
                if p.eat_op(",") {
                    let mut depth = 1;
                    while depth > 0 {
                        match p.peek() {
                            Some(Tok::Op(o)) if o == "(" => depth += 1,
                            Some(Tok::Op(o)) if o == ")" => depth -= 1,
                            None => return err(line, "`assert!` is not closed"),
                            _ => {}
                        }
                        p.i += 1;
                    }
                } else {
                    p.expect_op(")")?;
                }
                p.eat_op(";");
                out.push(St::If(
                    Ex::Un('!', Box::new(c)),
                    vec![St::Raise(line)],
                    None,
                    line,
                ));
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => {
                p.skip_group()?;
                p.eat_op(";");
                out.push(St::Raise(line));
            }
            "println" | "eprintln" | "print" | "eprint" | "trace" | "debug" | "info" | "warn"
            | "error" | "log" => {
                p.skip_group()?;
                p.eat_op(";");
            }
            other => return err(line, format!("the macro `{other}!`: not lifted")),
        }
        return Ok(());
    }
    // `self.field = e;`, `+=`, `-=`.
    if p.is_id("self")
        && matches!(p.peek_at(1), Some(Tok::Op(o)) if o == ".")
        && let (Some(Tok::Id(f)), Some(Tok::Op(op))) =
            (p.peek_at(2).cloned(), p.peek_at(3).cloned())
        && ["=", "+=", "-="].contains(&op.as_str())
    {
        {
            p.i += 4;
            let e = expr(p)?;
            p.eat_op(";");
            let value = match op.as_str() {
                "=" => e,
                o => Ex::Bin(
                    o[..1].to_string(),
                    Box::new(Ex::Field(f.clone())),
                    Box::new(e),
                ),
            };
            out.push(St::Assign(f, value, line));
            return Ok(());
        }
    }
    // A value: the method's result when it ends a block in tail position.
    let at = p.i;
    match verdict(p, returns) {
        Ok(v) if tail && at_end(p) => {
            out.push(St::Return(v, line));
            Ok(())
        }
        _ => {
            p.i = at;
            err(
                line,
                "a statement other than an assignment to a field, `if`, `match`, `return`, `assert!` or `panic!`: not lifted yet",
            )
        }
    }
}

fn if_statement(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<St> {
    let line = p.line();
    p.eat_id("if");
    if p.is_id("let") {
        return err(line, "`if let`: not lifted yet");
    }
    let c = expr(p)?;
    let a = block(p, returns, tail, st)?;
    let b = if p.eat_id("else") {
        if p.is_id("if") {
            Some(vec![if_statement(p, returns, tail, st)?])
        } else {
            Some(block(p, returns, tail, st)?)
        }
    } else {
        None
    };
    Ok(St::If(c, a, b, line))
}

/// `match self.state { A | B if g => …, _ => … }` as the chain of tests it
/// stands for.
fn match_statement(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<St> {
    let line = p.line();
    p.eat_id("match");
    let on = expr(p)?;
    let Ex::Field(f) = &on else {
        return err(
            line,
            "a `match` on something other than a field of the object: not lifted yet",
        );
    };
    if f != st {
        return err(
            line,
            format!("a `match` on the field {f}, which is not the state: not lifted yet"),
        );
    }
    p.expect_op("{")?;
    let mut arms: Vec<(Option<Ex>, Vec<St>, u32)> = Vec::new();
    while !p.eat_op("}") {
        let aline = p.line();
        // Patterns: `Mode::A | Mode::B`, `_`.
        let mut cond: Option<Ex> = None;
        let mut any = false;
        loop {
            p.eat_op("|");
            if p.eat_id("_") {
                any = true;
            } else {
                let mut path = vec![p.ident()?];
                while p.eat_op("::") {
                    path.push(p.ident()?);
                }
                if p.is_op("(") || p.is_op("{") {
                    return err(
                        aline,
                        "a pattern with fields: the state's variants have none",
                    );
                }
                let test = Ex::Bin(
                    "==".into(),
                    Box::new(Ex::Field(st.to_string())),
                    Box::new(Ex::Name(path.last().cloned().unwrap_or_default())),
                );
                cond = Some(match cond {
                    None => test,
                    Some(c) => Ex::Bin("||".into(), Box::new(c), Box::new(test)),
                });
            }
            if !p.is_op("|") {
                break;
            }
        }
        let mut cond = if any { None } else { cond };
        if p.eat_id("if") {
            let g = expr(p)?;
            cond = Some(match cond {
                None => g,
                Some(c) => Ex::Bin("&&".into(), Box::new(c), Box::new(g)),
            });
        }
        p.expect_op("=>")?;
        let body = if p.is_op("{") {
            let b = block(p, returns, tail, st)?;
            p.eat_op(",");
            b
        } else {
            // One statement or value, up to `,` or the end of the match.
            let mut b = Vec::new();
            let vline = p.line();
            if p.is_id("return") || p.is_id("self") || p.is_id("panic") || p.is_id("unreachable") {
                statement(p, returns, true, st, &mut b)?;
            } else {
                let v = verdict(p, returns)?;
                if !tail {
                    return err(
                        vline,
                        "a value in a `match` that is not the method's result",
                    );
                }
                b.push(St::Return(v, vline));
            }
            if !p.eat_op(",") && !p.is_op("}") {
                return err(p.line(), "expected `,` after an arm");
            }
            b
        };
        arms.push((cond, body, aline));
    }
    // From the last arm back: `if c1 {a1} else if c2 {a2} … else {an}`.
    let mut chain: Option<Vec<St>> = None;
    for (cond, body, aline) in arms.into_iter().rev() {
        chain = Some(match cond {
            None => body,
            Some(c) => vec![St::If(c, body, chain, aline)],
        });
    }
    let mut chain = chain.unwrap_or_default();
    Ok(match chain.len() {
        1 => chain.remove(0),
        _ => St::If(Ex::Bool(true), chain, None, line),
    })
}

fn expr(p: &mut P<'_>) -> Result<Ex> {
    let mut l = and_expr(p)?;
    while p.eat_op("||") {
        let r = and_expr(p)?;
        l = Ex::Bin("||".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

fn and_expr(p: &mut P<'_>) -> Result<Ex> {
    let mut l = comparison(p)?;
    while p.eat_op("&&") {
        let r = comparison(p)?;
        l = Ex::Bin("&&".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

fn comparison(p: &mut P<'_>) -> Result<Ex> {
    let l = arith(p)?;
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        if p.eat_op(op) {
            let r = arith(p)?;
            return Ok(Ex::Bin(op.into(), Box::new(l), Box::new(r)));
        }
    }
    Ok(l)
}

fn arith(p: &mut P<'_>) -> Result<Ex> {
    let mut l = term(p)?;
    loop {
        let op = if p.is_op("+") {
            "+"
        } else if p.is_op("-") {
            "-"
        } else {
            return Ok(l);
        };
        p.i += 1;
        let r = term(p)?;
        l = Ex::Bin(op.into(), Box::new(l), Box::new(r));
    }
}

fn term(p: &mut P<'_>) -> Result<Ex> {
    let mut l = unary(p)?;
    loop {
        if p.is_op("*") {
            p.i += 1;
            let r = unary(p)?;
            l = Ex::Bin("*".into(), Box::new(l), Box::new(r));
        } else if p.is_op("/") || p.is_op("%") {
            return err(p.line(), "division: not lifted yet");
        } else {
            return Ok(l);
        }
    }
}

fn unary(p: &mut P<'_>) -> Result<Ex> {
    if p.eat_op("!") {
        return Ok(Ex::Un('!', Box::new(unary(p)?)));
    }
    if p.eat_op("-") {
        return Ok(match unary(p)? {
            Ex::Num(n) => Ex::Num(-n),
            x => Ex::Un('-', Box::new(x)),
        });
    }
    let e = primary(p)?;
    // A cast to an integer type is dropped: the model's ranges decide.
    while p.eat_id("as") {
        p.ident()?;
    }
    if p.is_op(".") {
        return err(
            p.line(),
            "a method call or a field of something other than the object: not lifted yet",
        );
    }
    if p.is_op("(") {
        return err(p.line(), "a function call: not lifted yet");
    }
    Ok(e)
}

fn primary(p: &mut P<'_>) -> Result<Ex> {
    let line = p.line();
    match p.peek().cloned() {
        Some(Tok::Num(n)) => {
            p.i += 1;
            Ok(Ex::Num(n))
        }
        Some(Tok::Op(o)) if o == "(" => {
            p.i += 1;
            let e = expr(p)?;
            p.expect_op(")")?;
            Ok(e)
        }
        Some(Tok::Id(w)) if w == "true" || w == "false" => {
            p.i += 1;
            Ok(Ex::Bool(w == "true"))
        }
        Some(Tok::Id(w)) if w == "self" => {
            p.i += 1;
            p.expect_op(".")?;
            let f = p.ident()?;
            if p.is_op("(") {
                return err(line, format!("the call of the method {f}: not lifted yet"));
            }
            if p.is_op(".") {
                return err(line, format!("a field of the field {f}: not lifted yet"));
            }
            Ok(Ex::Field(f))
        }
        Some(Tok::Id(_)) => {
            // A parameter, a constant, or a variant (`Mode::Heating`,
            // `Self::LIMIT`): its last name.
            let mut path = vec![p.ident()?];
            while p.eat_op("::") {
                path.push(p.ident()?);
            }
            Ok(Ex::Name(path.pop().unwrap_or_default()))
        }
        Some(Tok::Str) => err(line, "a string or a character: not lifted"),
        _ => err(line, "expected a value"),
    }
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
    let mut p = P { t: &toks, i: 0 };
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
    let mut cp = P {
        t: &toks,
        i: ctor.body_at,
    };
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
                outside.push(format!("the method {} (it takes `&self`: a query)", m.name));
                continue;
            }
            None => {
                outside.push(format!("the function {}", m.name));
                continue;
            }
            _ => {
                outside.push(format!("the method {} (private)", m.name));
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
        let mut bp = P {
            t: &toks,
            i: m.body_at,
        };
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
}
