//! Events' bodies: statements, `match` on the state, and expressions.

use crate::c::{Ex, Result, St, Tok};

use super::{P, Returns, err};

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

pub(super) fn if_statement(p: &mut P<'_>, returns: Returns, tail: bool, st: &str) -> Result<St> {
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
