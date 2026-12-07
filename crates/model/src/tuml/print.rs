//! Canonical printer: the one `.tuml` spelling of an IR model.
//! Order: header, enumerations, then each class followed by its rules and its
//! state machine, then associations. Parentheses only where precedence needs them.

use std::fmt;

use super::names::{last_segment, words};
use crate::ir::{
    AttrKind, Attribute, BinaryOp, Class, Expr, Model, Multiplicity, PrimType, StateMachine,
    TypeRef, UnaryOp,
};

/// The IR holds something the language cannot spell (e.g. a multiplicity of 2..5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintError {
    pub element: String,
    pub message: String,
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.element, self.message)
    }
}

impl std::error::Error for PrintError {}

type Result<T> = std::result::Result<T, PrintError>;

fn err<T>(element: &str, message: impl Into<String>) -> Result<T> {
    Err(PrintError {
        element: element.to_string(),
        message: message.into(),
    })
}

/// "a" or "an", decided from spelling only (deterministic): "an" before a vowel,
/// except before a "you" or "w" sound spelled U+consonant+vowel (Unary, Unit,
/// User), "Eu" (Euro) or "One".
fn article(name: &str, capital: bool) -> &'static str {
    let l: Vec<char> = name.chars().map(|c| c.to_ascii_lowercase()).collect();
    let vowel = |c: Option<&char>| matches!(c, Some('a' | 'e' | 'i' | 'o' | 'u'));
    let an = match l.first() {
        Some('a' | 'i') => true,
        Some('e') => l.get(1) != Some(&'u'),
        Some('o') => !l.starts_with(&['o', 'n', 'e']),
        Some('u') => !(!vowel(l.get(1)) && l.get(1).is_some() && vowel(l.get(2))),
        _ => false,
    };
    match (an, capital) {
        (true, true) => "An",
        (false, true) => "A",
        (true, false) => "an",
        (false, false) => "a",
    }
}

/// How much of each description to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// No descriptions: the structure only.
    Structure,
    /// The first sentence (or first line) of each description.
    Summary,
    /// Descriptions in full. This is the canonical form.
    Full,
}

pub fn print(model: &Model) -> Result<String> {
    print_with(model, Detail::Full)
}

/// The first sentence of a description, or its first line if shorter.
fn summary(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let line = line.trim_start_matches('#').trim();
    match line.find(". ") {
        Some(i) => line[..=i].to_string(),
        None => line.to_string(),
    }
}

/// Description lines, each prefixed with `indent` and `> `.
fn desc(out: &mut String, text: &Option<String>, indent: &str, detail: Detail) {
    let Some(text) = text else { return };
    let text = match detail {
        Detail::Structure => return,
        Detail::Summary => summary(text),
        Detail::Full => text.clone(),
    };
    for line in text.lines() {
        if line.is_empty() {
            out.push_str(&format!("{indent}>\n"));
        } else {
            out.push_str(&format!("{indent}> {line}\n"));
        }
    }
}

pub fn print_with(model: &Model, detail: Detail) -> Result<String> {
    let mut head = format!("Model {}, version {}.\n", model.name, model.version);
    desc(&mut head, &model.description, "", detail);
    let mut blocks: Vec<String> = vec![head];
    for e in &model.enums {
        let long =
            detail != Detail::Structure && e.literals.iter().any(|l| l.description.is_some());
        let mut s;
        if long {
            s = format!("{} {} is one of:\n", article(&e.name, true), e.name);
            desc(&mut s, &e.description, "", detail);
            for l in &e.literals {
                s.push_str(&format!("  - {}\n", l.name));
                desc(&mut s, &l.description, "    ", detail);
            }
        } else {
            let lits: Vec<&str> = e.literals.iter().map(|l| l.name.as_str()).collect();
            s = format!(
                "{} {} is one of: {}.\n",
                article(&e.name, true),
                e.name,
                lits.join(", ")
            );
            desc(&mut s, &e.description, "", detail);
        }
        blocks.push(s);
    }
    for c in &model.classes {
        blocks.push(class(c, detail)?);
        for inv in &c.invariants {
            let mut s = format!(
                "Rule \"{}\" for {} {}:\n  {}.\n",
                words(&inv.name),
                article(&c.name, false),
                c.name,
                condition(&inv.id, &inv.expr)?
            );
            desc(&mut s, &inv.description, "", detail);
            blocks.push(s);
        }
        if let Some(sm) = &c.statemachine {
            blocks.push(statemachine(c, sm, detail)?);
        }
    }
    for a in &model.associations {
        let mut s = format!("Association {}:\n", a.name);
        desc(&mut s, &a.description, "", detail);
        for end in &a.ends {
            s.push_str(&format!(
                "  - {}: {}{}\n",
                words(&end.name),
                mult(&end.id, &end.multiplicity)?,
                end.participant
            ));
            desc(&mut s, &end.description, "    ", detail);
        }
        blocks.push(s);
    }
    Ok(blocks.join("\n"))
}

fn class(c: &Class, detail: Detail) -> Result<String> {
    let mut s = format!("{} {} ", article(&c.name, true), c.name);
    match (&c.superclass, c.r#abstract) {
        (None, false) => {
            if c.attrs.is_empty() {
                return err(
                    &c.id,
                    "a class that is neither abstract nor a kind of another class needs attributes",
                );
            }
            s.push_str("has:\n");
        }
        (None, true) => s.push_str("is abstract"),
        (Some(sup), false) => s.push_str(&format!("is {} kind of {sup}", article("kind", false))),
        (Some(sup), true) => s.push_str(&format!("is an abstract kind of {sup}")),
    }
    if c.superclass.is_some() || c.r#abstract {
        s.push_str(if c.attrs.is_empty() {
            ".\n"
        } else {
            " and has:\n"
        });
    }
    desc(&mut s, &c.description, "", detail);
    for a in &c.attrs {
        s.push_str(&format!("  - {}: {}\n", words(&a.name), attr_type(a)?));
        desc(&mut s, &a.description, "    ", detail);
    }
    Ok(s)
}

fn mult(element: &str, m: &Multiplicity) -> Result<&'static str> {
    Ok(match (m.lower, m.upper) {
        (1, Some(1)) => "",
        (0, Some(1)) => "optional ",
        (0, None) => "list of ",
        (1, None) => "one or more ",
        _ => {
            return err(
                element,
                "only exactly one, optional, list of, and one or more can be written",
            );
        }
    })
}

fn type_name(t: &TypeRef) -> String {
    match t {
        TypeRef::PrimTypeRef { prim } => match prim {
            PrimType::String => "text",
            PrimType::Int => "integer",
            PrimType::Decimal => "decimal",
            PrimType::Bool => "boolean",
            PrimType::Id => "identifier",
        }
        .to_string(),
        TypeRef::EnumTypeRef { target } | TypeRef::ClassTypeRef { target } => target.clone(),
    }
}

fn attr_type(a: &Attribute) -> Result<String> {
    let m = mult(&a.id, &a.multiplicity)?;
    let reference = match a.kind {
        AttrKind::Value => "",
        AttrKind::Ref if a.multiplicity.upper.is_none() => "references to ",
        AttrKind::Ref => "reference to ",
    };
    Ok(format!("{m}{reference}{}", type_name(&a.r#type)))
}

fn statemachine(c: &Class, sm: &StateMachine, detail: Detail) -> Result<String> {
    let mut s = format!(
        "State machine {} for {} {}:\n",
        sm.name,
        article(&c.name, false),
        c.name
    );
    desc(&mut s, &sm.description, "", detail);
    let states: Vec<String> = sm
        .states
        .iter()
        .map(|st| {
            let initial = st.id == sm.initial;
            let marker = match (initial, st.r#final) {
                (true, true) => " (initial and final)",
                (true, false) => " (initial)",
                (false, true) => " (final)",
                (false, false) => "",
            };
            format!("{}{marker}", st.name)
        })
        .collect();
    if detail != Detail::Structure && sm.states.iter().any(|st| st.description.is_some()) {
        s.push_str("  - states:\n");
        for (line, st) in states.iter().zip(&sm.states) {
            s.push_str(&format!("    - {line}\n"));
            desc(&mut s, &st.description, "      ", detail);
        }
    } else {
        s.push_str(&format!("  - states: {}\n", states.join(", ")));
    }
    for t in &sm.transitions {
        let mut line = format!("  - on {}", words(&t.event.name));
        if !t.event.params.is_empty() {
            let ps: Vec<String> = t
                .event
                .params
                .iter()
                .map(|p| format!("{} ({})", words(&p.name), type_name(&p.r#type)))
                .collect();
            line.push_str(&format!(" with {}", ps.join(" and ")));
        }
        line.push_str(&format!(
            ", {} becomes {}",
            last_segment(&t.source),
            last_segment(&t.target)
        ));
        if let Some(g) = &t.guard {
            line.push_str(&format!(" if {}", condition(&t.id, g)?));
        }
        if !t.effect.is_empty() {
            let es: Vec<String> = t
                .effect
                .iter()
                .map(|a| {
                    Ok(format!(
                        "set the {} to {}",
                        words(last_segment(&a.target)),
                        value(&t.id, &a.value, 0)?
                    ))
                })
                .collect::<Result<_>>()?;
            line.push_str(&format!(", then {}", es.join(" and ")));
        }
        s.push_str(&line);
        s.push('\n');
        desc(&mut s, &t.description, "    ", detail);
    }
    Ok(s)
}

fn is_connector(e: &Expr) -> Option<&'static str> {
    match e {
        Expr::Binary {
            op: BinaryOp::And, ..
        } => Some("and"),
        Expr::Binary {
            op: BinaryOp::Or, ..
        } => Some("or"),
        _ => None,
    }
}

/// A condition: and/or chains, `not (…)`, comparisons.
fn condition(element: &str, e: &Expr) -> Result<String> {
    match e {
        Expr::Binary {
            op: op @ (BinaryOp::And | BinaryOp::Or),
            lhs,
            rhs,
        } => {
            let word = if *op == BinaryOp::And { "and" } else { "or" };
            // Left operand: same connector continues the chain; the other needs ( ).
            let l = match is_connector(lhs) {
                Some(w) if w == word => condition(element, lhs)?,
                Some(_) => format!("({})", condition(element, lhs)?),
                None => clause(element, lhs)?,
            };
            let r = if is_connector(rhs).is_some() {
                format!("({})", condition(element, rhs)?)
            } else {
                clause(element, rhs)?
            };
            Ok(format!("{l} {word} {r}"))
        }
        _ => clause(element, e),
    }
}

fn clause(element: &str, e: &Expr) -> Result<String> {
    match e {
        Expr::Unary {
            op: UnaryOp::Not,
            operand,
        } => Ok(format!("not ({})", condition(element, operand)?)),
        Expr::Binary { op, lhs, rhs } => {
            let rel = match op {
                BinaryOp::Eq => "is equal to",
                BinaryOp::Ne => "is not equal to",
                BinaryOp::Gt => "is greater than",
                BinaryOp::Lt => "is less than",
                BinaryOp::Ge => "is at least",
                BinaryOp::Le => "is at most",
                _ => return err(element, "a condition must be a comparison"),
            };
            Ok(format!(
                "{} {rel} {}",
                value(element, lhs, 0)?,
                value(element, rhs, 0)?
            ))
        }
        _ => err(element, "a condition must be a comparison"),
    }
}

/// A value; `min` is the precedence the context requires
/// (0 any, 1 plus/minus, 2 times, 3 a single factor).
fn value(element: &str, e: &Expr, min: u8) -> Result<String> {
    let (text, prec) = match e {
        Expr::BoolLit { value } => (value.to_string(), 3),
        Expr::IntLit { value } if *value < 0 => (format!("negative {}", value.unsigned_abs()), 3),
        Expr::IntLit { value } => (value.to_string(), 3),
        Expr::DecimalLit { value } => match value.strip_prefix('-') {
            Some(abs) => (format!("negative {abs}"), 3),
            None => (value.clone(), 3),
        },
        Expr::StringLit { value } => (
            format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")),
            3,
        ),
        Expr::EnumLit { literal } => (last_segment(literal).to_string(), 3),
        Expr::AttrRef { attr } => (format!("the {}", words(last_segment(attr))), 3),
        Expr::ParamRef { name } => (format!("the {}", words(name)), 3),
        Expr::Unary {
            op: UnaryOp::Neg,
            operand,
        } => (format!("negative {}", value(element, operand, 3)?), 3),
        Expr::Binary {
            op: op @ (BinaryOp::Add | BinaryOp::Sub),
            lhs,
            rhs,
        } => {
            let w = if *op == BinaryOp::Add {
                "plus"
            } else {
                "minus"
            };
            (
                format!(
                    "{} {w} {}",
                    value(element, lhs, 1)?,
                    value(element, rhs, 2)?
                ),
                1,
            )
        }
        Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
        } => (
            format!(
                "{} times {}",
                value(element, lhs, 2)?,
                value(element, rhs, 3)?
            ),
            2,
        ),
        _ => return err(element, "a condition cannot be used as a value"),
    };
    Ok(if prec < min {
        format!("({text})")
    } else {
        text
    })
}

#[cfg(test)]
mod tests {
    use super::article;

    #[test]
    fn articles() {
        for (word, want) in [
            ("Order", "An"),
            ("Customer", "A"),
            ("Unary", "A"),
            ("Unit", "A"),
            ("User", "A"),
            ("Update", "An"),
            ("Umbrella", "An"),
            ("Euro", "A"),
            ("Event", "An"),
            ("OneTime", "A"),
            ("Invoice", "An"),
            ("Attribute", "An"),
        ] {
            assert_eq!(article(word, true), want, "{word}");
        }
    }
}
