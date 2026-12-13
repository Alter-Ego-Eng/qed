//! Canonical printer: the one `.tuml` spelling of an IR model.
//! Order: header, enumerations, then each class followed by its rules and its
//! state machine, then associations. Parentheses only where precedence needs them.

use std::fmt;

use super::names::{last_segment, words};
use crate::ir::{
    AssociationEnd, AttrKind, Attribute, BinaryOp, Case, Class, CodeKind, Expr, Invariant, ListOp,
    Model, Multiplicity, Operation, Parameter, PrimType, Query, Range, Requirement, State,
    StateMachine, Transition, TypeRef, UnaryOp,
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
pub fn summary(text: &str) -> String {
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

/// `Model NAME, version N[, uses A, B and C and the libraries X and Y].`
pub fn header(model: &Model) -> String {
    fn list(items: &[String]) -> String {
        match items {
            [] => String::new(),
            [one] => one.clone(),
            [init @ .., last] => format!("{} and {last}", init.join(", ")),
        }
    }
    let mut s = format!("Model {}, version {}", model.name, model.version);
    if !model.uses.is_empty() || !model.libraries.is_empty() {
        s.push_str(", uses ");
        // `uses A, B and the library X`: one "and", before the libraries.
        if model.libraries.is_empty() {
            s.push_str(&list(&model.uses));
        } else {
            s.push_str(&model.uses.join(", "));
        }
        if !model.libraries.is_empty() {
            if !model.uses.is_empty() {
                s.push_str(" and ");
            }
            s.push_str(if model.libraries.len() == 1 {
                "the library "
            } else {
                "the libraries "
            });
            s.push_str(&list(&model.libraries));
        }
    }
    s.push('.');
    s
}

/// `A Basket is defined in code.`, `Operation place order is defined in
/// code.`, or the symbol in quotes when it is not a valid name.
pub fn code_line(d: &crate::ir::CodeElement) -> String {
    use super::resolve::code_words;
    match d.kind {
        crate::ir::CodeKind::Type => {
            let plain = d.code.starts_with(|c: char| c.is_ascii_uppercase())
                && d.code.chars().all(|c| c.is_ascii_alphanumeric());
            let name = if plain {
                d.code.clone()
            } else {
                format!("\"{}\"", d.code)
            };
            let first = d
                .code
                .trim_start_matches(|c: char| !c.is_ascii_alphabetic());
            let place = d.model.as_deref().unwrap_or("code");
            format!("{} {name} is defined in {place}.", article(first, true))
        }
        crate::ir::CodeKind::Operation => match code_words(&d.code) {
            Some(w) => format!("Operation {} is defined in code.", w.join(" ")),
            None => format!("Operation \"{}\" is defined in code.", d.code),
        },
    }
}

pub fn print_with(model: &Model, detail: Detail) -> Result<String> {
    let mut head = format!("{}\n", header(model));
    desc(&mut head, &model.description, "", detail);
    let mut blocks: Vec<String> = vec![head];
    for d in &model.declared {
        let mut s = format!("{}\n", code_line(d));
        desc(&mut s, &d.description, "", detail);
        blocks.push(s);
    }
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
    for o in &model.operations {
        // People and LLMs read a library operation by its contract: its
        // body, proved to meet it, only at the full level.
        let mut s = if detail == Detail::Full && !o.cases.is_empty() {
            format!("{}\n", operation_head(o, ":"))
        } else {
            format!("{}\n", operation_line(o))
        };
        desc(&mut s, &o.description, "", detail);
        if detail == Detail::Full {
            for c in &o.cases {
                s.push_str(&format!("  - {}\n", case_text(&o.id, c)?));
            }
        }
        blocks.push(s);
    }
    for c in &model.classes {
        blocks.push(class(c, detail)?);
        for d in &c.derived {
            let mut s = format!("{}\n", derived_line(c, d)?);
            desc(&mut s, &d.description, "", detail);
            blocks.push(s);
        }
        for inv in &c.invariants {
            let mut s = format!(
                "{}\n  {}.\n",
                rule_head(c, inv),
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
            s.push_str(&format!("  - {}\n", end_line(end)?));
            desc(&mut s, &end.description, "    ", detail);
        }
        blocks.push(s);
    }
    for q in &model.queries {
        let mut s = format!("{}\n", query_text(q)?);
        desc(&mut s, &q.description, "", detail);
        blocks.push(s);
    }
    for r in &model.requirements {
        let mut s = format!("{}\n", requirement_head(r));
        desc(&mut s, &r.description, "", detail);
        for id in &r.satisfied_by {
            s.push_str(&format!("  - {}\n", trace_item(model, r, id)?));
        }
        blocks.push(s);
    }
    Ok(blocks.join("\n"))
}

/// `Requirement "NAME" [for a CLASS][, refining "P" and "Q"]` then `:` when
/// elements meet it, `.` when none does yet.
pub fn requirement_head(r: &Requirement) -> String {
    let mut s = format!("Requirement \"{}\"", r.name);
    if let Some(c) = &r.context {
        s.push_str(&format!(" for {} {c}", article(c, false)));
    }
    if !r.refines.is_empty() {
        let names: Vec<String> = r
            .refines
            .iter()
            .map(|p| format!("\"{}\"", p.strip_prefix("requirement.").unwrap_or(p)))
            .collect();
        s.push_str(&format!(", refining {}", names.join(" and ")));
    }
    s.push(if r.satisfied_by.is_empty() { '.' } else { ':' });
    s
}

/// An element that meets a requirement, as the requirement names it.
pub fn trace_item(model: &Model, r: &Requirement, id: &str) -> Result<String> {
    if model.classes.iter().any(|c| c.id == id)
        || model.enums.iter().any(|e| e.id == id)
        || model.associations.iter().any(|a| a.id == id)
    {
        return Ok(id.to_string());
    }
    if let Some(o) = model.operations.iter().find(|o| o.id == id) {
        return Ok(format!("operation {}", words(&o.name)));
    }
    if let Some(d) = model
        .declared
        .iter()
        .find(|d| d.id == id && d.kind == CodeKind::Operation)
    {
        return Ok(format!("operation {}", words(&d.name)));
    }
    if let Some(q) = model.queries.iter().find(|q| q.id == id) {
        return Ok(format!("query {}", words(&q.name)));
    }
    if let Some(c) = r
        .context
        .as_ref()
        .and_then(|n| model.classes.iter().find(|c| &c.name == n))
    {
        if let Some(i) = c.invariants.iter().find(|i| i.id == id) {
            return Ok(format!("Rule \"{}\"", words(&i.name)));
        }
        if let Some(sm) = &c.statemachine {
            if sm.id == id {
                return Ok(format!("State machine {}", sm.name));
            }
            if let Some(st) = sm.states.iter().find(|x| x.id == id) {
                return Ok(format!("state {}", st.name));
            }
            if let Some(t) = sm.transitions.iter().find(|t| t.id == id) {
                return Ok(format!(
                    "on {}, {} becomes {}",
                    words(&t.event.name),
                    last_segment(&t.source),
                    last_segment(&t.target)
                ));
            }
        }
        // Inherited attributes are named from the class too.
        let mut cur = Some(c);
        while let Some(k) = cur {
            if let Some(a) = k.attrs.iter().find(|a| a.id == id) {
                return Ok(format!("the {}", words(&a.name)));
            }
            cur = k
                .superclass
                .as_ref()
                .and_then(|s| model.classes.iter().find(|x| &x.name == s));
        }
    }
    err(
        &r.id,
        format!("\"{id}\" is not an element this requirement can name"),
    )
}

/// A query as written: its head, then its result on the next line.
pub fn query_text(q: &Query) -> Result<String> {
    let mut s = format!("Query {}", words(&q.name));
    if let Some(c) = &q.context {
        s.push_str(&format!(" for {} {c}", article(c, false)));
    }
    if !q.params.is_empty() {
        let ps: Vec<String> = q
            .params
            .iter()
            .map(|p| format!("{} ({})", words(&p.name), param_type(p)))
            .collect();
        s.push_str(&format!(" with {}", ps.join(" and ")));
    }
    s.push_str(":\n  ");
    if let Some(p) = &q.projection {
        let distinct = if q.distinct { "distinct " } else { "" };
        s.push_str(&format!("the {distinct}{} of ", words(last_segment(p))));
    }
    match (&q.selects, &q.element, &q.list) {
        (Some(c), _, _) => s.push_str(&format!("each {c}")),
        (None, Some(e), Some(l)) => {
            s.push_str(&format!(
                "each {} of the {}",
                words(e),
                words(last_segment(l))
            ));
        }
        _ => return err(&q.id, "a query selects a class or the elements of a list"),
    }
    if let Some(c) = &q.condition {
        s.push_str(&format!(" such that {}", condition(&q.id, c)?));
    }
    s.push('.');
    Ok(s)
}

fn class(c: &Class, detail: Detail) -> Result<String> {
    let mut s = class_head(c)?;
    s.push('\n');
    desc(&mut s, &c.description, "", detail);
    for a in &c.attrs {
        s.push_str(&format!("  - {}\n", attribute_line(a)?));
        desc(&mut s, &a.description, "    ", detail);
    }
    Ok(s)
}

/// The head line of a class, e.g. `An Order has:` or `An Expr is abstract.`
fn class_head(c: &Class) -> Result<String> {
    let mut s = format!("{} {} ", article(&c.name, true), c.name);
    match (&c.superclass, c.r#abstract) {
        (None, false) => {
            s.push_str(if c.attrs.is_empty() {
                "has no attributes."
            } else {
                "has:"
            });
        }
        (None, true) => s.push_str("is abstract"),
        (Some(sup), false) => s.push_str(&format!("is {} kind of {sup}", article("kind", false))),
        (Some(sup), true) => s.push_str(&format!("is an abstract kind of {sup}")),
    }
    if c.superclass.is_some() || c.r#abstract {
        s.push_str(if c.attrs.is_empty() { "." } else { " and has:" });
    }
    Ok(s)
}

/// `The excess of a Pump is the delivered minus 100.`
fn derived_line(c: &Class, d: &crate::ir::Derived) -> Result<String> {
    Ok(format!(
        "The {} of {} {} is {}.",
        words(&d.name),
        article(&c.name, false),
        c.name,
        value(&d.id, &d.value, 0)?
    ))
}

fn rule_head(c: &Class, inv: &Invariant) -> String {
    format!(
        "Rule \"{}\" for {} {}:",
        words(&inv.name),
        article(&c.name, false),
        c.name
    )
}

/// A rule's condition as the language spells it.
pub fn rule_condition(inv: &Invariant) -> Result<String> {
    condition(&inv.id, &inv.expr)
}

/// An attribute line without its dash, e.g. `item count: integer`.
fn attribute_line(a: &Attribute) -> Result<String> {
    let mut s = format!("{}: {}", words(&a.name), attr_type(a)?);
    if let Some(v) = &a.initial {
        s.push_str(&format!(", initially {}", value(&a.id, v, 0)?));
    }
    Ok(s)
}

/// ` from 0 to 1200`, ` from negative 40 to 125`.
fn range_text(r: &Option<Range>) -> String {
    let bound = |v: i64| {
        if v < 0 {
            format!("negative {}", v.unsigned_abs())
        } else {
            v.to_string()
        }
    };
    match r {
        Some(r) => format!(" from {} to {}", bound(r.min), bound(r.max)),
        None => String::new(),
    }
}

fn mult(element: &str, m: &Multiplicity) -> Result<String> {
    Ok(match (m.lower, m.upper) {
        (1, Some(1)) => String::new(),
        (0, Some(1)) => "optional ".into(),
        (0, None) => "list of ".into(),
        (0, Some(n)) if n >= 2 => format!("list of at most {n} "),
        (1, None) => "one or more ".into(),
        _ => {
            return err(
                element,
                "only exactly one, optional, list of, list of at most N (2 or more), and one or more can be written",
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
        AttrKind::Ref if a.multiplicity.upper != Some(1) => "references to ",
        AttrKind::Ref => "reference to ",
    };
    Ok(format!(
        "{m}{reference}{}{}{}",
        type_name(&a.r#type),
        length_text(a.length),
        range_text(&a.range)
    ))
}

/// ` of at most 80 characters`, after `text`.
fn length_text(length: Option<i64>) -> String {
    length
        .map(|n| format!(" of at most {n} characters"))
        .unwrap_or_default()
}

fn statemachine_head(c: &Class, sm: &StateMachine) -> String {
    format!(
        "State machine {} for {} {}:",
        sm.name,
        article(&c.name, false),
        c.name
    )
}

/// A state with its markers, e.g. `Draft (initial)`.
fn state_line(sm: &StateMachine, st: &State) -> String {
    let initial = st.id == sm.initial;
    let marker = match (initial, st.r#final) {
        (true, true) => " (initial and final)",
        (true, false) => " (initial)",
        (false, true) => " (final)",
        (false, false) => "",
    };
    format!("{}{marker}", st.name)
}

/// The event with its parameters, e.g. `pay with amount (decimal)`.
/// A parameter's type: `list of at most 8 integer from 0 to 1000`.
fn param_type(p: &Parameter) -> String {
    format!(
        "{}{}{}{}",
        p.capacity
            .map_or(String::new(), |n| format!("list of at most {n} ")),
        type_name(&p.r#type),
        length_text(p.length),
        range_text(&p.range)
    )
}

/// `Operation median with values (…) gives integer from 0 to 4095 or refuses.`:
/// the contract.
pub fn operation_line(o: &Operation) -> String {
    operation_head(o, ".")
}

/// An operation and its body, as one text: what a review compares.
pub fn operation_text(o: &Operation) -> Result<String> {
    if o.cases.is_empty() {
        return Ok(operation_line(o));
    }
    let mut s = operation_head(o, ":");
    for c in &o.cases {
        s.push_str(&format!("\n  - {}", case_text(&o.id, c)?));
    }
    Ok(s)
}

/// `0 if the value is less than 0`, `refuses otherwise`.
fn case_text(element: &str, c: &Case) -> Result<String> {
    let result = match &c.result {
        Some(v) => value(element, v, 0)?,
        None => "refuses".to_string(),
    };
    Ok(match &c.condition {
        Some(g) => format!("{result} if {}", condition(element, g)?),
        None => format!("{result} otherwise"),
    })
}

fn operation_head(o: &Operation, end: &str) -> String {
    let mut s = format!("Operation {}", words(&o.name));
    if !o.params.is_empty() {
        let ps: Vec<String> = o
            .params
            .iter()
            .map(|p| format!("{} ({})", words(&p.name), param_type(p)))
            .collect();
        s.push_str(&format!(" with {}", ps.join(" and ")));
    }
    s.push_str(&format!(" gives {}", param_type(&o.result)));
    if o.refuses {
        s.push_str(" or refuses");
    }
    s.push_str(end);
    s
}

fn event_text(t: &Transition) -> String {
    if let Some(ms) = t.after {
        return format!("after {}", super::names::duration_words(ms));
    }
    let mut s = words(&t.event.name);
    if !t.event.params.is_empty() {
        let ps: Vec<String> = t
            .event
            .params
            .iter()
            .map(|p| format!("{} ({})", words(&p.name), param_type(p)))
            .collect();
        s.push_str(&format!(" with {}", ps.join(" and ")));
    }
    s
}

/// The guard and effects of a transition: ` if …` and `, then …`.
fn guard_and_effects(t: &Transition) -> Result<String> {
    let mut s = String::new();
    if let Some(g) = &t.guard {
        s.push_str(&format!(" if {}", condition(&t.id, g)?));
    }
    let mut es: Vec<String> = t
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
    for c in &t.calls {
        let mut call = format!(
            "set the {} to the result of {}",
            words(last_segment(&c.target)),
            words(&c.operation)
        );
        if !c.args.is_empty() {
            let args: Vec<String> = c
                .args
                .iter()
                .map(|a| value(&t.id, a, 0))
                .collect::<Result<_>>()?;
            call.push_str(&format!(" with ({})", args.join(", ")));
        }
        if c.refuse {
            call.push_str(" or refuse");
        }
        es.push(call);
    }
    for u in &t.updates {
        let list = words(last_segment(&u.target));
        es.push(match (&u.op, &u.value) {
            (ListOp::Append, Some(v)) => format!("add {} to the {list}", value(&t.id, v, 0)?),
            (ListOp::Clear, None) => format!("clear the {list}"),
            _ => return err(&t.id, "add takes a value, clear does not"),
        });
    }
    if !es.is_empty() {
        s.push_str(&format!(", then {}", es.join(" and ")));
    }
    if let Some(a) = &t.afterwards {
        s.push_str(&format!(", afterwards {}", condition(&t.id, a)?));
    }
    Ok(s)
}

/// A transition line without its dash, e.g. `on place, Draft becomes Placed`.
fn transition_line(t: &Transition) -> Result<String> {
    let on = if t.after.is_some() { "" } else { "on " };
    Ok(format!(
        "{on}{}, {} becomes {}{}",
        event_text(t),
        last_segment(&t.source),
        last_segment(&t.target),
        guard_and_effects(t)?
    ))
}

/// A transition as a diagram label: the event, guard and effects without the
/// states, e.g. `place if the item count is greater than 0`.
/// The `if` condition of a transition, in controlled natural language.
pub fn guard_condition(t: &Transition) -> Result<Option<String>> {
    t.guard.as_ref().map(|g| condition(&t.id, g)).transpose()
}

pub fn transition_label(t: &Transition) -> Result<String> {
    Ok(format!("{}{}", event_text(t), guard_and_effects(t)?))
}

/// The type of an attribute as the language spells it, e.g. `list of Order`.
pub fn attribute_type(a: &Attribute) -> Result<String> {
    attr_type(a)
}

/// The multiplicity of an association end as the language spells it.
pub fn end_line(e: &AssociationEnd) -> Result<String> {
    Ok(format!(
        "{}: {}{}",
        words(&e.name),
        mult(&e.id, &e.multiplicity)?,
        e.participant
    ))
}

fn statemachine(c: &Class, sm: &StateMachine, detail: Detail) -> Result<String> {
    let mut s = statemachine_head(c, sm);
    s.push('\n');
    desc(&mut s, &sm.description, "", detail);
    let states: Vec<String> = sm.states.iter().map(|st| state_line(sm, st)).collect();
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
        s.push_str(&format!("  - {}\n", transition_line(t)?));
        desc(&mut s, &t.description, "    ", detail);
    }
    Ok(s)
}

/// A condition that runs to the end of its sentence: inside `and` or `or`,
/// it needs parentheses.
fn is_quantifier(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Exists { .. } | Expr::ForAll { .. } | Expr::ElementsOf { .. }
    )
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
                None if is_quantifier(lhs) => format!("({})", clause(element, lhs)?),
                None => clause(element, lhs)?,
            };
            let r = if is_connector(rhs).is_some() || is_quantifier(rhs) {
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
        Expr::Reachable {
            value: v,
            origin,
            edges,
            source,
            target,
        } => Ok(format!(
            "{} is reachable from {} through the {} from the {} to the {}",
            value(element, v, 0)?,
            value(element, origin, 0)?,
            words(last_segment(edges)),
            words(last_segment(source)),
            words(last_segment(target))
        )),
        Expr::TextTest { text, shape } => Ok(format!(
            "{} {}",
            value(element, text, 0)?,
            match shape {
                crate::ir::TextShape::CapitalFirst => "starts with a capital letter",
                crate::ir::TextShape::LowercaseFirst => "starts with a lowercase letter",
                crate::ir::TextShape::LettersAndDigits => "has only letters and digits",
            }
        )),
        Expr::Presence { value: v, present } => Ok(format!(
            "{} is {}",
            value(element, v, 0)?,
            if *present { "present" } else { "absent" }
        )),
        Expr::Contains { text, part } => Ok(format!(
            "{} contains {}",
            value(element, text, 0)?,
            value(element, part, 0)?
        )),
        Expr::Exists { var, list, body } => {
            let v = words(var);
            Ok(format!(
                "there is {} {v} of the {} such that {}",
                article(&v, false),
                words(last_segment(list)),
                condition(element, body)?
            ))
        }
        Expr::ElementsOf {
            all,
            var,
            object,
            list,
            body,
        } => {
            let v = words(var);
            let list = words(last_segment(list));
            let object = value(element, object, 3)?;
            let body = condition(element, body)?;
            Ok(if *all {
                format!("for each {v} of the {list} of {object}, {body}")
            } else {
                format!(
                    "there is {} {v} of the {list} of {object} such that {body}",
                    article(&v, false)
                )
            })
        }
        Expr::Distinct {
            var,
            list,
            filter,
            same,
            ..
        } => {
            // `same` is `K1 of var = K1 of other and …`: each key is the
            // chain of attributes read from the first element.
            fn keys<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) -> bool {
                match e {
                    Expr::Binary {
                        op: BinaryOp::And,
                        lhs,
                        rhs,
                    } => keys(lhs, out) && keys(rhs, out),
                    Expr::Binary {
                        op: BinaryOp::Eq,
                        lhs,
                        ..
                    } => {
                        out.push(lhs);
                        true
                    }
                    _ => false,
                }
            }
            fn path(e: &Expr, var: &str) -> Option<Vec<String>> {
                match e {
                    Expr::Member { object, attr } => {
                        let mut p = vec![words(last_segment(attr))];
                        if !matches!(object.as_ref(), Expr::ParamRef { name } if name == var) {
                            p.extend(path(object, var)?);
                        }
                        Some(p)
                    }
                    _ => None,
                }
            }
            let mut found = Vec::new();
            let mut parts = Vec::new();
            if keys(same, &mut found) {
                for k in found {
                    match path(k, var) {
                        Some(p) => parts.push(format!("the same {}", p.join(" of the "))),
                        None => {
                            return err(
                                element,
                                "a key of \"no two\" must be read from the element",
                            );
                        }
                    }
                }
            } else {
                return err(element, "\"no two\" compares keys with \"is equal to\"");
            }
            let filter = match filter.as_ref() {
                Expr::BoolLit { value: true } => String::new(),
                f => format!(" such that {}", condition(element, f)?),
            };
            Ok(format!(
                "no two {}{filter} have {}",
                words(last_segment(list)),
                parts.join(" and ")
            ))
        }
        Expr::ForAll { var, list, body } => Ok(format!(
            "for each {} of the {}, {}",
            words(var),
            words(last_segment(list)),
            condition(element, body)?
        )),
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

/// A condition as the language writes it: `the remaining is at most 100`.
pub fn condition_text(e: &Expr) -> Result<String> {
    condition("", e)
}

/// A value as the language writes it: `the delivered plus the remaining`.
pub fn value_text(e: &Expr) -> Result<String> {
    value("", e, 0)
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
        Expr::DerivedRef { derived } => (format!("the {}", words(last_segment(derived))), 3),
        Expr::ParamRef { name } => (format!("the {}", words(name)), 3),
        Expr::Before { attr } => (
            format!("the {} before the event", words(last_segment(attr))),
            3,
        ),
        Expr::Count { list } => (
            format!("the number of the {}", words(last_segment(list))),
            3,
        ),
        Expr::Sum { list } => (format!("the sum of the {}", words(last_segment(list))), 3),
        Expr::Member { object, attr } => (
            format!(
                "the {} of {}",
                words(last_segment(attr)),
                value(element, object, 3)?
            ),
            3,
        ),
        Expr::Extreme { list, extremum, .. } => (
            format!(
                "the {} of the {}",
                match extremum {
                    crate::ir::Extremum::Largest => "largest",
                    crate::ir::Extremum::Smallest => "smallest",
                },
                words(last_segment(list))
            ),
            3,
        ),
        Expr::Length { text } => (format!("the length of {}", value(element, text, 3)?), 3),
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
        Expr::Choice { .. } => {
            // A chain of cases: `(A if C, B if D, otherwise E)`.
            let mut parts = Vec::new();
            let mut e = e;
            while let Expr::Choice {
                condition: c,
                chosen,
                other,
            } = e
            {
                parts.push(format!(
                    "{} if {}",
                    value(element, chosen, 0)?,
                    condition(element, c)?
                ));
                e = other;
            }
            parts.push(format!("otherwise {}", value(element, e, 0)?));
            (format!("({})", parts.join(", ")), 3)
        }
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

/// What kind of model element an [`Element`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElementKind {
    Model,
    Enum,
    Literal,
    Class,
    Attribute,
    /// A derived value: `The excess of a Pump is …`.
    Derived,
    Rule,
    StateMachine,
    State,
    Transition,
    Association,
    End,
    Operation,
    Query,
    Requirement,
    /// An element defined in code, known at the structure level.
    Code,
}

impl ElementKind {
    /// The element kind in plain words, e.g. `state machine`.
    pub fn words(self) -> &'static str {
        match self {
            ElementKind::Model => "model",
            ElementKind::Enum => "enumeration",
            ElementKind::Literal => "value",
            ElementKind::Class => "class",
            ElementKind::Attribute => "attribute",
            ElementKind::Derived => "derived value",
            ElementKind::Rule => "rule",
            ElementKind::StateMachine => "state machine",
            ElementKind::State => "state",
            ElementKind::Transition => "transition",
            ElementKind::Association => "association",
            ElementKind::End => "association end",
            ElementKind::Operation => "operation",
            ElementKind::Query => "query",
            ElementKind::Requirement => "requirement",
            ElementKind::Code => "element defined in code",
        }
    }
}

/// One model element as the language spells it, without its children: the
/// unit of review diffs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The IR identifier, e.g. `Order.total`.
    pub id: String,
    /// The top-level declaration it belongs to (a class, enumeration or
    /// association name); empty for the model itself.
    pub owner: String,
    pub kind: ElementKind,
    /// The canonical line, e.g. `total: decimal` (one line).
    pub text: String,
    pub description: Option<String>,
}

/// Every element of a model, in canonical order.
pub fn elements(model: &Model) -> Result<Vec<Element>> {
    let mut out = Vec::new();
    let mut push = |id: &str, owner: &str, kind, text: String, d: &Option<String>| {
        out.push(Element {
            id: id.to_string(),
            owner: owner.to_string(),
            kind,
            text,
            description: d.clone(),
        });
    };
    push(
        &model.name,
        "",
        ElementKind::Model,
        header(model),
        &model.description,
    );
    for d in &model.declared {
        push(&d.id, "", ElementKind::Code, code_line(d), &d.description);
    }
    for e in &model.enums {
        push(
            &e.id,
            &e.name,
            ElementKind::Enum,
            format!("{} {} is one of:", article(&e.name, true), e.name),
            &e.description,
        );
        for l in &e.literals {
            push(
                &l.id,
                &e.name,
                ElementKind::Literal,
                l.name.clone(),
                &l.description,
            );
        }
    }
    for o in &model.operations {
        push(
            &o.id,
            &o.id,
            ElementKind::Operation,
            operation_text(o)?,
            &o.description,
        );
    }
    for c in &model.classes {
        push(
            &c.id,
            &c.name,
            ElementKind::Class,
            class_head(c)?,
            &c.description,
        );
        for a in &c.attrs {
            push(
                &a.id,
                &c.name,
                ElementKind::Attribute,
                attribute_line(a)?,
                &a.description,
            );
        }
        for d in &c.derived {
            push(
                &d.id,
                &c.name,
                ElementKind::Derived,
                derived_line(c, d)?,
                &d.description,
            );
        }
        for inv in &c.invariants {
            let text = format!("{} {}.", rule_head(c, inv), rule_condition(inv)?);
            push(&inv.id, &c.name, ElementKind::Rule, text, &inv.description);
        }
        if let Some(sm) = &c.statemachine {
            push(
                &sm.id,
                &c.name,
                ElementKind::StateMachine,
                statemachine_head(c, sm),
                &sm.description,
            );
            for st in &sm.states {
                push(
                    &st.id,
                    &c.name,
                    ElementKind::State,
                    state_line(sm, st),
                    &st.description,
                );
            }
            for t in &sm.transitions {
                push(
                    &t.id,
                    &c.name,
                    ElementKind::Transition,
                    transition_line(t)?,
                    &t.description,
                );
            }
        }
    }
    for a in &model.associations {
        push(
            &a.id,
            &a.name,
            ElementKind::Association,
            format!("Association {}:", a.name),
            &a.description,
        );
        for e in &a.ends {
            push(
                &e.id,
                &a.name,
                ElementKind::End,
                end_line(e)?,
                &e.description,
            );
        }
    }
    for q in &model.queries {
        push(
            &q.id,
            &q.id,
            ElementKind::Query,
            query_text(q)?,
            &q.description,
        );
    }
    for r in &model.requirements {
        push(
            &r.id,
            &r.id,
            ElementKind::Requirement,
            requirement_text(model, r)?,
            &r.description,
        );
    }
    Ok(out)
}

/// A requirement as written, without its description: its head, then the
/// elements that meet it, one per line.
pub fn requirement_text(model: &Model, r: &Requirement) -> Result<String> {
    let mut s = requirement_head(r);
    for id in &r.satisfied_by {
        s.push_str(&format!("\n  - {}", trace_item(model, r, id)?));
    }
    Ok(s)
}
