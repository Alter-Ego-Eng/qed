//! Statements and expressions of a function body.

use super::*;

/// The statements up to the closing `}` (consumed).
pub(super) fn block(p: &mut P<'_>) -> Result<Vec<St>> {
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
pub(super) fn statement(p: &mut P<'_>, out: &mut Vec<St>) -> Result<()> {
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
pub(super) fn lvalue(p: &mut P<'_>) -> Result<String> {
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

pub(super) fn precedence(op: &str) -> Option<u8> {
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

pub(super) const TYPES: [&str; 14] = [
    "int", "unsigned", "signed", "char", "short", "long", "bool", "_Bool", "int8_t", "uint8_t",
    "int16_t", "uint16_t", "int32_t", "uint32_t",
];

pub(super) fn expr(p: &mut P<'_>, min: u8) -> Result<Ex> {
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

pub(super) fn unary(p: &mut P<'_>) -> Result<Ex> {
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
