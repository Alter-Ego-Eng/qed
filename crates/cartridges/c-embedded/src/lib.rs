//! The `c-embedded` cartridge: C11 for embedded targets, from the domain model
//! alone (no platform model: no database, no network, no heap).
//!
//! Written with MISRA C:2012 in mind:
//! - fixed-width integer types, chosen from the ranges of the model;
//! - every calculation in `int32_t`, which the gate proves cannot overflow
//!   (rule `R.Overflow`), and explicit casts back to the storage type, which
//!   the gate proves lossless (rule `R.EffectRange`);
//! - no dynamic memory, no recursion, no library calls;
//! - a single exit point per function and a final `else` on every chain;
//! - every operation fully parenthesised;
//! - every branch commented with the id of the model element it implements,
//!   for traceability.
//!
//! An event runs on a copy of the object (`next`): its effects read the values
//! from before the event, the rules are checked on the copy, and the object
//! changes only if they hold (transactional).

use std::collections::BTreeSet;

use qed_cartridge_api::rust::snake;
use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input, doc};
use qed_model::ir::{
    AttrKind, Attribute, BinaryOp, Class, Expr, Model, Parameter, PrimType, Range, StateMachine,
    Transition, TypeRef, UnaryOp,
};

pub struct CEmbedded;

impl Cartridge for CEmbedded {
    fn id(&self) -> &'static str {
        "c-embedded"
    }
    fn version(&self) -> &'static str {
        "0.1.0"
    }
    fn profiles(&self) -> &'static [&'static str] {
        &["embedded"]
    }
    fn generate(&self, input: &Input<'_>, out: &mut Emitter) -> Result<(), CartridgeError> {
        let g = Gen::new(input.model)?;
        out.emit(format!("{}.h", g.prefix), g.header()?)?;
        out.emit(format!("{}.c", g.prefix), g.source()?)?;
        Ok(())
    }
}

fn unsupported(element: &str, reason: impl Into<String>) -> CartridgeError {
    CartridgeError::Unsupported {
        element: element.to_string(),
        reason: reason.into(),
    }
}

const INT32_MIN: i64 = -2_147_483_648;
const INT32_MAX: i64 = 2_147_483_647;

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register",
    "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef",
    "union", "unsigned", "void", "volatile", "while", "bool", "true", "false", "NULL",
];

/// Names a generated function uses for itself: parameters must not hide them.
const LOCALS: &[&str] = &["self", "next", "status"];

fn c_ident(name: &str) -> String {
    if C_KEYWORDS.contains(&name) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn upper(name: &str) -> String {
    snake(name).to_ascii_uppercase()
}

/// A C comment block from model text (`*/` cannot end it early).
fn comment(text: &str, indent: &str) -> String {
    let mut s = format!("{indent}/**\n");
    for line in doc::lines(text) {
        let line = line.replace("*/", "*\\/");
        if line.is_empty() {
            s.push_str(&format!("{indent} *\n"));
        } else {
            s.push_str(&format!("{indent} * {line}\n"));
        }
    }
    s.push_str(&format!("{indent} */\n"));
    s
}

/// A number as the model writes it: `negative 40`.
fn words_num(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

/// An integer literal of C (`INT32_MIN` cannot be written directly).
fn int_lit(v: i64) -> (String, bool) {
    if v == INT32_MIN {
        ("(-2147483647 - 1)".to_string(), true)
    } else if v < 0 {
        (format!("-{}", v.unsigned_abs()), false)
    } else {
        (v.to_string(), true)
    }
}

/// The smallest fixed-width type that holds a range, and its own bounds.
fn storage(r: &Range) -> (&'static str, i64, i64) {
    if r.min >= 0 {
        if r.max <= 255 {
            ("uint8_t", 0, 255)
        } else if r.max <= 65_535 {
            ("uint16_t", 0, 65_535)
        } else {
            ("uint32_t", 0, 4_294_967_295)
        }
    } else if r.min >= -128 && r.max <= 127 {
        ("int8_t", -128, 127)
    } else if r.min >= -32_768 && r.max <= 32_767 {
        ("int16_t", -32_768, 32_767)
    } else {
        ("int32_t", INT32_MIN, INT32_MAX)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CTy {
    Int,
    Bool,
    /// An enumeration, by its model id.
    Enum(String),
}

/// A stored value of a class.
struct Field<'a> {
    attr: &'a Attribute,
    ident: String,
    ty: CTy,
    /// The C type.
    c_type: String,
    range: Option<&'a Range>,
}

struct EventView<'a> {
    name: String,
    function: String,
    params: &'a [Parameter],
    transitions: Vec<&'a Transition>,
}

struct ClassGen<'a> {
    class: &'a Class,
    /// `pump`: prefix of the class's type and functions.
    prefix: String,
    fields: Vec<Field<'a>>,
    machine: Option<&'a StateMachine>,
    /// The field holding the state, and the state enumeration's type.
    state_field: String,
    state_type: String,
    events: Vec<EventView<'a>>,
}

struct Gen<'a> {
    model: &'a Model,
    /// `pump`: file names and the status type.
    prefix: String,
    classes: Vec<ClassGen<'a>>,
}

impl<'a> Gen<'a> {
    fn new(model: &'a Model) -> Result<Gen<'a>, CartridgeError> {
        if let Some(a) = model.associations.first() {
            return Err(unsupported(
                &a.id,
                "associations need storage for links between objects; not supported on embedded targets yet",
            ));
        }
        let mut g = Gen {
            model,
            prefix: snake(&model.name),
            classes: Vec::new(),
        };
        for c in &model.classes {
            let cg = g.class(c)?;
            g.classes.push(cg);
        }
        g.check_unique()?;
        Ok(g)
    }

    fn enum_type(&self, id: &str) -> String {
        let e = self.model.enums.iter().find(|e| e.id == id);
        format!("{}_t", snake(e.map_or(id, |e| e.name.as_str())))
    }

    fn enum_literal(&self, id: &str) -> Option<String> {
        let e = self
            .model
            .enums
            .iter()
            .find(|e| e.literals.iter().any(|l| l.id == id))?;
        let l = e.literals.iter().find(|l| l.id == id)?;
        Some(format!("{}_{}", upper(&e.name), upper(&l.name)))
    }

    /// The type of a value (attribute or parameter) and its C type.
    fn value_type(
        &self,
        element: &str,
        what: &str,
        t: &TypeRef,
        range: Option<&Range>,
    ) -> Result<(CTy, String), CartridgeError> {
        match t {
            TypeRef::PrimTypeRef {
                prim: PrimType::Int,
            } => {
                let r = range.ok_or_else(|| {
                    unsupported(
                        element,
                        format!(
                            "{what} needs a range (`integer from ... to ...`): embedded types have a fixed width"
                        ),
                    )
                })?;
                if r.min < INT32_MIN || r.max > INT32_MAX {
                    return Err(unsupported(
                        element,
                        format!("the range of {what} does not fit 32-bit integers"),
                    ));
                }
                Ok((CTy::Int, storage(r).0.to_string()))
            }
            TypeRef::PrimTypeRef {
                prim: PrimType::Bool,
            } => Ok((CTy::Bool, "bool".to_string())),
            TypeRef::EnumTypeRef { target } => {
                Ok((CTy::Enum(target.clone()), self.enum_type(target)))
            }
            TypeRef::PrimTypeRef {
                prim: PrimType::Decimal,
            } => Err(unsupported(
                element,
                format!(
                    "{what} is a decimal: use an integer with a range, in the unit you need (for example tenths)"
                ),
            )),
            TypeRef::PrimTypeRef { prim } => Err(unsupported(
                element,
                format!("{what} has type {prim:?}, which embedded targets do not store yet"),
            )),
            TypeRef::ClassTypeRef { .. } => Err(unsupported(
                element,
                format!("{what} refers to an object: not supported on embedded targets yet"),
            )),
        }
    }

    fn class(&self, c: &'a Class) -> Result<ClassGen<'a>, CartridgeError> {
        if c.superclass.is_some() || c.r#abstract {
            return Err(unsupported(
                &c.id,
                "class hierarchies are not supported on embedded targets yet",
            ));
        }
        let prefix = snake(&c.name);
        let mut fields = Vec::new();
        for a in &c.attrs {
            let what = format!("the {}", tuml_words(&a.name));
            if a.kind != AttrKind::Value {
                return Err(unsupported(&a.id, format!("{what} is a reference")));
            }
            if (a.multiplicity.lower, a.multiplicity.upper) != (1, Some(1)) {
                return Err(unsupported(
                    &a.id,
                    format!(
                        "{what} is optional or holds several values: embedded objects hold exactly one value per attribute"
                    ),
                ));
            }
            if a.initial.is_none() {
                return Err(unsupported(
                    &a.id,
                    format!(
                        "{what} needs an initial value (`, initially ...`): embedded objects never hold undefined values"
                    ),
                ));
            }
            let (ty, c_type) = self.value_type(&a.id, &what, &a.r#type, a.range.as_ref())?;
            fields.push(Field {
                attr: a,
                ident: c_ident(&snake(&a.name)),
                ty,
                c_type,
                range: a.range.as_ref(),
            });
        }
        let machine = c.statemachine.as_ref();
        let (state_field, state_type) = match machine {
            Some(m) => (
                c_ident(&snake(&m.name)),
                format!("{prefix}_{}_t", snake(&m.name)),
            ),
            None => (String::new(), String::new()),
        };
        if machine.is_some() && fields.iter().any(|f| f.ident == state_field) {
            return Err(unsupported(
                &c.id,
                "an attribute has the name of the state machine",
            ));
        }
        let mut events: Vec<EventView<'a>> = Vec::new();
        if let Some(m) = machine {
            for t in &m.transitions {
                match events.iter_mut().find(|e| e.name == t.event.name) {
                    Some(e) if e.params != t.event.params.as_slice() => {
                        return Err(unsupported(
                            &t.id,
                            format!(
                                "the event `{}` has other parameters (or ranges) in another transition",
                                e.name
                            ),
                        ));
                    }
                    Some(e) => e.transitions.push(t),
                    None => events.push(EventView {
                        name: t.event.name.clone(),
                        function: format!("{prefix}_{}", snake(&t.event.name)),
                        params: &t.event.params,
                        transitions: vec![t],
                    }),
                }
            }
            for e in &events {
                for p in e.params {
                    let what = format!("the parameter {}", tuml_words(&p.name));
                    self.value_type(&e.transitions[0].id, &what, &p.r#type, p.range.as_ref())?;
                }
            }
        }
        Ok(ClassGen {
            class: c,
            prefix,
            fields,
            machine,
            state_field,
            state_type,
            events,
        })
    }

    /// Every global identifier is generated once.
    fn check_unique(&self) -> Result<(), CartridgeError> {
        let mut seen = BTreeSet::new();
        let mut add = |name: String, element: &str| {
            if seen.insert(name.clone()) {
                Ok(())
            } else {
                Err(unsupported(
                    element,
                    format!("the generated C name `{name}` is used twice; rename an element"),
                ))
            }
        };
        let upper_prefix = self.prefix.to_ascii_uppercase();
        add(format!("{}_status_t", self.prefix), &self.model.name)?;
        for s in STATUSES {
            add(format!("{upper_prefix}_{}", s.0), &self.model.name)?;
        }
        for e in &self.model.enums {
            add(self.enum_type(&e.id), &e.id)?;
            for l in &e.literals {
                add(self.enum_literal(&l.id).unwrap_or_default(), &l.id)?;
            }
        }
        for c in &self.classes {
            add(format!("{}_t", c.prefix), &c.class.id)?;
            add(format!("{}_init", c.prefix), &c.class.id)?;
            add(format!("{}_rules_hold", c.prefix), &c.class.id)?;
            if let Some(m) = c.machine {
                add(c.state_type.clone(), &m.id)?;
                for st in &m.states {
                    add(c.state_literal(&st.id), &st.id)?;
                }
                for e in &c.events {
                    add(e.function.clone(), &e.transitions[0].id)?;
                }
            }
        }
        Ok(())
    }

    fn header_comment(&self) -> String {
        format!(
            "/*\n * @generated by qed cartridge `c-embedded` from the model `{}`, version {}.\n * Do not edit: change the model, then run `qed gen embedded --model ...`.\n */\n",
            self.model.name, self.model.version
        )
    }

    fn status_type(&self) -> String {
        format!("{}_status_t", self.prefix)
    }

    fn status(&self, s: &str) -> String {
        format!("{}_{s}", self.prefix.to_ascii_uppercase())
    }

    fn header(&self) -> Result<String, CartridgeError> {
        let guard = format!("{}_H", self.prefix.to_ascii_uppercase());
        let mut s = self.header_comment();
        s.push_str(&format!(
            "#ifndef {guard}\n#define {guard}\n\n#include <stdbool.h>\n#include <stdint.h>\n"
        ));
        if let Some(d) = &self.model.description {
            s.push('\n');
            s.push_str(&comment(d, ""));
        }

        // Status codes
        s.push_str("\n/** The result of an operation. */\ntypedef enum {\n");
        for (name, text) in STATUSES {
            s.push_str(&format!("    {}, /**< {text} */\n", self.status(name)));
        }
        s.push_str(&format!("}} {};\n", self.status_type()));

        // Enumerations
        for e in &self.model.enums {
            s.push('\n');
            s.push_str(&comment(
                &format!(
                    "{}{}",
                    e.description.as_deref().unwrap_or(&e.name),
                    format_args!("\n\nModel element `{}`.", e.id)
                ),
                "",
            ));
            s.push_str("typedef enum {\n");
            for l in &e.literals {
                s.push_str(&format!(
                    "    {},\n",
                    self.enum_literal(&l.id).unwrap_or_default()
                ));
            }
            s.push_str(&format!("}} {};\n", self.enum_type(&e.id)));
        }

        for c in &self.classes {
            s.push_str(&self.class_header(c));
        }
        s.push_str(&format!("\n#endif /* {guard} */\n"));
        Ok(s)
    }

    fn class_header(&self, c: &ClassGen<'_>) -> String {
        let mut s = String::new();
        if let Some(m) = c.machine {
            s.push('\n');
            s.push_str(&comment(
                &format!(
                    "{}\n\nModel element `{}`.",
                    m.description
                        .clone()
                        .unwrap_or_else(|| format!("The states of {} {}.", m.name, c.class.name)),
                    m.id
                ),
                "",
            ));
            s.push_str("typedef enum {\n");
            for st in &m.states {
                s.push_str(&format!("    {},\n", c.state_literal(&st.id)));
            }
            s.push_str(&format!("}} {};\n", c.state_type));
        }
        s.push('\n');
        s.push_str(&comment(
            &format!(
                "{}\n\nModel element `{}`.",
                c.class
                    .description
                    .clone()
                    .unwrap_or_else(|| format!("A {}.", c.class.name)),
                c.class.id
            ),
            "",
        ));
        s.push_str("typedef struct {\n");
        for f in &c.fields {
            let mut text = f.attr.description.clone().unwrap_or_default();
            if let Some(r) = f.range {
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&format!(
                    "From {} to {}.",
                    words_num(r.min),
                    words_num(r.max)
                ));
            }
            if !text.is_empty() {
                s.push_str(&comment(&text, "    "));
            }
            s.push_str(&format!("    {} {};\n", f.c_type, f.ident));
        }
        if c.machine.is_some() {
            s.push_str(&format!("    {} {};\n", c.state_type, c.state_field));
        }
        s.push_str(&format!("}} {}_t;\n", c.prefix));

        let t = format!("{}_t", c.prefix);
        s.push_str(&format!(
            "\n/**\n * Set every value of a {} to its initial value{}.\n *\n * @retval {} the rules of the model hold for the initial values\n * @retval {} they do not\n * @retval {} `self` is NULL\n */\n{} {}_init({t} *self);\n",
            c.class.name,
            if c.machine.is_some() {
                ", in the initial state"
            } else {
                ""
            },
            self.status("OK"),
            self.status("RULE_BROKEN"),
            self.status("INVALID_ARGUMENT"),
            self.status_type(),
            c.prefix
        ));
        s.push_str(&format!(
            "\n/**\n * Whether the ranges and rules of the model hold for a {}.\n */\nbool {}_rules_hold(const {t} *self);\n",
            c.class.name, c.prefix
        ));
        for e in &c.events {
            s.push('\n');
            s.push_str(&self.event_doc(c.machine.unwrap(), e));
            s.push_str(&format!("{};\n", self.event_signature(c, e)));
        }
        s
    }

    fn event_doc(&self, m: &StateMachine, e: &EventView<'_>) -> String {
        let mut text = format!("The event `{}`.", tuml_words(&e.name));
        for t in &e.transitions {
            text.push_str(&format!("\n\n- `{}`", t.id));
            if let Some(d) = &t.description {
                // The description keeps its own line breaks, under the bullet.
                text.push(':');
                for line in doc::lines(d) {
                    text.push_str(&format!("\n  {line}"));
                }
            }
        }
        if !e.params.is_empty() {
            text.push('\n');
            for p in e.params {
                text.push_str(&format!("\n@param {}", self.param_ident(p)));
                if let Some(r) = &p.range {
                    text.push_str(&format!(
                        " from {} to {}",
                        words_num(r.min),
                        words_num(r.max)
                    ));
                }
            }
        }
        // Only the results this event can have.
        let mut results = vec![(
            "OK",
            "the event happened; otherwise the object is unchanged",
        )];
        if e.params.iter().any(|p| p.range.is_some()) {
            results.push(("OUT_OF_RANGE", "a parameter is outside its range"));
        }
        let sources: BTreeSet<&str> = e.transitions.iter().map(|t| t.source.as_str()).collect();
        if m.states.len() > sources.len() {
            results.push((
                "NOT_ALLOWED",
                "the current state has no transition on this event",
            ));
        }
        if refusable(e) {
            results.push(("REFUSED", "no condition holds"));
        }
        results.push(("RULE_BROKEN", "the result would break a range or a rule"));
        results.push(("INVALID_ARGUMENT", "`self` is NULL"));
        text.push('\n');
        for (name, why) in results {
            text.push_str(&format!("\n@retval {} {why}", self.status(name)));
        }
        comment(&text, "")
    }

    fn param_ident(&self, p: &Parameter) -> String {
        let name = c_ident(&snake(&p.name));
        if LOCALS.contains(&name.as_str()) {
            format!("{name}_arg")
        } else {
            name
        }
    }

    fn param_c_type(&self, p: &Parameter) -> String {
        match &p.r#type {
            TypeRef::PrimTypeRef {
                prim: PrimType::Int,
            } => "int32_t".to_string(),
            TypeRef::PrimTypeRef {
                prim: PrimType::Bool,
            } => "bool".to_string(),
            TypeRef::EnumTypeRef { target } => self.enum_type(target),
            _ => "int32_t".to_string(),
        }
    }

    fn event_signature(&self, c: &ClassGen<'_>, e: &EventView<'_>) -> String {
        let mut params = vec![format!("{}_t *self", c.prefix)];
        for p in e.params {
            params.push(format!("{} {}", self.param_c_type(p), self.param_ident(p)));
        }
        format!(
            "{} {}({})",
            self.status_type(),
            e.function,
            params.join(", ")
        )
    }

    // ---- source ------------------------------------------------------------

    fn source(&self) -> Result<String, CartridgeError> {
        let mut s = self.header_comment();
        s.push_str(&format!(
            "\n#include \"{}.h\"\n\n#include <stddef.h>\n",
            self.prefix
        ));
        for c in &self.classes {
            s.push_str(&self.rules_hold(c)?);
            s.push_str(&self.init(c)?);
            for e in &c.events {
                s.push_str(&self.event(c, e)?);
            }
        }
        Ok(s)
    }

    fn rules_hold(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let mut s = format!(
            "\nbool {}_rules_hold(const {}_t *self)\n{{\n    bool holds = false;\n    if (self != NULL) {{\n        holds = true;\n",
            c.prefix, c.prefix
        );
        for f in &c.fields {
            let Some(r) = f.range else { continue };
            let (_, lo, hi) = storage(r);
            let mut checks = Vec::new();
            if r.min > lo {
                checks.push(format!(
                    "((int32_t)self->{} >= {})",
                    f.ident,
                    int_lit(r.min).0
                ));
            }
            if r.max < hi {
                checks.push(format!(
                    "((int32_t)self->{} <= {})",
                    f.ident,
                    int_lit(r.max).0
                ));
            }
            if checks.is_empty() {
                continue;
            }
            s.push_str(&format!(
                "        /* {}: from {} to {} */\n",
                f.attr.id,
                words_num(r.min),
                words_num(r.max)
            ));
            for check in checks {
                s.push_str(&format!("        holds = holds && {check};\n"));
            }
        }
        for inv in &c.class.invariants {
            let (text, ty, _) = self.expr(c, &[], &inv.id, &inv.expr, "self->")?;
            if ty != CTy::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            s.push_str(&format!(
                "        /* {}: rule \"{}\" */\n        holds = holds && ({text});\n",
                inv.id,
                tuml_words(&inv.name)
            ));
        }
        s.push_str("    }\n    return holds;\n}\n");
        Ok(s)
    }

    fn init(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let mut s = format!(
            "\n{} {}_init({}_t *self)\n{{\n    {} status = {};\n    if (self == NULL) {{\n        status = {};\n    }} else {{\n",
            self.status_type(),
            c.prefix,
            c.prefix,
            self.status_type(),
            self.status("OK"),
            self.status("INVALID_ARGUMENT"),
        );
        for f in &c.fields {
            let e = f.attr.initial.as_ref().unwrap();
            let value = match (e, &f.ty) {
                (Expr::IntLit { value }, CTy::Int) => literal(f, *value),
                (Expr::BoolLit { value }, CTy::Bool) => value.to_string(),
                (Expr::EnumLit { literal }, CTy::Enum(_)) => {
                    self.enum_literal(literal).ok_or_else(|| {
                        unsupported(&f.attr.id, "the initial value is not a known literal")
                    })?
                }
                _ => {
                    return Err(unsupported(
                        &f.attr.id,
                        "the initial value does not match the type",
                    ));
                }
            };
            s.push_str(&format!("        self->{} = {value};\n", f.ident));
        }
        if let Some(m) = c.machine {
            s.push_str(&format!(
                "        self->{} = {};\n",
                c.state_field,
                c.state_literal(&m.initial)
            ));
        }
        s.push_str(&format!(
            "        if (!{}_rules_hold(self)) {{\n            status = {};\n        }} else {{\n            /* The initial values keep the rules. */\n        }}\n    }}\n    return status;\n}}\n",
            c.prefix,
            self.status("RULE_BROKEN")
        ));
        Ok(s)
    }

    fn event(&self, c: &ClassGen<'_>, e: &EventView<'_>) -> Result<String, CartridgeError> {
        let mut s = format!("\n{}\n{{\n", self.event_signature(c, e));
        s.push_str(&format!(
            "    {} status = {};\n",
            self.status_type(),
            self.status("NOT_ALLOWED")
        ));
        // Parameters that no condition or effect reads.
        for p in e.params {
            let used = p.range.is_some()
                || e.transitions.iter().any(|t| {
                    t.guard.as_ref().is_some_and(|g| uses_param(g, &p.name))
                        || t.effect.iter().any(|a| uses_param(&a.value, &p.name))
                });
            if !used {
                s.push_str(&format!("    (void){};\n", self.param_ident(p)));
            }
        }
        s.push_str(&format!(
            "    if (self == NULL) {{\n        status = {};\n",
            self.status("INVALID_ARGUMENT")
        ));
        let mut range_checks = Vec::new();
        for p in e.params {
            let Some(r) = &p.range else { continue };
            let name = self.param_ident(p);
            if r.min > INT32_MIN {
                range_checks.push(format!("({name} < {})", int_lit(r.min).0));
            }
            if r.max < INT32_MAX {
                range_checks.push(format!("({name} > {})", int_lit(r.max).0));
            }
        }
        if !range_checks.is_empty() {
            s.push_str(&format!(
                "    }} else if ({}) {{\n        status = {};\n",
                range_checks.join(" || "),
                self.status("OUT_OF_RANGE")
            ));
        }
        let m = c.machine.unwrap();
        s.push_str(&format!(
            "    }} else {{\n        {}_t next = *self;\n",
            c.prefix
        ));
        let mut first = true;
        let mut handled = BTreeSet::new();
        let mut guarded_only: Vec<&str> = Vec::new();
        for t in &e.transitions {
            let in_source = format!(
                "(self->{} == {})",
                c.state_field,
                c.state_literal(&t.source)
            );
            let cond = match &t.guard {
                Some(g) => {
                    let (text, ty, _) = self.expr(c, e.params, &t.id, g, "self->")?;
                    if ty != CTy::Bool {
                        return Err(unsupported(&t.id, "a condition is true or false"));
                    }
                    if !guarded_only.contains(&t.source.as_str()) {
                        guarded_only.push(&t.source);
                    }
                    format!("{in_source} && ({text})")
                }
                None => {
                    handled.insert(t.source.as_str());
                    in_source
                }
            };
            let open = format!("        {}if (", if first { "" } else { "} else " });
            if open.len() + cond.len() + 3 <= WIDTH {
                s.push_str(&format!("{open}{cond}) {{\n"));
            } else {
                // The condition of the transition on its own line.
                let (state, guard) = cond.split_once(" && ").unwrap_or((&cond, ""));
                s.push_str(&format!("{open}{state}\n            && {guard}) {{\n"));
            }
            first = false;
            s.push_str(&format!("            /* {} */\n", t.id));
            for a in &t.effect {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == a.target)
                    .ok_or_else(|| unsupported(&t.id, format!("{} is not stored", a.target)))?;
                let (text, ty, atomic) = self.expr(c, e.params, &t.id, &a.value, "self->")?;
                if ty != f.ty {
                    return Err(unsupported(
                        &t.id,
                        "the value does not have the attribute's type",
                    ));
                }
                let value = if let Expr::IntLit { value } = a.value {
                    literal(f, value)
                } else if ty == CTy::Int && !atomic {
                    // MISRA C:2012 rule 10.8: a calculation is not cast to
                    // another type directly; it is named first. The gate
                    // proved the value fits the attribute's range.
                    let local = format!("{}_value", f.ident);
                    s.push_str(&format!("            const int32_t {local} = {text};\n"));
                    format!("({}){local}", f.c_type)
                } else if ty == CTy::Int {
                    format!("({}){text}", f.c_type)
                } else {
                    text
                };
                s.push_str(&format!("            next.{} = {value};\n", f.ident));
            }
            s.push_str(&format!(
                "            next.{} = {};\n            status = {};\n",
                c.state_field,
                c.state_literal(&t.target),
                self.status("OK")
            ));
        }
        for source in guarded_only {
            if handled.contains(source) {
                continue;
            }
            s.push_str(&format!(
                "        }} else if (self->{} == {}) {{\n            /* {} in {}: no condition holds */\n            status = {};\n",
                c.state_field,
                c.state_literal(source),
                tuml_words(&e.name),
                c.state_name(source),
                self.status("REFUSED")
            ));
        }
        s.push_str(&format!(
            "        }} else {{\n            /* {}: {} is not allowed in this state */\n            status = {};\n        }}\n",
            m.id,
            tuml_words(&e.name),
            self.status("NOT_ALLOWED")
        ));
        s.push_str(&format!(
            "        if (status == {}) {{\n            if ({}_rules_hold(&next)) {{\n                *self = next;\n            }} else {{\n                status = {};\n            }}\n        }} else {{\n            /* The object is unchanged. */\n        }}\n    }}\n    return status;\n}}\n",
            self.status("OK"),
            c.prefix,
            self.status("RULE_BROKEN")
        ));
        Ok(s)
    }

    /// An expression: its text, its type, and whether it is a single operand
    /// (a name, a literal or a cast) that needs no parentheses.
    fn expr(
        &self,
        c: &ClassGen<'_>,
        params: &[Parameter],
        element: &str,
        e: &Expr,
        obj: &str,
    ) -> Result<(String, CTy, bool), CartridgeError> {
        let operand = |x: (String, CTy, bool)| {
            if x.2 { x.0 } else { format!("({})", x.0) }
        };
        Ok(match e {
            Expr::IntLit { value } => {
                let (t, atomic) = int_lit(*value);
                (t, CTy::Int, atomic)
            }
            Expr::BoolLit { value } => (value.to_string(), CTy::Bool, true),
            Expr::EnumLit { literal } => {
                let l = self
                    .enum_literal(literal)
                    .ok_or_else(|| unsupported(element, format!("unknown value {literal}")))?;
                let owner = literal.rsplit_once('.').map_or("", |x| x.0).to_string();
                (l, CTy::Enum(owner), true)
            }
            Expr::AttrRef { attr } => {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == *attr)
                    .ok_or_else(|| unsupported(element, format!("{attr} is not stored")))?;
                match f.ty {
                    CTy::Int => (format!("(int32_t){obj}{}", f.ident), CTy::Int, true),
                    _ => (format!("{obj}{}", f.ident), f.ty.clone(), true),
                }
            }
            Expr::ParamRef { name } => {
                let p = params
                    .iter()
                    .find(|p| p.name == *name)
                    .ok_or_else(|| unsupported(element, format!("unknown parameter {name}")))?;
                let ty = match &p.r#type {
                    TypeRef::PrimTypeRef {
                        prim: PrimType::Int,
                    } => CTy::Int,
                    TypeRef::PrimTypeRef {
                        prim: PrimType::Bool,
                    } => CTy::Bool,
                    TypeRef::EnumTypeRef { target } => CTy::Enum(target.clone()),
                    _ => return Err(unsupported(element, "unsupported parameter type")),
                };
                (self.param_ident(p), ty, true)
            }
            Expr::Unary { op, operand: x } => {
                let inner = self.expr(c, params, element, x, obj)?;
                let ty = inner.1.clone();
                match op {
                    UnaryOp::Not => (format!("!{}", operand(inner)), CTy::Bool, false),
                    UnaryOp::Neg => (format!("-{}", operand(inner)), ty, false),
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let l = self.expr(c, params, element, lhs, obj)?;
                let r = self.expr(c, params, element, rhs, obj)?;
                let (sym, ty) = match op {
                    BinaryOp::Add => ("+", CTy::Int),
                    BinaryOp::Sub => ("-", CTy::Int),
                    BinaryOp::Mul => ("*", CTy::Int),
                    BinaryOp::Eq => ("==", CTy::Bool),
                    BinaryOp::Ne => ("!=", CTy::Bool),
                    BinaryOp::Lt => ("<", CTy::Bool),
                    BinaryOp::Le => ("<=", CTy::Bool),
                    BinaryOp::Gt => (">", CTy::Bool),
                    BinaryOp::Ge => (">=", CTy::Bool),
                    BinaryOp::And => ("&&", CTy::Bool),
                    BinaryOp::Or => ("||", CTy::Bool),
                };
                (format!("{} {sym} {}", operand(l), operand(r)), ty, false)
            }
            Expr::DecimalLit { .. } => {
                return Err(unsupported(
                    element,
                    "decimals are not supported on embedded targets",
                ));
            }
            Expr::StringLit { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on embedded targets",
                ));
            }
        })
    }
}

/// The source states of an event whose transitions all have conditions.
fn refusable(e: &EventView<'_>) -> bool {
    e.transitions.iter().any(|t| {
        t.guard.is_some()
            && !e
                .transitions
                .iter()
                .any(|u| u.source == t.source && u.guard.is_none())
    })
}

/// An integer literal stored in a field (`0U` for unsigned types).
fn literal(f: &Field<'_>, value: i64) -> String {
    if f.c_type.starts_with('u') {
        format!("{value}U")
    } else {
        int_lit(value).0
    }
}

/// Longest line of generated C.
const WIDTH: usize = 100;

impl ClassGen<'_> {
    fn state_name<'s>(&'s self, id: &'s str) -> &'s str {
        self.machine
            .and_then(|m| m.states.iter().find(|st| st.id == id))
            .map_or(id, |st| st.name.as_str())
    }

    fn state_literal(&self, id: &str) -> String {
        let m = self.machine.unwrap();
        let name = m
            .states
            .iter()
            .find(|st| st.id == id)
            .map_or(id, |st| st.name.as_str());
        format!(
            "{}_{}_{}",
            self.prefix.to_ascii_uppercase(),
            upper(&m.name),
            upper(name)
        )
    }
}

/// The status codes of every operation, with their documentation.
const STATUSES: [(&str, &str); 6] = [
    ("OK", "The operation happened."),
    ("INVALID_ARGUMENT", "A pointer argument is NULL."),
    ("OUT_OF_RANGE", "A parameter is outside its range."),
    (
        "NOT_ALLOWED",
        "The event has no transition from the current state.",
    ),
    (
        "REFUSED",
        "The condition of every transition does not hold.",
    ),
    (
        "RULE_BROKEN",
        "The result would break a range or a rule of the model.",
    ),
];

fn uses_param(e: &Expr, name: &str) -> bool {
    match e {
        Expr::ParamRef { name: n } => n == name,
        Expr::Unary { operand, .. } => uses_param(operand, name),
        Expr::Binary { lhs, rhs, .. } => uses_param(lhs, name) || uses_param(rhs, name),
        _ => false,
    }
}

/// IR name back to model words: `alarmCount` becomes `alarm count`.
fn tuml_words(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_uppercase() {
            s.push(' ');
            s.extend(c.to_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}
