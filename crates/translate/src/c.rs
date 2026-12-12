//! A reader for the subset of C that hand-written state machines use:
//! enumerations, structures, and functions made of `switch`, `if`,
//! assignments to fields, `return` and `break`. Preprocessor lines and
//! comments are skipped, except `#define NAME number` (`defines`). Anything else in a function is refused with its
//! line, so that nothing is lifted by a guess.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Id(String),
    Num(i64),
    Op(String),
    /// A string or character literal: read, so that the code around it
    /// is, and refused where a lifted function uses it.
    Str,
}

#[derive(Debug, Clone)]
pub struct Tk {
    pub t: Tok,
    pub line: u32,
}

/// An error with the line of the C it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn err<T>(line: u32, message: impl Into<String>) -> Result<T> {
    Err(Error {
        line,
        message: message.into(),
    })
}

const OPS: [&str; 18] = [
    "->", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "%=", "<<", ">>",
    "&=", "|=",
];

/// The tokens of a C text, without comments and preprocessor lines.
pub fn tokens(src: &str) -> Result<Vec<Tk>> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line, mut start_of_line) = (0, 1u32, true);
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            start_of_line = true;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' && start_of_line {
            // A preprocessor line, with its continuations.
            while i < c.len() && c[i] != '\n' {
                if c[i] == '\\' && c.get(i + 1) == Some(&'\n') {
                    line += 1;
                    i += 1;
                }
                i += 1;
            }
            continue;
        }
        start_of_line = false;
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                if c[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let at = line;
            i += 1;
            while i < c.len() && c[i] != ch {
                if c[i] == '\\' {
                    i += 1;
                }
                if c.get(i) == Some(&'\n') {
                    line += 1;
                }
                i += 1;
            }
            if i >= c.len() {
                return err(at, "a string or character literal that does not end");
            }
            i += 1;
            out.push(Tk {
                t: Tok::Str,
                line: at,
            });
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tk {
                t: Tok::Id(c[s..i].iter().collect()),
                line,
            });
            continue;
        }
        if ch.is_ascii_digit() {
            let s = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            let text: String = c[s..i].iter().collect();
            let digits = text.trim_end_matches(['u', 'U', 'l', 'L']);
            let n = if let Some(h) = digits
                .strip_prefix("0x")
                .or_else(|| digits.strip_prefix("0X"))
            {
                i64::from_str_radix(h, 16)
            } else {
                digits.parse::<i64>()
            };
            match n {
                Ok(n) => out.push(Tk {
                    t: Tok::Num(n),
                    line,
                }),
                Err(_) => return err(line, format!("the number {text} is not read")),
            }
            continue;
        }
        let two: String = c[i..(i + 2).min(c.len())].iter().collect();
        if OPS.contains(&two.as_str()) {
            out.push(Tk {
                t: Tok::Op(two),
                line,
            });
            i += 2;
        } else {
            out.push(Tk {
                t: Tok::Op(ch.to_string()),
                line,
            });
            i += 1;
        }
    }
    Ok(out)
}

/// An expression of the subset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ex {
    Num(i64),
    Bool(bool),
    /// A parameter, or an enumeration constant.
    Name(String),
    /// A field of the object (`self->level`).
    Field(String),
    /// `!` or `-`.
    Un(char, Box<Ex>),
    /// An operator of C: `||`, `&&`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `+`,
    /// `-`, `*`.
    Bin(String, Box<Ex>, Box<Ex>),
}

#[derive(Debug, Clone)]
pub enum St {
    /// `self->field = value;` (also `+=`, `-=`, `++` and `--`).
    Assign(String, Ex, u32),
    If(Ex, Vec<St>, Option<Vec<St>>, u32),
    Return(Option<Ex>, u32),
    Break(u32),
    /// The event is refused by an exception (Python's `raise`, and a failed
    /// `assert`): the caller sees it was not taken.
    Raise(u32),
    /// `switch (e) { case …: … }`: each group of labels and its statements
    /// (`None` is `default`).
    Switch(Ex, Vec<(Vec<Option<String>>, Vec<St>)>, u32),
}

/// `#define NAME number`: a named constant (an idiom of C, step 20c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Define {
    pub name: String,
    pub value: i64,
    pub line: u32,
}

/// The named constants of a source: `#define NAME 12`, `-3`, `(5U)` or
/// `0x10`. Function-like macros and other values are not constants: names
/// that use them stay unknown, and are refused where they are read.
pub fn defines(src: &str) -> Vec<Define> {
    let mut out = Vec::new();
    for (k, l) in src.lines().enumerate() {
        let Some(rest) = l.trim_start().strip_prefix('#') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix("define") else {
            continue;
        };
        if !rest.starts_with([' ', '\t']) {
            continue;
        }
        let rest = rest.trim_start();
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() || rest[name.len()..].starts_with('(') {
            continue;
        }
        let Ok(toks) = tokens(&rest[name.len()..]) else {
            continue;
        };
        let t: Vec<&Tok> = toks.iter().map(|x| &x.t).collect();
        let op = |o: &Tok, s: &str| matches!(o, Tok::Op(x) if x == s);
        let value = match t.as_slice() {
            [Tok::Num(n)] => Some(*n),
            [m, Tok::Num(n)] if op(m, "-") => Some(-n),
            [a, Tok::Num(n), b] if op(a, "(") && op(b, ")") => Some(*n),
            [a, m, Tok::Num(n), b] if op(a, "(") && op(m, "-") && op(b, ")") => Some(-n),
            _ => None,
        };
        if let Some(value) = value {
            out.push(Define {
                name,
                value,
                line: u32::try_from(k + 1).unwrap_or(u32::MAX),
            });
        }
    }
    out
}

/// Replace each name that is a constant by its number, except the names of
/// `params` (a parameter hides a constant of the same name).
pub fn substitute(body: &mut [St], constants: &[Define], params: &[Param]) {
    fn ex(e: &mut Ex, c: &[Define], params: &[Param]) {
        match e {
            Ex::Name(n) if !params.iter().any(|p| p.name == *n) => {
                if let Some(d) = c.iter().find(|d| d.name == *n) {
                    *e = Ex::Num(d.value);
                }
            }
            Ex::Un(_, x) => ex(x, c, params),
            Ex::Bin(_, l, r) => {
                ex(l, c, params);
                ex(r, c, params);
            }
            _ => {}
        }
    }
    for s in body {
        match s {
            St::Assign(_, e, _) | St::Return(Some(e), _) => ex(e, constants, params),
            St::If(e, a, b, _) => {
                ex(e, constants, params);
                substitute(a, constants, params);
                if let Some(b) = b {
                    substitute(b, constants, params);
                }
            }
            St::Switch(e, groups, _) => {
                ex(e, constants, params);
                for (_, g) in groups {
                    substitute(g, constants, params);
                }
            }
            St::Return(None, _) | St::Break(_) | St::Raise(_) => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct Param {
    pub ty: String,
    pub name: String,
    pub pointer: bool,
}

#[derive(Debug, Clone)]
pub struct Func {
    pub ret: String,
    pub name: String,
    pub params: Vec<Param>,
    pub body: Vec<St>,
    pub line: u32,
    /// Why the function is not read, if it is not: it matters only if the
    /// function is one of the object's.
    pub error: Option<Error>,
    /// Calls it makes as statements that are assumed not to change the
    /// object (Python only), with their lines.
    pub calls: Vec<(String, u32)>,
}

#[derive(Debug, Clone)]
pub struct Enum {
    /// The names it is known by: its typedef name and `enum TAG`.
    pub names: Vec<String>,
    pub constants: Vec<String>,
    /// Their values, where the C gives numbers (counting on from the last).
    pub values: Vec<Option<i64>>,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub ty: String,
    pub name: String,
    pub line: u32,
}

/// A field the reader skipped: an array, a pointer, a bit field or a
/// nested structure. It stays outside the model.
#[derive(Debug, Clone)]
pub struct Skipped {
    pub name: String,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct Struct {
    pub names: Vec<String>,
    pub fields: Vec<Field>,
    pub skipped: Vec<Skipped>,
    pub line: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Unit {
    pub enums: Vec<Enum>,
    pub structs: Vec<Struct>,
    pub funcs: Vec<Func>,
}

struct P<'a> {
    t: &'a [Tk],
    i: usize,
    /// The name of the object parameter in the function being read.
    this: String,
}

impl P<'_> {
    fn line(&self) -> u32 {
        self.t.get(self.i).or(self.t.last()).map_or(0, |t| t.line)
    }
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|t| &t.t)
    }
    fn peek_at(&self, k: usize) -> Option<&Tok> {
        self.t.get(self.i + k).map(|t| &t.t)
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.peek(), Some(Tok::Op(o)) if o == op)
    }
    fn is_id(&self, id: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(o)) if o == id)
    }
    fn eat_op(&mut self, op: &str) -> bool {
        let yes = self.is_op(op);
        if yes {
            self.i += 1;
        }
        yes
    }
    fn expect_op(&mut self, op: &str) -> Result<()> {
        if self.eat_op(op) {
            Ok(())
        } else {
            err(self.line(), format!("expected `{op}`"))
        }
    }
    fn id(&mut self) -> Result<String> {
        match self.peek() {
            Some(Tok::Id(s)) => {
                let s = s.clone();
                self.i += 1;
                Ok(s)
            }
            _ => err(self.line(), "expected a name"),
        }
    }
    /// Skip to the matching closing bracket of the one at the cursor.
    fn skip_group(&mut self) {
        let mut depth = 0i32;
        while let Some(t) = self.peek() {
            if let Tok::Op(o) = t {
                match o.as_str() {
                    "(" | "{" | "[" => depth += 1,
                    ")" | "}" | "]" => depth -= 1,
                    _ => {}
                }
            }
            self.i += 1;
            if depth == 0 {
                return;
            }
        }
    }
    /// Skip a declaration up to its `;` at depth 0.
    fn skip_declaration(&mut self) {
        while let Some(t) = self.peek() {
            match t {
                Tok::Op(o) if o == ";" => {
                    self.i += 1;
                    return;
                }
                Tok::Op(o) if o == "(" || o == "{" || o == "[" => self.skip_group(),
                _ => self.i += 1,
            }
        }
    }
}

const QUALIFIERS: [&str; 6] = [
    "static", "inline", "const", "extern", "volatile", "register",
];

/// Read the declarations of a translation unit (headers first).
pub fn parse(tokens: &[Tk]) -> Result<Unit> {
    let mut p = P {
        t: tokens,
        i: 0,
        this: String::new(),
    };
    let mut u = Unit::default();
    while p.peek().is_some() {
        let line = p.line();
        let typedef = p.is_id("typedef");
        if typedef {
            p.i += 1;
        }
        if p.is_id("enum")
            && (matches!(p.peek_at(1), Some(Tok::Op(o)) if o == "{")
                || matches!(p.peek_at(2), Some(Tok::Op(o)) if o == "{"))
        {
            p.i += 1;
            let mut names = Vec::new();
            if let Some(Tok::Id(tag)) = p.peek() {
                names.push(format!("enum {tag}"));
                p.i += 1;
            }
            p.expect_op("{")?;
            let mut constants = Vec::new();
            let mut values: Vec<Option<i64>> = Vec::new();
            while !p.eat_op("}") {
                constants.push(p.id()?);
                let mut value = match values.last() {
                    None => Some(0),
                    Some(v) => v.and_then(|v| v.checked_add(1)),
                };
                if p.eat_op("=") {
                    // A number is read; another value is C's business (the
                    // model names constants).
                    let neg = p.eat_op("-");
                    value = match (p.peek().cloned(), p.peek_at(1)) {
                        (Some(Tok::Num(n)), Some(Tok::Op(o))) if o == "," || o == "}" => {
                            Some(if neg { -n } else { n })
                        }
                        _ => None,
                    };
                    while !p.is_op(",") && !p.is_op("}") && p.peek().is_some() {
                        p.i += 1;
                    }
                }
                values.push(value);
                p.eat_op(",");
            }
            if typedef {
                names.push(p.id()?);
            }
            p.expect_op(";")?;
            u.enums.push(Enum {
                names,
                constants,
                values,
                line,
            });
            continue;
        }
        if p.is_id("struct")
            && (matches!(p.peek_at(1), Some(Tok::Op(o)) if o == "{")
                || matches!(p.peek_at(2), Some(Tok::Op(o)) if o == "{"))
        {
            p.i += 1;
            let mut names = Vec::new();
            if let Some(Tok::Id(tag)) = p.peek() {
                names.push(format!("struct {tag}"));
                p.i += 1;
            }
            p.expect_op("{")?;
            let mut fields = Vec::new();
            let mut skipped = Vec::new();
            while !p.eat_op("}") {
                if p.peek().is_none() {
                    return err(line, "a structure that does not end");
                }
                let fl = p.line();
                let mut words = Vec::new();
                let mut plain = true;
                // The name of a field that is not plain: the last name
                // before its size, width or value (`char *name`, `a[4]`).
                let mut named = None;
                let mut sized = false;
                while !p.is_op(";") && p.peek().is_some() {
                    match p.peek() {
                        Some(Tok::Id(w)) => {
                            if plain {
                                words.push(w.clone());
                            }
                            if !sized {
                                named = Some(w.clone());
                            }
                            p.i += 1;
                        }
                        Some(Tok::Op(o)) if o == "(" || o == "{" || o == "[" => {
                            plain = false;
                            sized |= o == "[";
                            p.skip_group();
                        }
                        Some(Tok::Op(o)) => {
                            plain = false;
                            sized |= o == ":" || o == "=";
                            p.i += 1;
                        }
                        _ => {
                            plain = false;
                            p.i += 1;
                        }
                    }
                }
                p.i += 1;
                if !plain {
                    skipped.push(Skipped {
                        name: named.unwrap_or_default(),
                        line: fl,
                    });
                    continue;
                }
                let name = words.pop().ok_or(Error {
                    line: fl,
                    message: "a field without a name".into(),
                })?;
                let ty = words
                    .into_iter()
                    .filter(|w| !QUALIFIERS.contains(&w.as_str()))
                    .collect::<Vec<_>>()
                    .join(" ");
                fields.push(Field { ty, name, line: fl });
            }
            if typedef {
                names.push(p.id()?);
            }
            p.expect_op(";")?;
            u.structs.push(Struct {
                names,
                fields,
                skipped,
                line,
            });
            continue;
        }
        if typedef {
            p.skip_declaration();
            continue;
        }
        // A function, or another declaration.
        let start = p.i;
        let mut words = Vec::new();
        while let Some(Tok::Id(w)) = p.peek() {
            words.push(w.clone());
            p.i += 1;
        }
        if words.len() >= 2 && p.is_op("(") {
            let name = words.pop().unwrap_or_default();
            let ret = words
                .into_iter()
                .filter(|w| !QUALIFIERS.contains(&w.as_str()))
                .collect::<Vec<_>>()
                .join(" ");
            let open = p.i;
            p.i += 1;
            let mut params = Vec::new();
            let mut error = None;
            while !p.eat_op(")") {
                let mut words = Vec::new();
                let mut pointer = false;
                while !p.is_op(",") && !p.is_op(")") {
                    match p.peek() {
                        Some(Tok::Id(w)) => {
                            words.push(w.clone());
                            p.i += 1;
                        }
                        Some(Tok::Op(o)) if o == "*" => {
                            pointer = true;
                            p.i += 1;
                        }
                        _ => {
                            error = Some(Error {
                                line: p.line(),
                                message: "a parameter that is not a plain value".into(),
                            });
                            break;
                        }
                    }
                }
                if error.is_some() {
                    p.i = open;
                    p.skip_group();
                    break;
                }
                p.eat_op(",");
                if words == ["void"] {
                    continue;
                }
                let name = words.pop().unwrap_or_default();
                let ty = words
                    .into_iter()
                    .filter(|w| !QUALIFIERS.contains(&w.as_str()))
                    .collect::<Vec<_>>()
                    .join(" ");
                params.push(Param { ty, name, pointer });
            }
            if p.eat_op(";") {
                continue; // a prototype
            }
            if !p.is_op("{") {
                // Attributes, old-style parameters, a macro: not a body.
                p.skip_declaration();
                continue;
            }
            p.this = params
                .first()
                .filter(|q| q.pointer)
                .map(|q| q.name.clone())
                .unwrap_or_default();
            let at = p.i;
            let body = if error.is_some() {
                p.skip_group();
                Vec::new()
            } else {
                p.i += 1;
                match block(&mut p) {
                    Ok(b) => b,
                    Err(e) => {
                        // Kept with its error; read on after its body.
                        error = Some(e);
                        p.i = at;
                        p.skip_group();
                        Vec::new()
                    }
                }
            };
            u.funcs.push(Func {
                ret,
                name,
                params,
                body,
                line,
                error,
                calls: Vec::new(),
            });
            continue;
        }
        p.i = start;
        p.skip_declaration();
    }
    Ok(u)
}

/// The statements up to the closing `}` (consumed).
fn block(p: &mut P<'_>) -> Result<Vec<St>> {
    let mut out = Vec::new();
    while !p.eat_op("}") {
        if p.peek().is_none() {
            return err(p.line(), "a block is not closed");
        }
        statement(p, &mut out)?;
    }
    Ok(out)
}

/// One statement, or a block's statements, appended to `out`.
fn statement(p: &mut P<'_>, out: &mut Vec<St>) -> Result<()> {
    let line = p.line();
    if p.eat_op("{") {
        out.extend(block(p)?);
        return Ok(());
    }
    if p.eat_op(";") {
        return Ok(());
    }
    if p.is_id("if") {
        p.i += 1;
        p.expect_op("(")?;
        let c = expr(p, 0)?;
        p.expect_op(")")?;
        let mut then = Vec::new();
        statement(p, &mut then)?;
        let other = if p.is_id("else") {
            p.i += 1;
            let mut e = Vec::new();
            statement(p, &mut e)?;
            Some(e)
        } else {
            None
        };
        out.push(St::If(c, then, other, line));
        return Ok(());
    }
    if p.is_id("return") {
        p.i += 1;
        let e = if p.is_op(";") {
            None
        } else {
            Some(expr(p, 0)?)
        };
        p.expect_op(";")?;
        out.push(St::Return(e, line));
        return Ok(());
    }
    if p.is_id("break") {
        p.i += 1;
        p.expect_op(";")?;
        out.push(St::Break(line));
        return Ok(());
    }
    if p.is_id("switch") {
        p.i += 1;
        p.expect_op("(")?;
        let on = expr(p, 0)?;
        p.expect_op(")")?;
        p.expect_op("{")?;
        let mut groups: Vec<(Vec<Option<String>>, Vec<St>)> = Vec::new();
        while !p.eat_op("}") {
            if p.is_id("case") || p.is_id("default") {
                let label = if p.is_id("case") {
                    p.i += 1;
                    Some(p.id()?)
                } else {
                    p.i += 1;
                    None
                };
                p.expect_op(":")?;
                match groups.last_mut() {
                    Some((labels, body)) if body.is_empty() => labels.push(label),
                    _ => groups.push((vec![label], Vec::new())),
                }
                continue;
            }
            let Some((_, body)) = groups.last_mut() else {
                return err(p.line(), "a statement before the first `case`");
            };
            statement(p, body)?;
        }
        out.push(St::Switch(on, groups, line));
        return Ok(());
    }
    for word in ["for", "while", "do", "goto", "continue"] {
        if p.is_id(word) {
            return err(
                line,
                format!("`{word}`: loops and jumps are not lifted yet"),
            );
        }
    }
    // An assignment to a field of the object.
    let target = lvalue(p)?;
    let value = if p.eat_op("=") {
        expr(p, 0)?
    } else if p.eat_op("+=") || p.eat_op("-=") {
        let op = if matches!(&p.t[p.i - 1].t, Tok::Op(o) if o == "+=") {
            "+"
        } else {
            "-"
        };
        Ex::Bin(
            op.into(),
            Box::new(Ex::Field(target.clone())),
            Box::new(expr(p, 0)?),
        )
    } else if p.eat_op("++") || p.eat_op("--") {
        let op = if matches!(&p.t[p.i - 1].t, Tok::Op(o) if o == "++") {
            "+"
        } else {
            "-"
        };
        Ex::Bin(
            op.into(),
            Box::new(Ex::Field(target.clone())),
            Box::new(Ex::Num(1)),
        )
    } else {
        return err(
            line,
            "a statement that is not an assignment to a field of the object, `if`, `switch`, `return` or `break`",
        );
    };
    p.expect_op(";")?;
    out.push(St::Assign(target, value, line));
    Ok(())
}

/// `this->field`, or `(*this).field`.
fn lvalue(p: &mut P<'_>) -> Result<String> {
    let line = p.line();
    let name = p.id().or_else(|_| {
        err(
            line,
            "a statement that is not an assignment to a field of the object",
        )
    })?;
    if name != p.this || !p.eat_op("->") {
        return err(
            line,
            format!(
                "an assignment to {name}: only fields of the object ({}->…) are lifted",
                p.this
            ),
        );
    }
    p.id()
}

fn precedence(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" => 3,
        "<" | "<=" | ">" | ">=" => 4,
        "+" | "-" => 5,
        "*" => 6,
        _ => return None,
    })
}

const TYPES: [&str; 14] = [
    "int", "unsigned", "signed", "char", "short", "long", "bool", "_Bool", "int8_t", "uint8_t",
    "int16_t", "uint16_t", "int32_t", "uint32_t",
];

fn expr(p: &mut P<'_>, min: u8) -> Result<Ex> {
    let mut lhs = unary(p)?;
    while let Some(Tok::Op(op)) = p.peek() {
        let op = op.clone();
        if matches!(op.as_str(), "/" | "%" | "&" | "|" | "^" | "<<" | ">>") {
            return err(
                p.line(),
                format!("the operator `{op}` has no counterpart in models yet"),
            );
        }
        let Some(prec) = precedence(&op) else { break };
        if prec <= min {
            break;
        }
        p.i += 1;
        let rhs = expr(p, prec)?;
        lhs = Ex::Bin(op, Box::new(lhs), Box::new(rhs));
    }
    Ok(lhs)
}

fn unary(p: &mut P<'_>) -> Result<Ex> {
    let line = p.line();
    if p.eat_op("!") {
        return Ok(Ex::Un('!', Box::new(unary(p)?)));
    }
    if p.eat_op("-") {
        return Ok(match unary(p)? {
            Ex::Num(n) => Ex::Num(-n),
            e => Ex::Un('-', Box::new(e)),
        });
    }
    if p.eat_op("+") {
        return unary(p);
    }
    if p.is_op("(") {
        // A cast to an integer type is dropped: the model's ranges decide.
        if matches!(p.peek_at(1), Some(Tok::Id(t)) if TYPES.contains(&t.as_str())) {
            let mut k = 1;
            while matches!(p.peek_at(k), Some(Tok::Id(_))) {
                k += 1;
            }
            if matches!(p.peek_at(k), Some(Tok::Op(o)) if o == ")") {
                p.i += k + 1;
                return unary(p);
            }
        }
        p.i += 1;
        let e = expr(p, 0)?;
        p.expect_op(")")?;
        return Ok(e);
    }
    match p.peek().cloned() {
        Some(Tok::Num(n)) => {
            p.i += 1;
            Ok(Ex::Num(n))
        }
        Some(Tok::Str) => err(
            line,
            "a string or character literal: text is not lifted yet",
        ),
        Some(Tok::Id(name)) => {
            p.i += 1;
            match name.as_str() {
                "true" => return Ok(Ex::Bool(true)),
                "false" => return Ok(Ex::Bool(false)),
                _ => {}
            }
            if p.is_op("(") {
                return err(
                    line,
                    format!(
                        "a call to {name}: calls are left outside the model (ports) and not lifted yet"
                    ),
                );
            }
            if name == p.this && p.eat_op("->") {
                return Ok(Ex::Field(p.id()?));
            }
            Ok(Ex::Name(name))
        }
        _ => err(line, "expected a value"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_switch_on_state() {
        let src = "typedef enum { A_ON, A_OFF } a_state_t;\n\
                   typedef struct { a_state_t state; uint8_t n; } a_t;\n\
                   /* doc */ bool a_press(a_t *a, int32_t k) {\n  switch (a->state) {\n  case A_ON: if (a->n < 3 && k > 0) { a->n += k; return true; } break;\n  default: break;\n  }\n  return false;\n}\n";
        let u = parse(&tokens(src).unwrap()).unwrap();
        assert_eq!(u.enums[0].constants, ["A_ON", "A_OFF"]);
        assert_eq!(u.structs[0].fields[1].ty, "uint8_t");
        let f = &u.funcs[0];
        assert_eq!(f.name, "a_press");
        assert_eq!(f.params.len(), 2);
        let St::Switch(Ex::Field(s), groups, _) = &f.body[0] else {
            panic!("{:?}", f.body)
        };
        assert_eq!(s, "state");
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn precedence_is_c_s() {
        let src = "void f(t *o) { o->x = 1 + 2 * 3 - 4; }";
        let u = parse(&tokens(src).unwrap()).unwrap();
        let St::Assign(_, e, _) = &u.funcs[0].body[0] else {
            panic!()
        };
        // (1 + (2 * 3)) - 4
        let Ex::Bin(op, l, _) = e else { panic!() };
        assert_eq!(op, "-");
        assert!(matches!(&**l, Ex::Bin(o, _, _) if o == "+"));
    }

    #[test]
    fn named_constants_are_read_from_defines() {
        let src = "#define A 12\n#  define B (-3) /* note */\n#define C 0x10u\n\
                   #define F(x) ((x) + 1)\n#define S \"text\"\n#define E\n#ifdef A\n";
        let d: Vec<(String, i64, u32)> = defines(src)
            .into_iter()
            .map(|d| (d.name, d.value, d.line))
            .collect();
        assert_eq!(
            d,
            [
                ("A".to_string(), 12, 1),
                ("B".to_string(), -3, 2),
                ("C".to_string(), 16, 3)
            ]
        );
        // A parameter hides a constant of the same name.
        let mut body = vec![St::Assign(
            "x".into(),
            Ex::Bin(
                "+".into(),
                Box::new(Ex::Name("A".into())),
                Box::new(Ex::Name("C".into())),
            ),
            1,
        )];
        let p = [Param {
            ty: "int".into(),
            name: "C".into(),
            pointer: false,
        }];
        substitute(&mut body, &defines(src), &p);
        let St::Assign(_, e, _) = &body[0] else {
            panic!()
        };
        assert_eq!(
            *e,
            Ex::Bin(
                "+".into(),
                Box::new(Ex::Num(12)),
                Box::new(Ex::Name("C".into()))
            )
        );
    }

    #[test]
    fn refuses_what_it_does_not_read() {
        // The function is kept with why it is not read; what follows it,
        // and a string anywhere, are still read.
        let src = "void f(t *o) { for (;;) {} }\nstatic const char *name = \"x;\";\nbool g(t *o) { o->n = 1; return true; }";
        let u = parse(&tokens(src).unwrap()).unwrap();
        let e = u.funcs[0].error.as_ref().expect("refused");
        assert!(e.message.contains("loops"), "{e}");
        assert_eq!(u.funcs[1].name, "g");
        assert!(u.funcs[1].error.is_none());
        let u = parse(&tokens("bool h(t *o) { o->s = \"a\"; return true; }").unwrap()).unwrap();
        assert!(
            u.funcs[0]
                .error
                .as_ref()
                .unwrap()
                .message
                .contains("string")
        );
    }
}
