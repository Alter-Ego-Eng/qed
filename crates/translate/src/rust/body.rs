//! Events' bodies: statements, `match` on the state, and expressions.

use crate::c::{Ex, Result, St, Tok};

use super::{Let, P, Returns, err};

/// How deep inlined methods may call each other.
const DEPTH: u32 = 16;

/// Whether `e` reads the field `f`.
fn reads(e: &Ex, f: &str) -> bool {
    match e {
        Ex::Field(g) => g == f,
        Ex::Un(_, x) => reads(x, f),
        Ex::Bin(_, a, b) => reads(a, f) || reads(b, f),
        _ => false,
    }
}

/// The fields statements assign.
fn assigned(sts: &[St], out: &mut Vec<String>) {
    for s in sts {
        match s {
            St::Assign(f, _, _) => out.push(f.clone()),
            St::If(_, a, b, _) => {
                assigned(a, out);
                if let Some(b) = b {
                    assigned(b, out);
                }
            }
            St::Switch(_, arms, _) => arms.iter().for_each(|(_, b)| assigned(b, out)),
            _ => {}
        }
    }
}

/// Whether statements return.
fn returns_in(sts: &[St]) -> bool {
    sts.iter().any(|s| match s {
        St::Return(..) => true,
        St::If(_, a, b, _) => returns_in(a) || b.as_deref().is_some_and(returns_in),
        St::Switch(_, arms, _) => arms.iter().any(|(_, b)| returns_in(b)),
        _ => false,
    })
}

/// A field was assigned: the bindings that read it no longer stand for
/// their values.
fn assigned_field(p: &mut P<'_>, f: &str) {
    for l in &mut p.lets {
        if l.stale.is_none() && reads(&l.value, f) {
            l.stale = Some(f.to_string());
        }
    }
}

/// After one of several branches: the bindings are stale if any branch
/// made them so; the next branch starts from `before`.
fn branch_done(p: &mut P<'_>, before: &[Let], merged: &mut [Let]) {
    let done = std::mem::replace(&mut p.lets, before.to_vec());
    for (m, d) in merged.iter_mut().zip(done) {
        if m.stale.is_none() {
            m.stale = d.stale;
        }
    }
}

/// The arguments of a call, `(a, b)`.
fn arguments(p: &mut P<'_>) -> Result<Vec<Ex>> {
    p.expect_op("(")?;
    let mut args = Vec::new();
    while !p.eat_op(")") {
        args.push(expr(p)?);
        if !p.eat_op(",") && !p.is_op(")") {
            return err(p.line(), "expected `,` or `)` in a call");
        }
    }
    Ok(args)
}

/// A parser for the body of a method read where it is called: its
/// parameters stand for the call's arguments.
fn callee<'a>(
    p: &P<'a>,
    name: &str,
    params: &[String],
    args: Vec<Ex>,
    at: usize,
    line: u32,
) -> Result<P<'a>> {
    if p.depth >= DEPTH {
        return err(
            line,
            format!("the method {name} calls itself, directly or not: not lifted"),
        );
    }
    if params.len() != args.len() {
        return err(
            line,
            format!(
                "the method {name} takes {} values, called with {}",
                params.len(),
                args.len()
            ),
        );
    }
    let mut q = P::new(p.t, at);
    q.inline = p.inline;
    q.depth = p.depth + 1;
    q.lets = params
        .iter()
        .zip(args)
        .map(|(n, value)| Let {
            name: n.clone(),
            value,
            stale: None,
        })
        .collect();
    Ok(q)
}

/// `let name = value;` (also `let name: T = value;`).
fn let_statement(p: &mut P<'_>) -> Result<()> {
    let line = p.line();
    p.eat_id("let");
    if p.is_id("mut") {
        return err(
            line,
            "a variable that changes (`let mut`): not lifted yet; a field of the object holds what changes",
        );
    }
    let Some(Tok::Id(name)) = p.peek().cloned() else {
        return err(line, "a `let` with a pattern: not lifted yet");
    };
    p.i += 1;
    if p.eat_op(":") {
        p.ty()?;
    }
    if !p.eat_op("=") {
        return err(line, "a `let` without a value: not lifted yet");
    }
    let value = expr(p)?;
    p.expect_op(";")?;
    p.lets.push(Let {
        name,
        value,
        stale: None,
    });
    Ok(())
}

/// The body of a query, `{ let …; value }` or `{ return value; }`.
fn query_body(p: &mut P<'_>) -> Result<Ex> {
    p.expect_op("{")?;
    while p.is_id("let") {
        let_statement(p)?;
    }
    p.eat_id("return");
    let e = expr(p)?;
    p.eat_op(";");
    if !p.eat_op("}") {
        return err(
            p.line(),
            "a query whose body is more than `let` bindings and one value: not lifted yet",
        );
    }
    Ok(e)
}

/// `matches!(value, A | B if guard)`: whether the value is one of them.
fn matches_macro(p: &mut P<'_>) -> Result<Ex> {
    let line = p.line();
    p.expect_op("(")?;
    let on = expr(p)?;
    p.expect_op(",")?;
    let mut cond: Option<Ex> = None;
    loop {
        p.eat_op("|");
        let mut path = vec![p.ident()?];
        while p.eat_op("::") {
            path.push(p.ident()?);
        }
        if p.is_op("(") || p.is_op("{") || path[0] == "_" {
            return err(
                line,
                "a `matches!` pattern other than variants: not lifted yet",
            );
        }
        let test = Ex::Bin(
            "==".into(),
            Box::new(on.clone()),
            Box::new(Ex::Name(path.pop().unwrap_or_default())),
        );
        cond = Some(match cond {
            None => test,
            Some(c) => Ex::Bin("||".into(), Box::new(c), Box::new(test)),
        });
        if !p.is_op("|") {
            break;
        }
    }
    let mut cond = cond.unwrap_or(Ex::Bool(false));
    if p.eat_id("if") {
        let g = expr(p)?;
        cond = Ex::Bin("&&".into(), Box::new(cond), Box::new(g));
    }
    p.eat_op(",");
    p.expect_op(")")?;
    Ok(cond)
}

/// An expression's value read as whether the event was taken, for a
/// method that returns one: `true`, `false`, `Ok(…)`, `Err(…)`.
pub(super) fn verdict(p: &mut P<'_>, returns: Returns) -> Result<Option<Ex>> {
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
pub(super) fn block(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<Vec<St>> {
    p.expect_op("{")?;
    let mut out = Vec::new();
    let scope = p.lets.len();
    loop {
        if p.eat_op("}") {
            p.lets.truncate(scope);
            return Ok(out);
        }
        if p.peek().is_none() {
            return err(p.line(), "a block that does not end");
        }
        statement(p, returns, tail, st, &mut out)?;
    }
}

/// Whether the statement just read ends its block (it is then the tail).
pub(super) fn at_end(p: &P<'_>) -> bool {
    p.is_op("}")
}

pub(super) fn statement(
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
        return let_statement(p);
    }
    // `self.helper(…);`: the helper's statements, read here.
    if p.is_id("self")
        && matches!(p.peek_at(1), Some(Tok::Op(o)) if o == ".")
        && matches!(p.peek_at(3), Some(Tok::Op(o)) if o == "(")
        && let Some(Tok::Id(h)) = p.peek_at(2).cloned()
        && let Some((params, at)) = p.inline.and_then(|i| i.helpers.get(&h)).cloned()
    {
        p.i += 3;
        let args = arguments(p)?;
        p.eat_op(";");
        let mut q = callee(p, &h, &params, args, at, line)?;
        let body = block(&mut q, Returns::Nothing, false, st)?;
        if returns_in(&body) {
            return err(
                line,
                format!("the helper {h} returns early: not lifted yet"),
            );
        }
        let mut fields = Vec::new();
        assigned(&body, &mut fields);
        for f in &fields {
            assigned_field(p, f);
        }
        out.extend(body);
        return Ok(());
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
            assigned_field(p, &f);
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
        // A value whose own reading failed: say why.
        Err(e) if tail && e.line == line && !e.message.starts_with("a value") => Err(e),
        _ => {
            p.i = at;
            err(
                line,
                "a statement other than an assignment to a field, `if`, `match`, `return`, `assert!` or `panic!`: not lifted yet",
            )
        }
    }
}

pub(super) fn if_statement(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<St> {
    let line = p.line();
    p.eat_id("if");
    if p.is_id("let") {
        return err(line, "`if let`: not lifted yet");
    }
    let c = expr(p)?;
    let before = p.lets.clone();
    let mut merged = before.clone();
    let a = block(p, returns, tail, st)?;
    branch_done(p, &before, &mut merged);
    let b = if p.eat_id("else") {
        if p.is_id("if") {
            Some(vec![if_statement(p, returns, tail, st)?])
        } else {
            Some(block(p, returns, tail, st)?)
        }
    } else {
        None
    };
    branch_done(p, &before, &mut merged);
    p.lets = merged;
    Ok(St::If(c, a, b, line))
}

/// `match self.state { A | B if g => …, _ => … }` as the chain of tests it
/// stands for.
pub(super) fn match_statement(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<St> {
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
    let before = p.lets.clone();
    let mut merged = before.clone();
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
        branch_done(p, &before, &mut merged);
        arms.push((cond, body, aline));
    }
    p.lets = merged;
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

pub(super) fn expr(p: &mut P<'_>) -> Result<Ex> {
    let mut l = and_expr(p)?;
    while p.eat_op("||") {
        let r = and_expr(p)?;
        l = Ex::Bin("||".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

pub(super) fn and_expr(p: &mut P<'_>) -> Result<Ex> {
    let mut l = comparison(p)?;
    while p.eat_op("&&") {
        let r = comparison(p)?;
        l = Ex::Bin("&&".into(), Box::new(l), Box::new(r));
    }
    Ok(l)
}

pub(super) fn comparison(p: &mut P<'_>) -> Result<Ex> {
    let l = arith(p)?;
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        if p.eat_op(op) {
            let r = arith(p)?;
            return Ok(Ex::Bin(op.into(), Box::new(l), Box::new(r)));
        }
    }
    Ok(l)
}

pub(super) fn arith(p: &mut P<'_>) -> Result<Ex> {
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

pub(super) fn term(p: &mut P<'_>) -> Result<Ex> {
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

pub(super) fn unary(p: &mut P<'_>) -> Result<Ex> {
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

pub(super) fn primary(p: &mut P<'_>) -> Result<Ex> {
    let line = p.line();
    // A `let` binding's name: its value (not a path, `Mode::A`).
    if let Some(Tok::Id(w)) = p.peek()
        && !matches!(p.peek_at(1), Some(Tok::Op(o)) if o == "::")
        && let Some(l) = p.lets.iter().rev().find(|l| &l.name == w)
    {
        if let Some(f) = &l.stale {
            return err(
                line,
                format!(
                    "{w} is read after the field {f}, which its value reads, was assigned: not lifted yet"
                ),
            );
        }
        let v = l.value.clone();
        p.i += 1;
        return Ok(v);
    }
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
                let Some((params, at)) = p.inline.and_then(|i| i.queries.get(&f)).cloned() else {
                    return err(line, format!("the call of the method {f}: not lifted yet"));
                };
                let args = arguments(p)?;
                let mut q = callee(p, &f, &params, args, at, line)?;
                return query_body(&mut q);
            }
            if p.is_op(".") {
                if let Some(Tok::Id(m)) = p.peek_at(1)
                    && matches!(p.peek_at(2), Some(Tok::Op(o)) if o == "(")
                {
                    return err(
                        line,
                        format!("the method {m} of the field {f}: not lifted yet"),
                    );
                }
                return err(line, format!("a field of the field {f}: not lifted yet"));
            }
            Ok(Ex::Field(f))
        }
        Some(Tok::Id(w))
            if w == "matches" && matches!(p.peek_at(1), Some(Tok::Op(o)) if o == "!") =>
        {
            p.i += 2;
            matches_macro(p)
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
