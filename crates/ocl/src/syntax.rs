//! A parser for OCL 2.4 constraint files: enough of the concrete syntax to
//! read every constraint and expression, so that the importer can say
//! precisely which construct lies outside qed's subset, rather than failing
//! on syntax. Deterministic, without backtracking.

/// An OCL expression.
#[derive(Debug, Clone, PartialEq)]
pub enum X {
    Int(i64),
    Real(String),
    Str(String),
    Bool(bool),
    /// `null`, `invalid`: parsed so that they can be refused by name.
    Undefined(String),
    SelfRef,
    Name(String),
    /// `Alarm::Occlusion`, `Filter::median`: a path of names.
    Path(Vec<String>),
    /// `x.name`, with `@pre` when marked.
    Prop(Box<X>, String, bool),
    /// `x.name(args)`, with `@pre` when marked.
    Call(Box<X>, String, Vec<X>, bool),
    /// `name(args)` or `A::b(args)`.
    Apply(Vec<String>, Vec<X>),
    /// `x->name(args)` or `x->name(v | body)`.
    Arrow(Box<X>, String, Option<String>, Vec<X>),
    Bin(String, Box<X>, Box<X>),
    Not(Box<X>),
    Neg(Box<X>),
    If(Box<X>, Box<X>, Box<X>),
    /// `Sequence{…}`, `Set{…}`, …: the kind and the items.
    Collection(String, Vec<X>),
}

/// One constraint: its context, kind (`inv`, `pre`, `post`, `init`, …),
/// name and expression.
#[derive(Debug, Clone, PartialEq)]
pub struct Constraint {
    pub context: Context,
    pub kind: String,
    pub name: Option<String>,
    pub expr: X,
    pub line: u32,
}

/// `context Pump`, `context Pump::rate : Integer`, `context Pump::tick(dose :
/// Integer)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    pub class: String,
    pub feature: Option<String>,
    /// For an operation: its parameters, name and type as written.
    pub params: Option<Vec<(String, String)>>,
    pub ty: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum T {
    Name(String),
    Int(String),
    Str(String),
    Op(String),
    End,
}

#[derive(Debug, Clone)]
struct Tok {
    t: T,
    line: u32,
}

fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = text.chars().collect();
    let (mut i, mut line) = (0, 1u32);
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                if c[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
        } else if ch.is_alphabetic() || ch == '_' {
            let start = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok {
                t: T::Name(c[start..i].iter().collect()),
                line,
            });
        } else if ch.is_ascii_digit() {
            let start = i;
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || (c[i] == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            out.push(Tok {
                t: T::Int(c[start..i].iter().collect()),
                line,
            });
        } else if ch == '\'' {
            let mut s = String::new();
            i += 1;
            while i < c.len() && c[i] != '\'' {
                if c[i] == '\\' && i + 1 < c.len() {
                    i += 1;
                }
                s.push(c[i]);
                i += 1;
            }
            if i >= c.len() {
                return Err(format!("line {line}: a text without its closing quote"));
            }
            i += 1;
            out.push(Tok { t: T::Str(s), line });
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let op = if ["::", "->", "<=", ">=", "<>", "^^"].contains(&two.as_str()) {
                two
            } else {
                ch.to_string()
            };
            if !"::-><=>=<>^^+*/(){}[],.|:@;?".contains(op.chars().next().unwrap_or(' '))
                && op != "="
            {
                return Err(format!("line {line}: unexpected character {ch:?}"));
            }
            i += op.chars().count();
            out.push(Tok { t: T::Op(op), line });
        }
    }
    out.push(Tok { t: T::End, line });
    Ok(out)
}

struct P {
    toks: Vec<Tok>,
    i: usize,
}

const CLAUSES: &[&str] = &["inv", "pre", "post", "init", "derive", "body", "def"];

impl P {
    fn peek(&self) -> &T {
        &self.toks[self.i].t
    }
    fn line(&self) -> u32 {
        self.toks[self.i].line
    }
    fn next(&mut self) -> T {
        let t = self.toks[self.i].t.clone();
        if self.i + 1 < self.toks.len() {
            self.i += 1;
        }
        t
    }
    fn is_op(&self, o: &str) -> bool {
        matches!(self.peek(), T::Op(x) if x == o)
    }
    fn is_name(&self, n: &str) -> bool {
        matches!(self.peek(), T::Name(x) if x == n)
    }
    fn fail<A>(&self, what: &str) -> Result<A, String> {
        Err(format!(
            "line {}: expected {what}, found {}",
            self.line(),
            match self.peek() {
                T::Name(n) | T::Int(n) => format!("\"{n}\""),
                T::Str(s) => format!("'{s}'"),
                T::Op(o) => format!("\"{o}\""),
                T::End => "the end of the text".into(),
            }
        ))
    }
    fn op(&mut self, o: &str) -> Result<(), String> {
        if self.is_op(o) {
            self.next();
            Ok(())
        } else {
            self.fail(&format!("\"{o}\""))
        }
    }
    fn name(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            T::Name(n) => {
                self.next();
                Ok(n)
            }
            _ => self.fail("a name"),
        }
    }

    /// A type as written, kept as text: `Integer`, `Sequence(Integer)`.
    fn ty(&mut self) -> Result<String, String> {
        let mut s = self.name()?;
        while self.is_op("::") {
            self.next();
            s.push_str("::");
            s.push_str(&self.name()?);
        }
        if self.is_op("(") {
            self.next();
            let inner = self.ty()?;
            self.op(")")?;
            s = format!("{s}({inner})");
        }
        Ok(s)
    }

    fn file(&mut self) -> Result<Vec<Constraint>, String> {
        let mut out = Vec::new();
        if self.is_name("package") {
            self.next();
            self.name()?;
            while self.is_op("::") {
                self.next();
                self.name()?;
            }
        }
        loop {
            if self.is_name("endpackage") {
                self.next();
            }
            if *self.peek() == T::End {
                return Ok(out);
            }
            if !self.is_name("context") {
                return self.fail("\"context\"");
            }
            self.next();
            let context = self.context()?;
            if !matches!(self.peek(), T::Name(n) if CLAUSES.contains(&n.as_str())) {
                return self.fail("a constraint (\"inv\", \"pre\", \"post\", \"init\", ...)");
            }
            while matches!(self.peek(), T::Name(n) if CLAUSES.contains(&n.as_str())) {
                let line = self.line();
                let kind = self.name()?;
                if kind == "def" {
                    return Err(format!(
                        "line {line}: \"def\" defines a new feature; qed defines features in the model"
                    ));
                }
                let name = if self.is_op(":") {
                    None
                } else {
                    Some(self.name()?)
                };
                self.op(":")?;
                let expr = self.expr()?;
                out.push(Constraint {
                    context: context.clone(),
                    kind,
                    name,
                    expr,
                    line,
                });
            }
        }
    }

    fn context(&mut self) -> Result<Context, String> {
        let mut path = vec![self.name()?];
        while self.is_op("::") {
            self.next();
            path.push(self.name()?);
        }
        let (class, feature) = if path.len() == 1 {
            (path.remove(0), None)
        } else {
            let f = path.pop();
            (path.join("::"), f)
        };
        let mut params = None;
        if self.is_op("(") {
            self.next();
            let mut ps = Vec::new();
            while !self.is_op(")") {
                let n = self.name()?;
                self.op(":")?;
                ps.push((n, self.ty()?));
                if self.is_op(",") {
                    self.next();
                }
            }
            self.op(")")?;
            params = Some(ps);
        }
        let ty = if self.is_op(":") && params.is_some() || self.is_op(":") && feature.is_some() {
            self.next();
            Some(self.ty()?)
        } else {
            None
        };
        Ok(Context {
            class,
            feature,
            params,
            ty,
        })
    }

    fn expr(&mut self) -> Result<X, String> {
        self.binary(0)
    }

    /// Precedence climbing: implies < or/xor < and < = <> < relational <
    /// additive < multiplicative.
    fn binary(&mut self, level: usize) -> Result<X, String> {
        const LEVELS: &[&[&str]] = &[
            &["implies"],
            &["or", "xor"],
            &["and"],
            &["=", "<>"],
            &["<", ">", "<=", ">="],
            &["+", "-"],
            &["*", "/", "div", "mod"],
        ];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut lhs = self.binary(level + 1)?;
        loop {
            let op = match self.peek() {
                T::Op(o) | T::Name(o) if LEVELS[level].contains(&o.as_str()) => o.clone(),
                _ => return Ok(lhs),
            };
            self.next();
            let rhs = self.binary(level + 1)?;
            lhs = X::Bin(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn unary(&mut self) -> Result<X, String> {
        if self.is_name("not") {
            self.next();
            return Ok(X::Not(Box::new(self.unary()?)));
        }
        if self.is_op("-") {
            self.next();
            return Ok(X::Neg(Box::new(self.unary()?)));
        }
        self.postfix()
    }

    fn args(&mut self) -> Result<Vec<X>, String> {
        let mut args = Vec::new();
        while !self.is_op(")") {
            args.push(self.expr()?);
            if self.is_op(",") {
                self.next();
            } else if !self.is_op(")") {
                return self.fail("\",\" or \")\"");
            }
        }
        self.op(")")?;
        Ok(args)
    }

    fn pre(&mut self) -> bool {
        if self.is_op("@") {
            self.next();
            if self.is_name("pre") {
                self.next();
            }
            true
        } else {
            false
        }
    }

    fn postfix(&mut self) -> Result<X, String> {
        let mut x = self.primary()?;
        loop {
            if self.is_op(".") {
                self.next();
                let n = self.name()?;
                if self.is_op("(") {
                    self.next();
                    let args = self.args()?;
                    let pre = self.pre();
                    x = X::Call(Box::new(x), n, args, pre);
                } else {
                    let pre = self.pre();
                    x = X::Prop(Box::new(x), n, pre);
                }
            } else if self.is_op("->") {
                self.next();
                let n = self.name()?;
                self.op("(")?;
                // `v | body` or `v : T | body`: an iterator variable.
                let var = match (self.peek().clone(), &self.toks[self.i + 1].t) {
                    (T::Name(v), T::Op(o)) if o == "|" || o == ":" => {
                        self.next();
                        if self.is_op(":") {
                            self.next();
                            self.ty()?;
                        }
                        self.op("|")?;
                        Some(v)
                    }
                    _ => None,
                };
                let args = self.args()?;
                x = X::Arrow(Box::new(x), n, var, args);
            } else if self.is_op("^") || self.is_op("^^") {
                return Err(format!(
                    "line {}: message expressions (\"^\", \"^^\") are outside qed's subset of OCL",
                    self.line()
                ));
            } else {
                return Ok(x);
            }
        }
    }

    fn primary(&mut self) -> Result<X, String> {
        match self.peek().clone() {
            T::Int(n) => {
                self.next();
                if n.contains('.') {
                    Ok(X::Real(n))
                } else {
                    n.parse()
                        .map(X::Int)
                        .map_err(|_| format!("line {}: {n} is too large", self.line()))
                }
            }
            T::Str(s) => {
                self.next();
                Ok(X::Str(s))
            }
            T::Op(o) if o == "(" => {
                self.next();
                let e = self.expr()?;
                self.op(")")?;
                Ok(e)
            }
            T::Name(n) => {
                self.next();
                match n.as_str() {
                    "true" | "false" => Ok(X::Bool(n == "true")),
                    "null" | "invalid" => Ok(X::Undefined(n)),
                    "self" => Ok(X::SelfRef),
                    "if" => {
                        let c = self.expr()?;
                        if !self.is_name("then") {
                            return self.fail("\"then\"");
                        }
                        self.next();
                        let a = self.expr()?;
                        if !self.is_name("else") {
                            return self.fail("\"else\"");
                        }
                        self.next();
                        let b = self.expr()?;
                        if !self.is_name("endif") {
                            return self.fail("\"endif\"");
                        }
                        self.next();
                        Ok(X::If(Box::new(c), Box::new(a), Box::new(b)))
                    }
                    "let" => Err(format!(
                        "line {}: \"let\" is outside qed's subset of OCL: name the value in the model instead",
                        self.line()
                    )),
                    "Sequence" | "Set" | "Bag" | "OrderedSet" | "Tuple" if self.is_op("{") => {
                        self.next();
                        let mut items = Vec::new();
                        while !self.is_op("}") {
                            items.push(self.expr()?);
                            if self.is_op(",") {
                                self.next();
                            } else if !self.is_op("}") {
                                return self.fail("\",\" or \"}\"");
                            }
                        }
                        self.op("}")?;
                        Ok(X::Collection(n, items))
                    }
                    _ => {
                        let mut path = vec![n];
                        while self.is_op("::") {
                            self.next();
                            path.push(self.name()?);
                        }
                        if self.is_op("(") {
                            self.next();
                            let args = self.args()?;
                            return Ok(X::Apply(path, args));
                        }
                        Ok(if path.len() == 1 {
                            X::Name(path.remove(0))
                        } else {
                            X::Path(path)
                        })
                    }
                }
            }
            _ => self.fail("an expression"),
        }
    }
}

/// Parse an OCL constraint file.
pub fn parse(text: &str) -> Result<Vec<Constraint>, String> {
    let mut p = P {
        toks: lex(text)?,
        i: 0,
    };
    p.file()
}
