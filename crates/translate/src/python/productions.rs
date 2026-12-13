//! The parser's productions: constants, classes, methods, statements and
//! expressions, and the rewrites of method bodies.

use super::*;

/// `NAME = 12` (also `NAME: int = -3`, `NAME = (5)`): a named constant.
/// Leaves the parser after the statement when it is one, else where it was.
pub(super) fn constant(p: &mut P, name: &str, line: u32) -> Option<Define> {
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

pub(super) fn class(p: &mut P) -> R<Class> {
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

pub(super) fn method(p: &mut P) -> R<Method> {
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
pub(super) fn block(p: &mut P, ann: &mut Vec<(String, String)>) -> R<Vec<St>> {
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

pub(super) fn statement(p: &mut P, out: &mut Vec<St>, ann: &mut Vec<(String, String)>) -> R<()> {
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
pub(super) fn if_rest(p: &mut P, line: u32, ann: &mut Vec<(String, String)>) -> R<St> {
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

pub(super) fn simple(p: &mut P, out: &mut Vec<St>, ann: &mut Vec<(String, String)>) -> R<()> {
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
pub(super) fn call_statement(p: &P) -> Option<(String, usize)> {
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
pub(super) const RESERVED_PY: &[&str] = &[
    "return", "raise", "assert", "del", "global", "nonlocal", "import", "from", "pass", "yield",
    "await", "lambda", "not", "if", "while", "for", "with", "try", "class", "def", "super",
];

pub(super) fn expr(p: &mut P) -> R<Ex> {
    let mut l = and_expr(p)?;
    while p.eat_name("or") {
        let r = and_expr(p)?;
        l = Ex::Bin("||".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

pub(super) fn and_expr(p: &mut P) -> R<Ex> {
    let mut l = not_expr(p)?;
    while p.eat_name("and") {
        let r = not_expr(p)?;
        l = Ex::Bin("&&".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

pub(super) fn not_expr(p: &mut P) -> R<Ex> {
    if p.eat_name("not") {
        return Ok(Ex::Un('!', Box::new(not_expr(p)?)));
    }
    comparison(p)
}

/// A comparison, chained as Python chains them: `a < b <= c` is
/// `a < b and b <= c`.
pub(super) fn comparison(p: &mut P) -> R<Ex> {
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

pub(super) fn arith(p: &mut P) -> R<Ex> {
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

pub(super) fn term(p: &mut P) -> R<Ex> {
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

pub(super) fn unary(p: &mut P) -> R<Ex> {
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

pub(super) fn primary(p: &mut P) -> R<Ex> {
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
pub(super) fn map_ex(body: &mut [St], f: &mut dyn FnMut(&mut Ex)) {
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

pub(super) fn walk_ex(e: &mut Ex, f: &mut dyn FnMut(&mut Ex)) {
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

pub(super) fn reads_field(e: &Ex, field: &str) -> bool {
    match e {
        Ex::Field(f) => f == field,
        Ex::Un(_, x) => reads_field(x, field),
        Ex::Bin(_, l, r) => reads_field(l, field) || reads_field(r, field),
        _ => false,
    }
}

/// A condition decided for one state, or what is left of it.
pub(super) enum Pe {
    K(bool),
    E(Ex),
}

pub(super) fn decide(e: &Ex, state: &str, s: &str, line: u32) -> R<Pe> {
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
pub(super) fn specialise(
    body: &[St],
    state: &str,
    s: &str,
    assigned: &mut bool,
    out: &mut Vec<St>,
) -> R<()> {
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

pub(super) fn returns_bool(body: &[St]) -> bool {
    body.iter().any(|s| match s {
        St::Return(Some(Ex::Bool(_)), _) => true,
        St::If(_, a, b, _) => returns_bool(a) || b.as_deref().is_some_and(returns_bool),
        _ => false,
    })
}
