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
//!
//! A list (`list of at most N`) is an array of N elements and a count. Sums
//! and quantifiers (`there is`, `for each`) are static functions with one
//! bounded loop each; adding checks the room the gate proved (`R.ListFull`)
//! before writing, so no write can leave the array.
//!
//! The code carries ACSL contracts, for Frama-C's WP to prove on the C
//! itself, independently of the gate (`scripts/check-frama-c.sh`):
//! - a predicate `PREFIX_valid` per class: the ranges and the rules that are
//!   plain arithmetic (a rule that calls a sum or a quantifier is left out,
//!   and said so);
//! - `PREFIX_rules_hold` returns true only for a valid object, and for every
//!   valid one when the predicate states every rule;
//! - every event keeps a valid object valid, leaves it unchanged when it
//!   does not succeed and, when the predicate states every rule and no
//!   integrator's function is called, never fails its own rule check: the
//!   gate's proof, done again on the generated C;
//! - loop invariants, assigns clauses and variants for every loop, so with
//!   `-wp-rte` no overflow, no out-of-bounds access and no unsigned wrap is
//!   left unproved.

use std::cell::RefCell;
use std::collections::BTreeSet;

use qed_cartridge_api::bounded::Range;
use qed_cartridge_api::bounded::{
    self, INT32_MAX, INT32_MIN, Kind, unsupported, uses_param, words as tuml_words, words_num,
};
use qed_cartridge_api::procedure::{
    self, Fold, Invocation, Machine, Operator, Procedure, Value, lower,
};
use qed_cartridge_api::rewrite;
use qed_cartridge_api::rust::snake;
use qed_cartridge_api::targets::{self, Outcome};
use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input, doc};
use qed_model::ir::{Attribute, Class, Expr, Model, Parameter, PrimType, StateMachine, TypeRef};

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

/// Names a generated function uses for itself: parameters must not hide them.
const LOCALS: &[&str] = &[
    "self", "next", "status", "position", "found", "every", "sum",
];

/// A name as a C identifier, escaped if it is a reserved word of
/// `model/targets/c.tuml`.
fn c_ident(name: &str) -> String {
    targets::escape(targets::c(), name)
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

/// ACSL: every field of the object as it was before the call.
fn unchanged(c: &ClassGen<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for f in &c.fields {
        match f.capacity {
            Some((n, _)) => {
                out.push(format!("self->{0} == \\old(self->{0})", f.count()));
                out.push(format!(
                    "(\\forall integer i; 0 <= i < {n} ==> self->{0}[i] == \\old(self->{0}[i]))",
                    f.ident
                ));
            }
            None => out.push(format!("self->{0} == \\old(self->{0})", f.ident)),
        }
    }
    if c.machine.is_some() {
        out.push(format!("self->{0} == \\old(self->{0})", c.state_field));
    }
    out
}

/// ACSL conjunction of terms, `\true` for none.
fn acsl_and(terms: &[String]) -> String {
    if terms.is_empty() {
        "\\true".to_string()
    } else {
        terms.join(" && ")
    }
}

/// Whether a C expression calls a function (`name(`), which an ACSL
/// predicate cannot.
fn calls_function(text: &str) -> bool {
    let b = text.as_bytes();
    (1..b.len()).any(|i| b[i] == b'(' && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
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

/// The type that stores a range, and its own bounds: the first type of
/// `model/targets/c.tuml` that holds it. The bounded view keeps ranges within
/// 32 bits, and the target gate proves there is then always one.
/// The order of a member by alignment: 4-byte integers, 2-byte, 1-byte,
/// then the rest (enumerations, whose size depends on the target).
fn width_rank(c_type: &str) -> u8 {
    match c_type {
        "int32_t" | "uint32_t" | "int64_t" | "uint64_t" => 0,
        "int16_t" | "uint16_t" => 1,
        "int8_t" | "uint8_t" | "bool" | "char" => 2,
        _ => 3,
    }
}

fn storage(r: &Range) -> (&'static str, i64, i64) {
    let t = targets::choose(targets::c(), r).expect("the C target holds every 32-bit range");
    (&t.name, t.min, t.max)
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
    /// The type of the value, or of each element of a list.
    ty: CTy,
    /// The C type (of each element, for a list).
    c_type: String,
    range: Option<Range>,
    /// The most elements of a list, and the C type of its count.
    capacity: Option<(i64, &'static str)>,
}

impl Field<'_> {
    /// `readings_count`: the field holding how many elements a list holds.
    fn count(&self) -> String {
        format!("{}_count", self.ident)
    }
}

struct EventView<'a> {
    event: bounded::Event<'a>,
    function: String,
}

impl<'a> std::ops::Deref for EventView<'a> {
    type Target = bounded::Event<'a>;
    fn deref(&self) -> &Self::Target {
        &self.event
    }
}

fn cty(k: &Kind) -> CTy {
    match k {
        Kind::IntKind { .. } => CTy::Int,
        Kind::BoolKind => CTy::Bool,
        Kind::EnumKind { enumeration: e } => CTy::Enum(e.clone()),
    }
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
    /// The operations the model calls: functions the integrator provides.
    bridges: Vec<bounded::Bridge<'a>>,
    /// Static functions (sums, quantifiers) of the class being written, by name.
    helpers: RefCell<Vec<(String, String)>>,
    /// The elements of the quantifiers being written, innermost last: model
    /// name, C name, type.
    scope: RefCell<Vec<(String, String, CTy)>>,
    /// Whether the ACSL predicate of the class being written states every
    /// rule, so that its events can be proved never to fail their check.
    complete: std::cell::Cell<bool>,
    /// What each event does (`model/transformations/procedures.tuml`).
    machines: Vec<Machine>,
    /// The queries of the model (step 24).
    queries: Vec<bounded::BoundedQuery<'a>>,
}

impl<'a> Gen<'a> {
    fn new(model: &'a Model) -> Result<Gen<'a>, CartridgeError> {
        let bounded = bounded::classes(model, targets::c())?;
        let mut g = Gen {
            model,
            prefix: snake(&model.name),
            classes: Vec::new(),
            bridges: bounded::bridges(model, targets::c())?,
            helpers: RefCell::new(Vec::new()),
            scope: RefCell::new(Vec::new()),
            complete: std::cell::Cell::new(true),
            machines: procedure::procedures(model, targets::c())?.machines,
            queries: bounded::queries(model, targets::c())?,
        };
        for b in bounded {
            let cg = g.class(b)?;
            g.classes.push(cg);
        }
        g.check_unique()?;
        Ok(g)
    }

    /// The procedure of an event of a class.
    fn procedure(&self, c: &ClassGen<'_>, e: &EventView<'_>) -> Result<&Procedure, CartridgeError> {
        self.machines
            .iter()
            .find(|m| m.class == c.class.id)
            .and_then(|m| m.procedures.iter().find(|p| p.event == e.name))
            .ok_or_else(|| unsupported(&c.class.id, format!("no procedure for {}", e.name)))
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

    /// The C type of a value.
    fn c_type(&self, k: &Kind) -> String {
        match k {
            Kind::IntKind { range: r } => storage(r).0.to_string(),
            Kind::BoolKind => "bool".to_string(),
            Kind::EnumKind { enumeration: e } => self.enum_type(e),
        }
    }

    fn class(&self, b: bounded::BoundedClass<'a>) -> Result<ClassGen<'a>, CartridgeError> {
        let c = b.class;
        let prefix = snake(&c.name);
        let mut fields = Vec::new();
        for v in &b.values {
            fields.push(Field {
                attr: v.attr,
                ident: c_ident(&snake(&v.attr.name)),
                ty: cty(&v.kind),
                c_type: self.c_type(&v.kind),
                range: bounded::range(&v.kind).cloned(),
                capacity: v
                    .capacity
                    .map(|n| (n, storage(&Range { min: 0, max: n }).0)),
            });
        }
        let machine = b.machine;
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
        let events = b
            .events
            .into_iter()
            .map(|e| EventView {
                function: format!("{prefix}_{}", snake(&e.name)),
                event: e,
            })
            .collect();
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
        for s in &targets::c().statuses {
            add(format!("{upper_prefix}_{}", s.name), &self.model.name)?;
        }
        for e in &self.model.enums {
            add(self.enum_type(&e.id), &e.id)?;
            for l in &e.literals {
                add(self.enum_literal(&l.id).unwrap_or_default(), &l.id)?;
            }
        }
        for b in &self.bridges {
            add(self.bridge_function(b), &b.op.id)?;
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

    /// The status code of an outcome, named in `model/targets/c.tuml`.
    fn status(&self, o: Outcome) -> String {
        format!(
            "{}_{}",
            self.prefix.to_ascii_uppercase(),
            targets::status(targets::c(), o).name
        )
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
        for st in &targets::c().statuses {
            s.push_str(&format!(
                "    {}_{}, /**< {} */\n",
                self.prefix.to_ascii_uppercase(),
                st.name,
                st.description
            ));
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

        // Library operations are generated in the source; bridges are
        // declared for the integrator.
        for b in self.bridges.iter().filter(|b| b.op.cases.is_empty()) {
            s.push_str(&self.bridge_header(b));
        }
        for c in &self.classes {
            s.push_str(&self.class_header(c)?);
        }
        s.push_str(&format!("\n#endif /* {guard} */\n"));
        Ok(s)
    }

    /// `probe_median`: the function of an operation, which the integrator
    /// implements with a library.
    fn bridge_function(&self, b: &bounded::Bridge<'_>) -> String {
        format!("{}_{}", self.prefix, c_ident(&snake(&b.op.name)))
    }

    fn bridge_c_type(&self, k: &Kind) -> String {
        match k {
            Kind::IntKind { .. } => "int32_t".to_string(),
            Kind::BoolKind => "bool".to_string(),
            Kind::EnumKind { enumeration } => self.enum_type(enumeration),
        }
    }

    fn bridge_params(&self, b: &bounded::Bridge<'_>) -> Vec<String> {
        let mut params = Vec::new();
        for (p, k) in b.op.params.iter().zip(&b.kinds) {
            let name = c_ident(&snake(&p.name));
            let ty = self.bridge_c_type(k);
            if p.capacity.is_some() {
                params.push(format!("const {ty} {name}[]"));
                params.push(format!("uint32_t {name}_count"));
            } else {
                params.push(format!("{ty} {name}"));
            }
        }
        if b.op.refuses {
            params.push(format!("{} *result", self.bridge_c_type(&b.result)));
        }
        params
    }

    /// The ACSL contract of an operation's function: its parameters'
    /// ranges and arrays, what it writes, and (`proved`) its result range.
    fn bridge_acsl(&self, b: &bounded::Bridge<'_>, proved: bool) -> String {
        let mut lines = Vec::new();
        for p in &b.op.params {
            let name = c_ident(&snake(&p.name));
            match (p.capacity, &p.range) {
                (Some(n), _) => {
                    lines.push(format!("requires \\valid_read({name} + (0 .. {n} - 1));"))
                }
                (None, Some(r)) if matches!(p.r#type, TypeRef::PrimTypeRef { .. }) => {
                    lines.push(format!(
                        "requires {} <= {name} <= {};",
                        int_lit(r.min).0,
                        int_lit(r.max).0
                    ))
                }
                _ => {}
            }
        }
        let range = match (&b.result, &b.op.result.range) {
            (Kind::IntKind { .. }, Some(r)) => Some((int_lit(r.min).0, int_lit(r.max).0)),
            _ => None,
        };
        if b.op.refuses {
            lines.push("requires \\valid(result);".to_string());
            lines.push("assigns *result;".to_string());
            if let (true, Some((lo, hi))) = (proved, &range) {
                lines.push(format!("ensures \\result ==> {lo} <= *result <= {hi};"));
            }
        } else {
            lines.push("assigns \\nothing;".to_string());
            if let (true, Some((lo, hi))) = (proved, &range) {
                lines.push(format!("ensures {lo} <= \\result <= {hi};"));
            }
        }
        format!("/*@ {} */\n", lines.join("\n    "))
    }

    /// The declaration of an operation's function, with its contract.
    fn bridge_header(&self, b: &bounded::Bridge<'_>) -> String {
        let mut text =
            b.op.description
                .clone()
                .unwrap_or_else(|| format!("The operation `{}`.", tuml_words(&b.op.name)));
        text.push_str(&format!(
            "\n\nModel element `{}`. Provided by the integrator, with a library of the\ntarget; the generated code checks its result against the contract.",
            b.op.id
        ));
        let bounds = |r: &Option<qed_model::ir::Range>| match r {
            Some(r) => format!(" from {} to {}", words_num(r.min), words_num(r.max)),
            None => String::new(),
        };
        let mut lines = Vec::new();
        for p in &b.op.params {
            let name = c_ident(&snake(&p.name));
            if let Some(n) = p.capacity {
                let each = match &p.range {
                    Some(_) => format!(", each{}", bounds(&p.range)),
                    None => String::new(),
                };
                lines.push(format!("@param {name} at most {n} values{each}"));
                lines.push(format!("@param {name}_count how many values {name} holds"));
            } else {
                lines.push(format!("@param {name}{}", bounds(&p.range)));
            }
        }
        if b.op.refuses {
            lines.push(format!(
                "@param result the result{}",
                bounds(&b.op.result.range)
            ));
            lines.push(
                "@return true with a result; false when it refuses (the event is then refused)"
                    .to_string(),
            );
        } else {
            lines.push(format!("@return the result{}", bounds(&b.op.result.range)));
        }
        text.push('\n');
        for l in lines {
            text.push_str(&format!("\n{l}"));
        }
        let ret = if b.op.refuses {
            "bool".to_string()
        } else {
            self.bridge_c_type(&b.result)
        };
        format!(
            "\n{}{}{ret} {}({});\n",
            comment(&text, ""),
            self.bridge_acsl(b, false),
            self.bridge_function(b),
            self.bridge_params(b).join(", ")
        )
    }

    fn class_header(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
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
        // Members by alignment, widest first, so the struct has no padding
        // between them; model order within a width. Enumerations last:
        // their size is the target's (1 byte with the short enums of the
        // Arm embedded ABI, 4 on most hosts).
        let mut members: Vec<(u8, String)> = Vec::new();
        for f in &c.fields {
            let mut s = String::new();
            let mut text = f.attr.description.clone().unwrap_or_default();
            let bounds = match (&f.range, f.capacity) {
                (Some(r), None) => format!("From {} to {}.", words_num(r.min), words_num(r.max)),
                (Some(r), Some((n, _))) => format!(
                    "At most {n} values, each from {} to {}: the first `{}` elements.",
                    words_num(r.min),
                    words_num(r.max),
                    f.count()
                ),
                (None, Some((n, _))) => {
                    format!("At most {n} values: the first `{}` elements.", f.count())
                }
                (None, None) => String::new(),
            };
            if !bounds.is_empty() {
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&bounds);
            }
            if !text.is_empty() {
                s.push_str(&comment(&text, "    "));
            }
            match f.capacity {
                Some((n, count_type)) => {
                    s.push_str(&format!("    {} {}[{n}];\n", f.c_type, f.ident));
                    members.push((width_rank(&f.c_type), s));
                    members.push((
                        width_rank(count_type),
                        format!("    {count_type} {};\n", f.count()),
                    ));
                }
                None => {
                    s.push_str(&format!("    {} {};\n", f.c_type, f.ident));
                    members.push((width_rank(&f.c_type), s));
                }
            }
        }
        if c.machine.is_some() {
            members.push((3, format!("    {} {};\n", c.state_type, c.state_field)));
        }
        members.sort_by_key(|m| m.0);
        for (_, m) in members {
            s.push_str(&m);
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
            self.status(Outcome::Ok),
            self.status(Outcome::RuleBroken),
            self.status(Outcome::InvalidArgument),
            self.status_type(),
            c.prefix
        ));
        s.push_str(&format!(
            "\n/**\n * Whether the ranges and rules of the model hold for a {}.\n */\nbool {}_rules_hold(const {t} *self);\n",
            c.class.name, c.prefix
        ));
        for e in &c.events {
            s.push('\n');
            s.push_str(&self.event_doc(c.machine.unwrap(), e, self.procedure(c, e)?));
            s.push_str(&format!("{};\n", self.event_signature(c, e)));
        }
        for q in self.queries.iter().filter(|q| q.class == c.class.id) {
            s.push_str(&self.query_doc(c, q)?);
            s.push_str(&format!("{};\n", self.query_signature(c, q)?));
        }
        Ok(s)
    }

    /// A query's C function: `const T *self`, its parameters, then the
    /// array the values found are written to and their number.
    fn query_signature(
        &self,
        c: &ClassGen<'_>,
        bq: &bounded::BoundedQuery<'_>,
    ) -> Result<String, CartridgeError> {
        let f = list_field(c, &bq.query.id, bq.list)?;
        let (n, count_type) = f.capacity.expect("a list field");
        let mut params = vec![format!("const {}_t *self", c.prefix)];
        for p in &bq.query.params {
            params.push(format!("{} {}", self.param_c_type(p), self.param_ident(p)));
        }
        params.push(format!("{} found_values[{n}]", f.c_type));
        params.push(format!("{count_type} *found_count"));
        Ok(format!(
            "{} {}_{}({})",
            self.status_type(),
            c.prefix,
            c_ident(&snake(&bq.query.name)),
            params.join(", ")
        ))
    }

    fn query_doc(
        &self,
        c: &ClassGen<'_>,
        bq: &bounded::BoundedQuery<'_>,
    ) -> Result<String, CartridgeError> {
        let q = bq.query;
        let f = list_field(c, &q.id, bq.list)?;
        let mut s = format!(
            "\n/**\n * {}\n *\n * Model element `{}`: writes the {} that meet its condition to\n * `found_values`, in their order, and their number to `found_count`.\n",
            q.description
                .clone()
                .unwrap_or_else(|| format!("The query `{}`.", tuml_words(&q.name)))
                .replace('\n', "\n * "),
            q.id,
            tuml_words(&f.attr.name)
        );
        if !q.params.is_empty() {
            s.push_str(" *\n");
        }
        for p in &q.params {
            s.push_str(&format!(" * @param {}", self.param_ident(p)));
            if let Some(r) = &p.range {
                s.push_str(&format!(
                    " from {} to {}",
                    words_num(r.min),
                    words_num(r.max)
                ));
            }
            s.push('\n');
        }
        s.push_str(&format!(
            " *\n * @retval {} the values are written\n",
            self.status(Outcome::Ok)
        ));
        if q.params.iter().any(|p| p.range.is_some()) {
            s.push_str(&format!(
                " * @retval {} a parameter is outside its range\n",
                self.status(Outcome::OutOfRange)
            ));
        }
        s.push_str(&format!(
            " * @retval {} a pointer is NULL\n */\n",
            self.status(Outcome::InvalidArgument)
        ));
        Ok(s)
    }

    /// A query (step 24): the values of a list that meet a condition, in
    /// their order, copied to the caller's array; the object is unchanged.
    fn query(
        &self,
        c: &ClassGen<'_>,
        bq: &bounded::BoundedQuery<'_>,
    ) -> Result<String, CartridgeError> {
        let q = bq.query;
        let f = list_field(c, &q.id, bq.list)?;
        let (n, count_type) = f.capacity.expect("a list field");
        let var = q.element.clone().unwrap_or_default();
        let mut local = c_ident(&snake(&var));
        if LOCALS.contains(&local.as_str()) {
            local.push_str("_value");
        }
        let (elem, elem_ty) = match &f.ty {
            CTy::Int => (
                format!("(int32_t)self->{}[position]", f.ident),
                "int32_t".to_string(),
            ),
            other => (
                format!("self->{}[position]", f.ident),
                self.scalar_c_type(other),
            ),
        };
        let condition = q
            .condition
            .as_ref()
            .map(|e| self.rewritten(&q.params, std::slice::from_ref(&var), &lower(e)));
        let test = match &condition {
            Some(v) => {
                self.scope
                    .borrow_mut()
                    .push((var.clone(), local.clone(), f.ty.clone()));
                let r = self.expr(c, &q.params, &q.id, v, "self->");
                self.scope.borrow_mut().pop();
                let (text, ty, _) = r?;
                if ty != CTy::Bool {
                    return Err(unsupported(&q.id, "a condition is true or false"));
                }
                Some(text)
            }
            None => None,
        };
        let mut s = format!(
            "\n/*@ requires self == \\null || (\\valid_read(self) && {p}_valid(self));\n    requires found_values == \\null || \\valid(found_values + (0 .. {last}));\n    requires found_count == \\null || \\valid(found_count);\n    requires (self != \\null && found_values != \\null && found_count != \\null) ==> \\separated(found_values + (0 .. {last}), found_count, self);\n    assigns found_values[0 .. {last}], *found_count;\n    ensures (self == \\null || found_values == \\null || found_count == \\null) ==> \\result == {invalid};\n    ensures \\result == {ok} ==> *found_count <= {n}; */\n{}\n{{\n    {} status = {ok};\n",
            self.query_signature(c, bq)?,
            self.status_type(),
            p = c.prefix,
            last = n - 1,
            invalid = self.status(Outcome::InvalidArgument),
            ok = self.status(Outcome::Ok),
        );
        for p in &q.params {
            if !condition
                .as_ref()
                .is_some_and(|v| procedure::uses_name(v, &p.name))
                && p.range.is_none()
            {
                s.push_str(&format!("    (void){};\n", self.param_ident(p)));
            }
        }
        s.push_str(&format!(
            "    if ((self == NULL) || (found_values == NULL) || (found_count == NULL)) {{\n        status = {};\n",
            self.status(Outcome::InvalidArgument)
        ));
        let mut range_checks = Vec::new();
        for p in &q.params {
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
                self.status(Outcome::OutOfRange)
            ));
        }
        s.push_str(&format!(
            "    }} else {{\n        {count_type} found = 0U;\n        /*@ loop invariant 0 <= position <= {n};\n            loop invariant 0 <= found <= position;\n            loop assigns position, found, found_values[0 .. {last}];\n            loop variant {n} - position; */\n        for ({count_type} position = 0U; (position < self->{}) && (position < {n}U); position++) {{\n",
            f.count(),
            last = n - 1
        ));
        let keep = format!(
            "found_values[found] = self->{}[position];\n{pad}found++;\n",
            f.ident,
            pad = if test.is_some() {
                "                "
            } else {
                "            "
            }
        );
        match &test {
            Some(t) => s.push_str(&format!(
                "            const {elem_ty} {local} = {elem};\n            if ({t}) {{\n                {keep}            }}\n"
            )),
            None => s.push_str(&format!("            {keep}")),
        }
        s.push_str("        }\n        *found_count = found;\n    }\n    return status;\n}\n");
        Ok(s)
    }

    fn event_doc(&self, m: &StateMachine, e: &EventView<'_>, p: &Procedure) -> String {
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
            Outcome::Ok,
            "the event happened; otherwise the object is unchanged",
        )];
        if e.params.iter().any(|p| p.range.is_some()) {
            results.push((Outcome::OutOfRange, "a parameter is outside its range"));
        }
        let sources: BTreeSet<&str> = p.branches.iter().map(|b| b.source.as_str()).collect();
        if m.states.len() > sources.len() {
            results.push((
                Outcome::NotAllowed,
                "the current state has no transition on this event",
            ));
        }
        if procedure::refusable(p) {
            results.push((Outcome::Refused, "no condition holds"));
        }
        results.push((
            Outcome::RuleBroken,
            "the result would break a range or a rule",
        ));
        results.push((Outcome::InvalidArgument, "`self` is NULL"));
        text.push('\n');
        for (outcome, why) in results {
            text.push_str(&format!("\n@retval {} {why}", self.status(outcome)));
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
        for b in &self.bridges {
            if !b.op.cases.is_empty() && bounded::is_called(self.model, &b.op.id) {
                s.push_str(&self.library_function(b)?);
            }
        }
        for c in &self.classes {
            let mut body = self.rules_hold(c)?;
            // An integrator's function is trusted by no proof: its result is
            // checked at run time, so that check may fail.
            let external = self
                .machines
                .iter()
                .filter(|m| m.class == c.class.id)
                .flat_map(|m| m.procedures.iter().flat_map(|p| p.branches.iter()))
                .any(|b| {
                    b.calls.iter().any(|call| {
                        self.bridges
                            .iter()
                            .any(|o| o.op.id == call.operation && o.op.cases.is_empty())
                    })
                });
            if external {
                self.complete.set(false);
            }
            body.push_str(&self.init(c)?);
            for e in &c.events {
                body.push_str(&self.event(c, e, self.procedure(c, e)?)?);
            }
            for q in self.queries.iter().filter(|q| q.class == c.class.id) {
                body.push_str(&self.query(c, q)?);
            }
            // Static functions first: C needs them declared before use.
            for (_, helper) in self.helpers.borrow_mut().drain(..) {
                s.push_str(&helper);
            }
            s.push_str(&body);
        }
        Ok(s)
    }

    fn rules_hold(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        // The predicate's conjuncts, in ACSL, as the checks are written.
        let mut acc: Vec<String> = Vec::new();
        let mut left_out: Vec<String> = Vec::new();
        let mut s = format!(
            "\nbool {}_rules_hold(const {}_t *self)\n{{\n    bool holds = false;\n    if (self != NULL) {{\n        holds = true;\n",
            c.prefix, c.prefix
        );
        for f in &c.fields {
            if let Some((n, _)) = f.capacity {
                s.push_str(&format!(
                    "        /* {}: at most {n} values */\n        holds = holds && (self->{} <= {n}U);\n",
                    f.attr.id,
                    f.count()
                ));
                acc.push(format!("self->{} <= {n}", f.count()));
            }
            let Some(r) = &f.range else { continue };
            let (_, lo, hi) = storage(r);
            let element = match f.capacity {
                Some(_) => format!("{}[position]", f.ident),
                None => f.ident.clone(),
            };
            let mut checks = Vec::new();
            if r.min > lo {
                checks.push(format!(
                    "((int32_t)self->{element} >= {})",
                    int_lit(r.min).0
                ));
            }
            if r.max < hi {
                checks.push(format!(
                    "((int32_t)self->{element} <= {})",
                    int_lit(r.max).0
                ));
            }
            if checks.is_empty() {
                continue;
            }
            if let Some((n, count_type)) = f.capacity {
                let each: Vec<String> = checks
                    .iter()
                    .map(|c| c.replace("[position]", "[i]"))
                    .collect();
                // In parentheses: a quantifier reaches as far right as it can.
                let all = format!(
                    "(\\forall integer i; 0 <= i < self->{} ==> ({}))",
                    f.count(),
                    each.join(" && ")
                );
                let before = acsl_and(&acc);
                s.push_str(&format!(
                    "        /* {}: each from {} to {} */\n        /*@ loop invariant 0 <= position <= {n};\n            loop invariant holds <==> ({before} && (\\forall integer i; 0 <= i < position ==> ({})));\n            loop invariant position <= self->{};\n            loop assigns position, holds;\n            loop variant {n} - position; */\n        for ({count_type} position = 0U; (position < self->{}) && (position < {n}U); position++) {{\n",
                    f.attr.id,
                    words_num(r.min),
                    words_num(r.max),
                    each.join(" && "),
                    f.count(),
                    f.count()
                ));
                acc.push(all);
                for check in checks {
                    s.push_str(&format!("            holds = holds && {check};\n"));
                }
                s.push_str("        }\n");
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
                acc.push(check);
            }
        }
        for inv in &c.class.invariants {
            let v = rewrite::value(self.model, targets::c(), &lower(&inv.expr));
            let (text, ty, _) = self.expr(c, &[], &inv.id, &v, "self->")?;
            if ty != CTy::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            s.push_str(&format!(
                "        /* {}: rule \"{}\" */\n        holds = holds && ({text});\n",
                inv.id,
                tuml_words(&inv.name)
            ));
            if calls_function(&text) {
                left_out.push(inv.id.clone());
            } else {
                acc.push(format!("({text})"));
            }
        }
        s.push_str("    }\n    return holds;\n}\n");
        self.complete.set(left_out.is_empty());
        let name = format!("{}_valid", c.prefix);
        let mut head = String::new();
        if !left_out.is_empty() {
            head.push_str(&format!(
                "\n/* ACSL: {name} leaves out {}, which call a function; {}_rules_hold checks them. */",
                left_out.join(", "),
                c.prefix
            ));
        }
        let body = if acc.is_empty() {
            "\\true".to_string()
        } else {
            acc.join("\n      && ")
        };
        head.push_str(&format!(
            "\n/*@ predicate {name}({}_t *self) =\n      {body}; */\n",
            c.prefix
        ));
        let exact = if self.complete.get() {
            format!("\n    ensures (self != \\null && {name}(self)) ==> \\result;")
        } else {
            String::new()
        };
        head.push_str(&format!(
            "\n/*@ requires self == \\null || \\valid_read(self);\n    assigns \\nothing;\n    ensures \\result ==> (self != \\null && {name}(self));{exact} */"
        ));
        Ok(format!("{head}{s}"))
    }

    fn init(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let always = if self.complete.get() {
            format!(
                "\n    ensures self != \\null ==> \\result == {};",
                self.status(Outcome::Ok)
            )
        } else {
            String::new()
        };
        let mut s = format!(
            "\n/*@ requires self == \\null || \\valid(self);\n    assigns *self;\n    ensures self == \\null ==> \\result == {};\n    ensures \\result == {} ==> {}_valid(self);{always} */",
            self.status(Outcome::InvalidArgument),
            self.status(Outcome::Ok),
            c.prefix
        );
        s.push_str(&format!(
            "\n{} {}_init({}_t *self)\n{{\n    {} status = {};\n    if (self == NULL) {{\n        status = {};\n    }} else {{\n",
            self.status_type(),
            c.prefix,
            c.prefix,
            self.status_type(),
            self.status(Outcome::Ok),
            self.status(Outcome::InvalidArgument),
        ));
        for f in &c.fields {
            if let Some((n, count_type)) = f.capacity {
                // A list starts empty; its elements hold a value of the type.
                let fill = match &f.ty {
                    CTy::Int => literal(f, 0),
                    CTy::Bool => "false".to_string(),
                    CTy::Enum(e) => self
                        .model
                        .enums
                        .iter()
                        .find(|x| x.id == *e)
                        .and_then(|x| x.literals.first())
                        .and_then(|l| self.enum_literal(&l.id))
                        .ok_or_else(|| unsupported(&f.attr.id, "an enumeration without values"))?,
                };
                s.push_str(&format!(
                    "        /*@ loop invariant 0 <= position <= {n};\n            loop assigns position, self->{}[0 .. {n} - 1];\n            loop variant {n} - position; */\n        for ({count_type} position = 0U; position < {n}U; position++) {{\n            self->{}[position] = {fill};\n        }}\n        self->{} = 0U;\n",
                    f.ident,
                    f.ident,
                    f.count()
                ));
                continue;
            }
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
            self.status(Outcome::RuleBroken)
        ));
        Ok(s)
    }

    /// The postconditions (`afterwards …`) of an event's transitions, as
    /// `ensures` clauses: when the event succeeds from the transition's
    /// source, with its condition true and no earlier branch's, the
    /// postcondition holds, reading `\old` values before the event. The gate
    /// proved them from the model; Frama-C proves them of this code.
    /// Conditions on lists call helper functions, which ACSL cannot: those
    /// postconditions are left to the derived tests, and said so in a C
    /// comment before the contract (returned second; MISRA C rule 3.1
    /// forbids `//` inside the contract's block comment).
    fn postconditions(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        p: &Procedure,
    ) -> Result<(String, String), CartridgeError> {
        let mut out = String::new();
        let mut notes = String::new();
        let old = |x: &str| format!("\\old({x})");
        for (k, b) in p.branches.iter().enumerate() {
            let Some(post) = &b.afterwards else { continue };
            let id = &b.transition;
            let reads_lists = |x: &Value| procedure::reads_lists(x);
            let earlier: Vec<&procedure::Branch> = p.branches[..k]
                .iter()
                .filter(|o| o.source == b.source)
                .collect();
            if reads_lists(post)
                || b.condition.as_ref().is_some_and(reads_lists)
                || earlier
                    .iter()
                    .any(|o| o.condition.as_ref().is_some_and(reads_lists))
            {
                notes.push_str(&format!(
                    "\n/* {id}: its postcondition reads a list; the derived tests check it. */"
                ));
                continue;
            }
            let mut cond = vec![
                "self != \\null".to_string(),
                format!("\\result == {}", self.status(Outcome::Ok)),
                old(&format!(
                    "self->{} == {}",
                    c.state_field,
                    c.state_literal(&b.source)
                )),
            ];
            if let Some(g) = &b.condition {
                cond.push(old(&self.expr(c, e.params, id, g, "self->")?.0));
            }
            for o in earlier {
                if let Some(g) = &o.condition {
                    cond.push(format!(
                        "!{}",
                        old(&self.expr(c, e.params, id, g, "self->")?.0)
                    ));
                }
            }
            out.push_str(&format!(
                "\n    ensures ({}) ==> ({});",
                cond.join(" && "),
                self.expr(c, e.params, id, post, "self->")?.0
            ));
        }
        Ok((out, notes))
    }

    fn event(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        p: &Procedure,
    ) -> Result<String, CartridgeError> {
        let never_broken = if self.complete.get() {
            format!(
                "\n    ensures \\result != {};",
                self.status(Outcome::RuleBroken)
            )
        } else {
            String::new()
        };
        let (posts, notes) = self.postconditions(c, e, p)?;
        let mut s = format!(
            "{notes}\n/*@ requires self == \\null || (\\valid(self) && {p}_valid(self));\n    assigns *self;\n    ensures self == \\null ==> \\result == {};\n    ensures self != \\null ==> {p}_valid(self);\n    ensures (self != \\null && \\result != {}) ==> ({});{never_broken}{posts} */",
            self.status(Outcome::InvalidArgument),
            self.status(Outcome::Ok),
            unchanged(c).join("\n        && "),
            p = c.prefix
        );
        s.push_str(&format!("\n{}\n{{\n", self.event_signature(c, e)));
        s.push_str(&format!(
            "    {} status = {};\n",
            self.status_type(),
            self.status(Outcome::NotAllowed)
        ));
        // Parameters that no condition or effect reads.
        for (param, a) in e.params.iter().zip(&p.arguments) {
            if !a.read {
                s.push_str(&format!("    (void){};\n", self.param_ident(param)));
            }
        }
        s.push_str(&format!(
            "    if (self == NULL) {{\n        status = {};\n",
            self.status(Outcome::InvalidArgument)
        ));
        let mut range_checks = Vec::new();
        for (param, a) in e.params.iter().zip(&p.arguments) {
            let Some(r) = &a.range else { continue };
            let name = self.param_ident(param);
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
                self.status(Outcome::OutOfRange)
            ));
        }
        let m = c.machine.unwrap();
        // With arrays, assigned rather than initialised: cppcheck takes the
        // initialiser for a partial array initialisation (rule 9.3).
        let copy = if c.fields.iter().any(|f| f.capacity.is_some()) {
            format!("{}_t next;\n        next = *self;", c.prefix)
        } else {
            format!("{}_t next = *self;", c.prefix)
        };
        s.push_str(&format!("    }} else {{\n        {copy}\n"));
        let mut first = true;
        for b in &p.branches {
            let id = &b.transition;
            let in_source = format!(
                "(self->{} == {})",
                c.state_field,
                c.state_literal(&b.source)
            );
            let cond = match (&b.condition, b.guarded) {
                (Some(g), true) => {
                    let (text, ty, _) = self.expr(c, e.params, id, g, "self->")?;
                    if ty != CTy::Bool {
                        return Err(unsupported(id, "a condition is true or false"));
                    }
                    format!("{in_source} && ({text})")
                }
                _ => in_source,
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
            s.push_str(&format!("            /* {id} */\n"));
            for a in &b.writes {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == a.attribute)
                    .ok_or_else(|| unsupported(id, format!("{} is not stored", a.attribute)))?;
                let (text, ty, atomic) = self.expr(c, e.params, id, &a.value, "self->")?;
                if ty != f.ty {
                    return Err(unsupported(
                        id,
                        "the value does not have the attribute's type",
                    ));
                }
                let value = if let Value::Constant { value } = a.value {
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
                c.state_literal(&b.target),
                self.status(Outcome::Ok)
            ));
            for u in &b.updates {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == u.list && f.capacity.is_some())
                    .ok_or_else(|| unsupported(id, format!("{} is not a list", u.list)))?;
                let (n, _) = f.capacity.unwrap();
                let Some(x) = &u.value else {
                    s.push_str(&format!("            next.{} = 0U;\n", f.count()));
                    continue;
                };
                // The gate proved there is room (rule R.ListFull); the check
                // keeps every write inside the array regardless.
                s.push_str(&format!("            if (next.{} < {n}U) {{\n", f.count()));
                let (text, ty, atomic) = self.expr(c, e.params, id, x, "self->")?;
                if ty != f.ty {
                    return Err(unsupported(
                        id,
                        "the value does not have the type of the list's elements",
                    ));
                }
                let value = if let Value::Constant { value } = x {
                    literal(f, *value)
                } else if ty == CTy::Int && !atomic {
                    let local = format!("{}_value", f.ident);
                    s.push_str(&format!(
                        "                const int32_t {local} = {text};\n"
                    ));
                    format!("({}){local}", f.c_type)
                } else if ty == CTy::Int {
                    format!("({}){text}", f.c_type)
                } else {
                    text
                };
                s.push_str(&format!(
                    "                next.{}[next.{}] = {value};\n                next.{}++;\n            }} else {{\n                /* Unreachable: the gate proved there is room. */\n                status = {};\n            }}\n",
                    f.ident,
                    f.count(),
                    f.count(),
                    self.status(Outcome::RuleBroken)
                ));
            }
            for call in &b.calls {
                s.push_str(&self.call(c, e, id, call)?);
            }
        }
        for source in &p.refused {
            s.push_str(&format!(
                "        }} else if (self->{} == {}) {{\n            /* {} in {}: no condition holds */\n            status = {};\n",
                c.state_field,
                c.state_literal(source),
                tuml_words(&e.name),
                c.state_name(source),
                self.status(Outcome::Refused)
            ));
        }
        s.push_str(&format!(
            "        }} else {{\n            /* {}: {} is not allowed in this state */\n            status = {};\n        }}\n",
            m.id,
            tuml_words(&e.name),
            self.status(Outcome::NotAllowed)
        ));
        s.push_str(&format!(
            "        if (status == {}) {{\n            if ({}_rules_hold(&next)) {{\n                *self = next;\n            }} else {{\n                status = {};\n            }}\n        }} else {{\n            /* The object is unchanged. */\n        }}\n    }}\n    return status;\n}}\n",
            self.status(Outcome::Ok),
            c.prefix,
            self.status(Outcome::RuleBroken)
        ));
        Ok(s)
    }

    /// A library operation: a static function whose body the gate proved to
    /// meet the contract (L.Meets).
    fn library_function(&self, b: &bounded::Bridge<'_>) -> Result<String, CartridgeError> {
        let class = bounded::body_class(b.op);
        let scope = ClassGen {
            class: &class,
            prefix: self.prefix.clone(),
            fields: Vec::new(),
            machine: None,
            state_field: String::new(),
            state_type: String::new(),
            events: Vec::new(),
        };
        let element = b.op.id.as_str();
        let params = &b.op.params;
        let mut text =
            b.op.description
                .clone()
                .unwrap_or_else(|| format!("The operation `{}`.", tuml_words(&b.op.name)));
        text.push_str(&format!(
            "\n\nModel element `{}`, a library operation: the gate proved that its\nbody meets the contract, so its results are not checked again.",
            b.op.id
        ));
        let rty = self.bridge_c_type(&b.result);
        let mut sig: Vec<String> = Vec::new();
        for (p, k) in params.iter().zip(&b.kinds) {
            sig.push(format!("{} {}", self.bridge_c_type(k), self.param_ident(p)));
        }
        let (ret, out) = if b.op.refuses {
            sig.push(format!("{rty} *result"));
            ("bool".to_string(), "*result")
        } else {
            (rty.clone(), "result")
        };
        if sig.is_empty() {
            sig.push("void".to_string());
        }
        let mut s = format!(
            "\n{}{}static {ret} {}({})\n{{\n",
            comment(&text, ""),
            self.bridge_acsl(b, true),
            self.bridge_function(b),
            sig.join(", ")
        );
        for p in params {
            let used = b.op.cases.iter().any(|c| {
                c.condition.as_ref().is_some_and(|g| uses_param(g, &p.name))
                    || c.result.as_ref().is_some_and(|v| uses_param(v, &p.name))
            });
            if !used {
                s.push_str(&format!("    (void){};\n", self.param_ident(p)));
            }
        }
        if b.op.refuses {
            s.push_str("    bool gives = true;\n");
        } else {
            let zero = match &b.result {
                Kind::IntKind { .. } => "0".to_string(),
                Kind::BoolKind => "false".to_string(),
                Kind::EnumKind { enumeration } => self
                    .model
                    .enums
                    .iter()
                    .find(|x| &x.id == enumeration)
                    .and_then(|x| x.literals.first())
                    .and_then(|l| self.enum_literal(&l.id))
                    .unwrap_or_default(),
            };
            s.push_str(&format!("    {rty} result = {zero};\n"));
        }
        let last = b.op.cases.len() - 1;
        for (i, case) in b.op.cases.iter().enumerate() {
            let stmt = match &case.result {
                None => "gives = false;".to_string(),
                Some(v) => {
                    let v = self.rewritten(params, &[], &lower(v));
                    let (t, ty, _) = self.expr(&scope, params, element, &v, "")?;
                    if ty != cty(&b.result) {
                        return Err(unsupported(element, "a case gives a value of another type"));
                    }
                    format!("{out} = {t};")
                }
            };
            match &case.condition {
                Some(g) => {
                    let g = self.rewritten(params, &[], &lower(g));
                    let (gt, _, _) = self.expr(&scope, params, element, &g, "")?;
                    let open = if i == 0 { "if" } else { "} else if" };
                    s.push_str(&format!("    {open} ({gt}) {{\n        {stmt}\n"));
                }
                None if i == 0 => s.push_str(&format!("    {stmt}\n")),
                None => s.push_str(&format!("    }} else {{\n        {stmt}\n    }}\n")),
            }
            if i == last && case.condition.is_some() {
                s.push_str("    }\n");
            }
        }
        let gives = if b.op.refuses { "gives" } else { "result" };
        s.push_str(&format!("    return {gives};\n}}\n"));
        Ok(s)
    }

    /// A call of an operation's function, after the transition's other
    /// effects: a refusal refuses the event, and a result outside the
    /// contract breaks a rule (the target cannot trust the library).
    fn call(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        element: &str,
        call: &Invocation,
    ) -> Result<String, CartridgeError> {
        let b = self
            .bridges
            .iter()
            .find(|b| b.op.id == call.operation)
            .ok_or_else(|| unsupported(element, format!("no operation {}", call.operation)))?;
        let target = c
            .fields
            .iter()
            .find(|f| f.attr.id == call.attribute && f.capacity.is_none())
            .ok_or_else(|| unsupported(element, format!("{} is not stored", call.attribute)))?;
        let op = c_ident(&snake(&b.op.name));
        let mut s = String::new();
        let mut args = Vec::new();
        for ((p, k), a) in b.op.params.iter().zip(&b.kinds).zip(&call.arguments) {
            let name = c_ident(&snake(&p.name));
            if let Some(n) = p.capacity {
                let Value::Field { attribute: attr } = a else {
                    return Err(unsupported(element, "a list is passed as `the L`"));
                };
                let f = list_field(c, element, attr)?;
                // The values, in the parameter's type; the rest is zero.
                let local = format!("{op}_{name}");
                let ty = self.bridge_c_type(k);
                let value = if matches!(k, Kind::IntKind { .. }) {
                    format!("({ty})self->{}[position]", f.ident)
                } else {
                    format!("self->{}[position]", f.ident)
                };
                let (cap, _) = f.capacity.expect("a list field");
                let zero = if matches!(k, Kind::IntKind { .. }) {
                    "0"
                } else {
                    "false"
                };
                if !matches!(k, Kind::IntKind { .. } | Kind::BoolKind) {
                    return Err(unsupported(
                        element,
                        "lists of enumeration values are not passed to operations yet",
                    ));
                }
                // Within the list's array too, when it is smaller.
                let within = if cap < n {
                    format!(
                        "(position < (uint32_t)self->{}) && (position < {cap}U)",
                        f.count()
                    )
                } else {
                    format!("position < (uint32_t)self->{}", f.count())
                };
                s.push_str(&format!(
                    "            {ty} {local}[{n}];\n            /*@ loop invariant 0 <= position <= {n};\n                loop assigns position, {local}[0 .. {n} - 1];\n                loop variant {n} - position; */\n            for (uint32_t position = 0U; position < {n}U; position++) {{\n                {local}[position] = ({within}) ? {value} : {zero};\n            }}\n"
                ));
                args.push(local);
                args.push(format!("(uint32_t)self->{}", f.count()));
            } else {
                let (text, ty, _) = self.expr(c, e.params, element, a, "self->")?;
                if ty != cty(k) {
                    return Err(unsupported(
                        element,
                        "the value does not have the parameter's type",
                    ));
                }
                args.push(text);
            }
        }
        let function = self.bridge_function(b);
        let result = format!("{op}_result");
        let rty = self.bridge_c_type(&b.result);
        // A library operation is proved: only a bridge's result is checked.
        let contract = match (&b.result, &b.op.result.range) {
            _ if !b.op.cases.is_empty() => None,
            (Kind::IntKind { .. }, Some(r)) => {
                let mut checks = Vec::new();
                if r.min > INT32_MIN {
                    checks.push(format!("({result} < {})", int_lit(r.min).0));
                }
                if r.max < INT32_MAX {
                    checks.push(format!("({result} > {})", int_lit(r.max).0));
                }
                (!checks.is_empty()).then(|| checks.join(" || "))
            }
            _ => None,
        };
        let store = if target.ty == CTy::Int {
            format!("({}){result}", target.c_type)
        } else {
            result.clone()
        };
        let zero = match &b.result {
            Kind::IntKind { .. } => "0".to_string(),
            Kind::BoolKind => "false".to_string(),
            Kind::EnumKind { enumeration } => self
                .model
                .enums
                .iter()
                .find(|x| &x.id == enumeration)
                .and_then(|x| x.literals.first())
                .and_then(|l| self.enum_literal(&l.id))
                .unwrap_or_default(),
        };
        let mut branches = Vec::new();
        if b.op.refuses {
            args.push(format!("&{result}"));
            s.push_str(&format!("            {rty} {result} = {zero};\n"));
            branches.push((
                format!("!{function}({})", args.join(", ")),
                format!(
                    "/* {} refuses: so does the event. */\n                status = {};",
                    tuml_words(&b.op.name),
                    self.status(Outcome::Refused)
                ),
            ));
        } else {
            s.push_str(&format!(
                "            const {rty} {result} = {function}({});\n",
                args.join(", ")
            ));
        }
        if let Some(check) = contract {
            branches.push((
                check,
                format!(
                    "/* The library broke the contract of {}. */\n                status = {};",
                    tuml_words(&b.op.name),
                    self.status(Outcome::RuleBroken)
                ),
            ));
        }
        let assign = format!("next.{} = {store};", target.ident);
        if branches.is_empty() {
            s.push_str(&format!("            {assign}\n"));
        } else {
            for (i, (cond, body)) in branches.iter().enumerate() {
                let open = if i == 0 { "if" } else { "} else if" };
                s.push_str(&format!(
                    "            {open} ({cond}) {{\n                {body}\n"
                ));
            }
            s.push_str(&format!(
                "            }} else {{\n                {assign}\n            }}\n"
            ));
        }
        Ok(s)
    }

    /// Add a static function, once: `text` writes its name as `{NAME}`. A
    /// function identical to one already written is not written again; the
    /// name to call is returned.
    /// A value of the model with the C target's rewrites applied
    /// (`model/targets/c.tuml`), read where `params` and `scope` are names.
    fn rewritten(&self, params: &[Parameter], scope: &[String], v: &Value) -> Value {
        let names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        rewrite::value_in(self.model, targets::c(), v, &names, scope)
    }

    fn helper(&self, name: &str, text: String) -> String {
        let mut helpers = self.helpers.borrow_mut();
        if let Some((n, _)) = helpers
            .iter()
            .find(|(n, t)| *n == name || *t == text.replace("{NAME}", n))
        {
            return n.clone();
        }
        helpers.push((name.to_string(), text.replace("{NAME}", name)));
        name.to_string()
    }

    /// The C type of a value of this type in a calculation.
    fn scalar_c_type(&self, t: &CTy) -> String {
        match t {
            CTy::Int => "int32_t".to_string(),
            CTy::Bool => "bool".to_string(),
            CTy::Enum(e) => self.enum_type(e),
        }
    }

    /// An expression: its text, its type, and whether it is a single operand
    /// (a name, a literal or a cast) that needs no parentheses.
    fn expr(
        &self,
        c: &ClassGen<'_>,
        params: &[Parameter],
        element: &str,
        e: &Value,
        obj: &str,
    ) -> Result<(String, CTy, bool), CartridgeError> {
        let operand = |x: (String, CTy, bool)| {
            if x.2 { x.0 } else { format!("({})", x.0) }
        };
        Ok(match e {
            Value::Constant { value } => {
                let (t, atomic) = int_lit(*value);
                (t, CTy::Int, atomic)
            }
            Value::Truth { value } => (value.to_string(), CTy::Bool, true),
            Value::Literal { literal } => {
                let l = self
                    .enum_literal(literal)
                    .ok_or_else(|| unsupported(element, format!("unknown value {literal}")))?;
                let owner = literal.rsplit_once('.').map_or("", |x| x.0).to_string();
                (l, CTy::Enum(owner), true)
            }
            Value::Field { attribute: attr } => {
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
            // Only in postconditions, which appear in ACSL contracts only.
            Value::Earlier { attribute } => {
                let (now, ty, _) = self.expr(
                    c,
                    params,
                    element,
                    &Value::Field {
                        attribute: attribute.clone(),
                    },
                    obj,
                )?;
                (format!("\\old({now})"), ty, true)
            }
            Value::Name { name } if self.scope.borrow().iter().any(|(v, _, _)| v == name) => {
                let scope = self.scope.borrow();
                let (_, local, ty) = scope.iter().rev().find(|(v, _, _)| v == name).unwrap();
                (local.clone(), ty.clone(), true)
            }
            Value::Name { name } => {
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
            Value::Unary {
                operator: op,
                operand: x,
            } => {
                let inner = self.expr(c, params, element, x, obj)?;
                let ty = inner.1.clone();
                match op {
                    Operator::Not => (format!("!{}", operand(inner)), CTy::Bool, false),
                    Operator::Neg => (format!("-{}", operand(inner)), ty, false),
                    _ => return Err(unsupported(element, format!("{op:?} on one value"))),
                }
            }
            Value::Binary {
                operator: op,
                left: lhs,
                right: rhs,
            } => {
                let l = self.expr(c, params, element, lhs, obj)?;
                let r = self.expr(c, params, element, rhs, obj)?;
                let (sym, ty) = match op {
                    Operator::Add => ("+", CTy::Int),
                    Operator::Sub => ("-", CTy::Int),
                    Operator::Mul => ("*", CTy::Int),
                    Operator::Eq => ("==", CTy::Bool),
                    Operator::Ne => ("!=", CTy::Bool),
                    Operator::Lt => ("<", CTy::Bool),
                    Operator::Le => ("<=", CTy::Bool),
                    Operator::Gt => (">", CTy::Bool),
                    Operator::Ge => (">=", CTy::Bool),
                    Operator::And => ("&&", CTy::Bool),
                    Operator::Or => ("||", CTy::Bool),
                    Operator::Not | Operator::Neg => {
                        return Err(unsupported(element, format!("{op:?} on two values")));
                    }
                };
                (format!("{} {sym} {}", operand(l), operand(r)), ty, false)
            }
            Value::Count { list } => {
                let f = list_field(c, element, list)?;
                (format!("(int32_t){obj}{}", f.count()), CTy::Int, true)
            }
            Value::Total { .. }
            | Value::Pick { .. }
            | Value::Exists { .. }
            | Value::ForAll { .. } => {
                return Err(unsupported(
                    element,
                    "a list read without a loop (`model/targets/c.tuml` writes quantifiers as loops)",
                ));
            }
            Value::Loop {
                fold: Fold::Sum,
                list,
                ..
            } => {
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let name = format!("{}_{}_sum", c.prefix, f.ident);
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {}: the sum of its values, which the gate proved fits (rule R.Aggregate). */\n/*@ requires \\valid_read(self);\n    assigns \\nothing;\n    ensures ({inside}) ==> self->{count} * {min} <= \\result <= self->{count} * {max}; */\nstatic int32_t {{NAME}}(const {}_t *self)\n{{\n    int32_t sum = 0;\n    /*@ loop invariant 0 <= position <= {n};\n        loop invariant position <= self->{count};\n        loop invariant position * {lo} <= sum <= position * {hi};\n        loop invariant ({inside}) ==> position * {min} <= sum <= position * {max};\n        loop assigns position, sum;\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{}) && (position < {n}U); position++) {{\n        sum += (int32_t)self->{}[position];\n    }}\n    return sum;\n}}\n",
                        f.attr.id,
                        c.prefix,
                        f.count(),
                        f.ident,
                        lo = f.range.as_ref().map_or(0, |r| storage(r).1),
                        hi = f.range.as_ref().map_or(0, |r| storage(r).2),
                        min = f.range.as_ref().map_or(0, |r| r.min),
                        max = f.range.as_ref().map_or(0, |r| r.max),
                        count = f.count(),
                        inside = format!(
                            "self->{c} <= {n} && \\forall integer i; 0 <= i < self->{c} ==> {} <= self->{}[i] <= {}",
                            f.range.as_ref().map_or(0, |r| r.min),
                            f.ident,
                            f.range.as_ref().map_or(0, |r| r.max),
                            c = f.count()
                        ),
                    ),
                );
                (format!("{name}({})", pointer(obj)), CTy::Int, true)
            }
            Value::Loop {
                fold: fold @ (Fold::Largest | Fold::Smallest),
                list,
                start,
                ..
            } => {
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let largest = *fold == Fold::Largest;
                let op = if largest { "largest" } else { "smallest" };
                let empty =
                    start.ok_or_else(|| unsupported(element, "a loop without its start"))?;
                let name = format!("{}_{}_{op}", c.prefix, f.ident);
                let (min, max) = f.range.as_ref().map_or((0, 0), |r| (r.min, r.max));
                let (lo, hi) = f
                    .range
                    .as_ref()
                    .map_or((0, 0), |r| (storage(r).1, storage(r).2));
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {}: the {op} of its values, {empty} when it has none. */\n/*@ requires \\valid_read(self);\n    assigns \\nothing;\n    ensures ({inside}) ==> {min} <= \\result <= {max}; */\nstatic int32_t {{NAME}}(const {}_t *self)\n{{\n    int32_t best = {empty};\n    /*@ loop invariant 0 <= position <= {n};\n        loop invariant position <= self->{count};\n        loop invariant {least} <= best <= {most};\n        loop invariant ({inside}) ==> {min} <= best <= {max};\n        loop assigns position, best;\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{count}) && (position < {n}U); position++) {{\n        int32_t value = (int32_t)self->{}[position];\n        if (value {keep} best) {{\n            best = value;\n        }}\n    }}\n    return best;\n}}\n",
                        f.attr.id,
                        c.prefix,
                        f.ident,
                        keep = if largest { ">" } else { "<" },
                        least = lo.min(empty),
                        most = hi.max(empty),
                        count = f.count(),
                        inside = format!(
                            "self->{c} <= {n} && \\forall integer i; 0 <= i < self->{c} ==> {min} <= self->{}[i] <= {max}",
                            f.ident,
                            c = f.count()
                        ),
                    ),
                );
                (format!("{name}({})", pointer(obj)), CTy::Int, true)
            }
            Value::Choice {
                condition,
                chosen,
                other,
            } => {
                let k = self.expr(c, params, element, condition, obj)?;
                let a = self.expr(c, params, element, chosen, obj)?;
                let b = self.expr(c, params, element, other, obj)?;
                if a.1 != b.1 {
                    return Err(unsupported(element, "a choice between values of two types"));
                }
                let ty = a.1.clone();
                (
                    format!("({} ? {} : {})", operand(k), operand(a), operand(b)),
                    ty,
                    true,
                )
            }
            Value::Element { .. } => {
                return Err(unsupported(element, "lists are not unrolled on C targets"));
            }
            Value::Loop {
                fold,
                variable,
                list,
                condition,
                captured,
                ..
            } => {
                let (Some(var), Some(body)) = (variable, condition) else {
                    return Err(unsupported(element, "a loop without its condition"));
                };
                let exists = *fold == Fold::Any;
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let name = format!(
                    "{}_{}_{}",
                    c.prefix,
                    if exists { "exists" } else { "for_each" },
                    self.helpers
                        .borrow()
                        .iter()
                        .filter(|(n, _)| n.contains("_exists_") || n.contains("_for_each_"))
                        .count()
                        + 1
                );
                // What the condition reads besides the object, as the
                // rewrite states it: event parameters, then the elements of
                // enclosing loops.
                let mut args = Vec::new();
                let mut decls = vec![format!("const {}_t *self", c.prefix)];
                for n in captured {
                    let scope = self.scope.borrow();
                    if let Some((_, local, ty)) = scope.iter().rev().find(|(v, _, _)| v == n) {
                        args.push(local.clone());
                        decls.push(format!("{} {local}", self.scalar_c_type(ty)));
                    } else {
                        let p = params.iter().find(|p| p.name == *n).ok_or_else(|| {
                            unsupported(element, format!("unknown parameter {n}"))
                        })?;
                        args.push(self.param_ident(p));
                        decls.push(format!("{} {}", self.param_c_type(p), self.param_ident(p)));
                    }
                }
                let mut local = c_ident(&snake(var));
                if LOCALS.contains(&local.as_str()) {
                    local.push_str("_value");
                }
                let (elem, elem_ty) = match &f.ty {
                    CTy::Int => (
                        format!("(int32_t)self->{}[position]", f.ident),
                        "int32_t".to_string(),
                    ),
                    other => (
                        format!("self->{}[position]", f.ident),
                        self.scalar_c_type(other),
                    ),
                };
                self.scope
                    .borrow_mut()
                    .push((var.clone(), local.clone(), f.ty.clone()));
                let b = self.expr(c, params, element, body, "self->");
                self.scope.borrow_mut().pop();
                let (b, bt, atomic) = b?;
                let b = if atomic { b } else { format!("({b})") };
                if bt != CTy::Bool {
                    return Err(unsupported(element, "a condition is true or false"));
                }
                let (flag, start, cond) = if exists {
                    ("found", "false", "!found")
                } else {
                    // Not `all`: cppcheck reads `al` as a literal with an
                    // `l` suffix (MISRA C:2012 rule 7.3).
                    ("every", "true", "every")
                };
                let what = if exists {
                    format!("whether some value of {} meets the condition", f.attr.id)
                } else {
                    format!("whether every value of {} meets the condition", f.attr.id)
                };
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {what}. */\n/*@ requires \\valid_read(self);\n    assigns \\nothing; */\nstatic bool {{NAME}}({})\n{{\n    bool {flag} = {start};\n    /*@ loop invariant 0 <= position <= {n};\n        loop assigns position, {flag};\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{}) && (position < {n}U) && {cond}; position++) {{\n        const {elem_ty} {local} = {elem};\n        {flag} = {b};\n    }}\n    return {flag};\n}}\n",
                        decls.join(", "),
                        f.count(),
                    ),
                );
                let mut call = vec![pointer(obj)];
                call.extend(args);
                (format!("{name}({})", call.join(", ")), CTy::Bool, true)
            }
            Value::Length { .. } | Value::Contains { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on embedded targets",
                ));
            }
            Value::Fraction { .. } => {
                return Err(unsupported(
                    element,
                    "decimals are not supported on embedded targets",
                ));
            }
            Value::Text { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on embedded targets",
                ));
            }
        })
    }
}

/// The list a sum or quantifier reads.
fn list_field<'c, 'a>(
    c: &'c ClassGen<'a>,
    element: &str,
    id: &str,
) -> Result<&'c Field<'a>, CartridgeError> {
    c.fields
        .iter()
        .find(|f| f.attr.id == id && f.capacity.is_some())
        .ok_or_else(|| unsupported(element, format!("{id} is not a stored list")))
}

/// The object as a pointer: `self->` gives `self`, `next.` gives `&next`.
fn pointer(obj: &str) -> String {
    match obj.strip_suffix("->") {
        Some(p) => p.to_string(),
        None => format!("&{}", obj.trim_end_matches('.')),
    }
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
