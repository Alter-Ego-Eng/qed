//! The `verilog` cartridge: synthesisable SystemVerilog (IEEE 1800-2017,
//! synthesisable subset) from the domain model alone, for FPGAs and ASICs.
//!
//! - A package `<model>_pkg` holds the enumerations: the model's own, the
//!   states and events of each class, and the status of an event.
//! - Each class becomes a module: one register per attribute, with the width
//!   its range needs (signed when it can be negative), one state register,
//!   and a status register.
//! - One event per clock cycle, chosen by the `ev` input; each parameter is
//!   a signed 32-bit input, checked against its range.
//! - The next values are computed in 32-bit signed arithmetic, which the gate
//!   proves cannot overflow (rule `R.Overflow`), and truncated to the
//!   register width, which the gate proves lossless (rule `R.EffectRange`).
//! - An event is transactional: if the result would break a range or a rule,
//!   the registers keep their values and the status says so.
//! - Ranges and rules are also SystemVerilog assertions (outside synthesis),
//!   so simulation and formal tools check them on the real design.
//! - Each branch carries the id of the transition it implements.

use std::cell::RefCell;
use std::collections::BTreeSet;

use qed_cartridge_api::bounded::Range;
use qed_cartridge_api::bounded::{
    self, BoundedClass, BoundedQuery, Event, INT32_MAX, INT32_MIN, Kind, unsupported, words,
    words_num,
};
use qed_cartridge_api::procedure::{self, Machine, Operator, Value, lower};
use qed_cartridge_api::rewrite;
use qed_cartridge_api::rust::snake;
use qed_cartridge_api::targets::{self, Outcome};
use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input, doc};
use qed_model::ir::{Attribute, Expr, Model, Parameter};

pub struct Verilog;

impl Cartridge for Verilog {
    fn id(&self) -> &'static str {
        "verilog"
    }
    fn version(&self) -> &'static str {
        "0.1.0"
    }
    fn profiles(&self) -> &'static [&'static str] {
        &["hardware"]
    }
    fn generate(&self, input: &Input<'_>, out: &mut Emitter) -> Result<(), CartridgeError> {
        let bounded = bounded::classes(input.model, targets::systemverilog())?;
        let queries = bounded::queries(input.model, targets::systemverilog())?;
        let g = Gen::new(input.model, &bounded, queries)?;
        out.emit(format!("{}_pkg.sv", g.prefix), g.package())?;
        for c in &g.classes {
            out.emit(format!("{}.sv", c.prefix), g.module(c)?)?;
        }
        Ok(())
    }
}

/// Names every generated module declares itself: model names must not take
/// them. The words of the language are in `model/targets/systemverilog.tuml`.
const PORTS: &[&str] = &["clk", "rst", "ev", "status", "accepted", "rules_ok"];

/// A name as an identifier, escaped like a reserved word of
/// `model/targets/systemverilog.tuml` if it is one, or one of `PORTS`.
fn ident(name: &str) -> String {
    let target = targets::systemverilog();
    if PORTS.contains(&name) {
        format!("{name}{}", target.escape_suffix.as_deref().unwrap_or("_"))
    } else {
        targets::escape(target, name)
    }
}

fn upper(name: &str) -> String {
    snake(name).to_ascii_uppercase()
}

/// `// ` comment lines from model text.
fn comment(text: &str, indent: &str) -> String {
    let mut s = String::new();
    for line in doc::lines(text) {
        if line.is_empty() {
            s.push_str(&format!("{indent}//\n"));
        } else {
            s.push_str(&format!("{indent}// {line}\n"));
        }
    }
    s
}

/// Bits for an enumeration of `n` values.
fn enum_bits(n: usize) -> u32 {
    let mut w = 1;
    while (1usize << w) < n {
        w += 1;
    }
    w
}

/// The register for a range: width, signedness, and the range the register
/// itself can hold.
fn register(r: &Range) -> (u32, bool, i64, i64) {
    if r.min >= 0 {
        let mut w = 1;
        while (1i64 << w) - 1 < r.max {
            w += 1;
        }
        (w, false, 0, (1i64 << w) - 1)
    } else {
        let mut w = 2;
        while -(1i64 << (w - 1)) > r.min || (1i64 << (w - 1)) - 1 < r.max {
            w += 1;
        }
        (w, true, -(1i64 << (w - 1)), (1i64 << (w - 1)) - 1)
    }
}

/// A 32-bit signed literal, and whether it is a single operand.
fn lit32(v: i64) -> (String, bool) {
    if v == INT32_MIN {
        ("(-32'sd2147483647 - 32'sd1)".to_string(), true)
    } else if v < 0 {
        (format!("-32'sd{}", v.unsigned_abs()), false)
    } else {
        (format!("32'sd{v}"), true)
    }
}

/// A literal stored in a register of `w` bits.
fn lit_w(v: i64, w: u32, signed: bool) -> String {
    match (signed, v < 0) {
        (false, _) => format!("{w}'d{v}"),
        (true, false) => format!("{w}'sd{v}"),
        (true, true) => format!("-{w}'sd{}", v.unsigned_abs()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ty {
    Int,
    Bool,
    Enum(String),
}

fn ty(k: &Kind) -> Ty {
    match k {
        Kind::IntKind { .. } => Ty::Int,
        Kind::BoolKind => Ty::Bool,
        Kind::EnumKind { enumeration: e } => Ty::Enum(e.clone()),
    }
}

/// What a register holds: an attribute, or, for a list (stored as one
/// register per position and a count, `model/targets/systemverilog.tuml`),
/// its count or one of its positions.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Value,
    Count { list: String },
    Slot { list: String, position: i64 },
}

/// The register of an attribute, or of a list's count or position.
struct Reg<'a> {
    attr: &'a Attribute,
    /// The kind of the value (of the element, for a position).
    kind: Kind,
    /// The initial value; absent for a list, which starts empty.
    initial: Option<&'a Expr>,
    role: Role,
    /// The output port holding it; the next value is `<name>_d`.
    name: String,
    /// `logic [10:0]`, `logic signed [7:0]`, `logic`, `alarm_t`.
    decl: String,
    /// Width, signedness and the bounds the register itself can hold.
    width: u32,
    signed: bool,
    lo: i64,
    hi: i64,
}

/// A register for a value of this kind.
fn reg<'a>(
    attr: &'a Attribute,
    kind: Kind,
    initial: Option<&'a Expr>,
    role: Role,
    name: String,
    g: &Gen<'_>,
) -> Reg<'a> {
    let (decl, width, signed, lo, hi) = match &kind {
        Kind::IntKind { range: r } => {
            let (width, signed, lo, hi) = register(r);
            (
                format!(
                    "logic {}[{}:0]",
                    if signed { "signed " } else { "" },
                    width - 1
                ),
                width,
                signed,
                lo,
                hi,
            )
        }
        Kind::BoolKind => ("logic".to_string(), 1, false, 0, 1),
        Kind::EnumKind { enumeration: e } => (g.q(g.enum_type(e)), 0, false, 0, 0),
    };
    Reg {
        attr,
        kind,
        initial,
        role,
        name,
        decl,
        width,
        signed,
        lo,
        hi,
    }
}

struct ClassGen<'a> {
    b: &'a BoundedClass<'a>,
    prefix: String,
    regs: Vec<Reg<'a>>,
    /// The state register and its type, when the class has a state machine.
    state: Option<(String, String)>,
    event_type: String,
}

/// The output port of a query: its name.
fn query_name(q: &BoundedQuery<'_>) -> String {
    ident(&snake(&q.query.name))
}

/// The input port of a query's parameter: `<query>_<parameter>`.
fn query_port(q: &BoundedQuery<'_>, param: &str) -> String {
    ident(&format!("{}_{}", snake(&q.query.name), snake(param)))
}

/// The most elements of a list of the class.
fn capacity(c: &ClassGen<'_>, list: &str) -> i64 {
    c.b.values
        .iter()
        .find(|v| v.attr.id == list)
        .and_then(|v| v.capacity)
        .unwrap_or(0)
}

/// A register read as a value: integers in 32-bit signed arithmetic.
fn read_reg(r: &Reg<'_>, suffix: &str) -> (String, Ty, bool) {
    let name = format!("{}{suffix}", r.name);
    match &r.kind {
        Kind::IntKind { .. } if r.signed => (format!("32'({name})"), Ty::Int, true),
        Kind::IntKind { .. } => (format!("$signed(32'({name}))"), Ty::Int, true),
        k => (name, ty(k), true),
    }
}

impl ClassGen<'_> {
    /// The register with this role: an attribute, a list's count or one of
    /// its positions.
    fn reg(&self, role: &Role, attr: &str, element: &str) -> Result<&Reg<'_>, CartridgeError> {
        self.regs
            .iter()
            .find(|r| r.role == *role && (r.role != Role::Value || r.attr.id == attr))
            .ok_or_else(|| unsupported(element, format!("{attr} is not stored")))
    }

    /// The transitions of the class, numbered from 1 in the order of the
    /// events (0: none), and the width of that number.
    fn transition_bits(&self) -> u32 {
        let n: usize = self.b.events.iter().map(|e| e.transitions.len()).sum();
        enum_bits(n + 1)
    }

    fn state_literal(&self, id: &str) -> String {
        let m = self.b.machine.unwrap();
        format!(
            "{}_{}_{}",
            self.prefix.to_ascii_uppercase(),
            upper(&m.name),
            upper(self.b.state_name(id))
        )
    }

    fn event_literal(&self, e: Option<&Event<'_>>) -> String {
        format!(
            "{}_EV_{}",
            self.prefix.to_ascii_uppercase(),
            e.map_or("NONE".to_string(), |e| upper(&e.name))
        )
    }

    /// The input port of a parameter: `<event>_<parameter>`.
    fn param_port(&self, e: &Event<'_>, p: &Parameter) -> String {
        ident(&format!("{}_{}", snake(&e.name), snake(&p.name)))
    }
}

struct Gen<'a> {
    model: &'a Model,
    prefix: String,
    classes: Vec<ClassGen<'a>>,
    /// What each event does (`model/transformations/procedures.tuml`).
    machines: Vec<Machine>,
    /// The queries of the classes' lists (step 24).
    queries: Vec<BoundedQuery<'a>>,
    /// Names in scope besides an event's parameters: a query's, with their
    /// port and type, while its selection is printed.
    names: RefCell<Vec<(String, String, Ty)>>,
}

impl<'a> Gen<'a> {
    fn new(
        model: &'a Model,
        bounded: &'a [BoundedClass<'a>],
        queries: Vec<BoundedQuery<'a>>,
    ) -> Result<Gen<'a>, CartridgeError> {
        let mut g = Gen {
            model,
            prefix: snake(&model.name),
            classes: Vec::new(),
            machines: procedure::procedures(model, targets::systemverilog())?.machines,
            queries,
            names: RefCell::new(Vec::new()),
        };
        for b in bounded {
            let c = g.class(b);
            g.classes.push(c);
        }
        g.check_unique()?;
        Ok(g)
    }

    fn class(&self, b: &'a BoundedClass<'a>) -> ClassGen<'a> {
        let prefix = snake(&b.class.name);
        let mut regs = Vec::new();
        for v in &b.values {
            let name = ident(&snake(&v.attr.name));
            match v.capacity {
                None => regs.push(reg(
                    v.attr,
                    v.kind.clone(),
                    v.initial,
                    Role::Value,
                    name,
                    self,
                )),
                Some(n) => {
                    regs.push(reg(
                        v.attr,
                        Kind::IntKind {
                            range: Range { min: 0, max: n },
                        },
                        None,
                        Role::Count {
                            list: v.attr.id.clone(),
                        },
                        ident(&format!("{name}_count")),
                        self,
                    ));
                    for position in 0..n {
                        regs.push(reg(
                            v.attr,
                            v.kind.clone(),
                            None,
                            Role::Slot {
                                list: v.attr.id.clone(),
                                position,
                            },
                            ident(&format!("{name}_{position}")),
                            self,
                        ));
                    }
                }
            }
        }
        let state = b.machine.map(|m| {
            (
                ident(&snake(&m.name)),
                format!("{prefix}_{}_t", snake(&m.name)),
            )
        });
        ClassGen {
            b,
            event_type: format!("{prefix}_event_t"),
            prefix,
            regs,
            state,
        }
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

    fn status_type(&self) -> String {
        format!("{}_status_t", self.prefix)
    }

    /// The status literal of an outcome, named in
    /// `model/targets/systemverilog.tuml`.
    fn status(&self, o: Outcome) -> String {
        self.status_named(&targets::status(targets::systemverilog(), o).name)
    }

    fn status_named(&self, name: &str) -> String {
        format!("{}_{name}", self.prefix.to_ascii_uppercase())
    }

    /// A name from the package, qualified: modules do not import it (some
    /// synthesis tools do not support imports).
    fn q(&self, name: String) -> String {
        format!("{}_pkg::{name}", self.prefix)
    }

    fn qs(&self, o: Outcome) -> String {
        self.q(self.status(o))
    }

    fn qsl(&self, c: &ClassGen<'_>, id: &str) -> String {
        self.q(c.state_literal(id))
    }

    fn qel(&self, c: &ClassGen<'_>, e: Option<&Event<'_>>) -> String {
        self.q(c.event_literal(e))
    }

    /// Every name is generated once: package items, modules, and the ports
    /// and signals of each module.
    fn check_unique(&self) -> Result<(), CartridgeError> {
        let mut seen = BTreeSet::new();
        let add = |seen: &mut BTreeSet<String>, name: String, element: &str| {
            if seen.insert(name.clone()) {
                Ok(())
            } else {
                Err(unsupported(
                    element,
                    format!(
                        "the generated SystemVerilog name `{name}` is used twice; rename an element"
                    ),
                ))
            }
        };
        add(&mut seen, format!("{}_pkg", self.prefix), &self.model.name)?;
        add(&mut seen, self.status_type(), &self.model.name)?;
        for st in &targets::systemverilog().statuses {
            add(&mut seen, self.status_named(&st.name), &self.model.name)?;
        }
        for e in &self.model.enums {
            add(&mut seen, self.enum_type(&e.id), &e.id)?;
            for l in &e.literals {
                add(
                    &mut seen,
                    self.enum_literal(&l.id).unwrap_or_default(),
                    &l.id,
                )?;
            }
        }
        for c in &self.classes {
            let id = &c.b.class.id;
            add(&mut seen, c.prefix.clone(), id)?;
            if let Some(m) = c.b.machine {
                add(&mut seen, c.state.as_ref().unwrap().1.clone(), &m.id)?;
                for st in &m.states {
                    add(&mut seen, c.state_literal(&st.id), &st.id)?;
                }
                add(&mut seen, c.event_type.clone(), &m.id)?;
                add(&mut seen, c.event_literal(None), &m.id)?;
                for e in &c.b.events {
                    add(&mut seen, c.event_literal(Some(e)), &e.transitions[0].id)?;
                }
            }
            // Names inside the module.
            let mut local = BTreeSet::new();
            for r in &c.regs {
                add(&mut local, r.name.clone(), &r.attr.id)?;
                add(&mut local, format!("{}_d", r.name), &r.attr.id)?;
            }
            if let Some((name, _)) = &c.state {
                add(&mut local, name.clone(), id)?;
                add(&mut local, format!("{name}_d"), id)?;
            }
            for e in &c.b.events {
                for p in e.params {
                    add(&mut local, c.param_port(e, p), &e.transitions[0].id)?;
                }
            }
            for q in self.class_queries(c) {
                add(&mut local, query_name(q), &q.query.id)?;
                add(
                    &mut local,
                    format!("{}_out_of_range", query_name(q)),
                    &q.query.id,
                )?;
                for p in &q.query.params {
                    add(&mut local, query_port(q, &p.name), &q.query.id)?;
                }
            }
        }
        Ok(())
    }

    fn header_comment(&self) -> String {
        format!(
            "// @generated by qed cartridge `verilog` from the model `{}`, version {}.\n// Do not edit: change the model, then run `qed gen hardware --model ...`.\n",
            self.model.name, self.model.version
        )
    }

    fn package(&self) -> String {
        let mut s = self.header_comment();
        if let Some(d) = &self.model.description {
            s.push_str("//\n");
            s.push_str(&comment(d, ""));
        }
        s.push_str(&format!("\npackage {}_pkg;\n", self.prefix));

        s.push_str("\n    // The result of the last event.\n");
        let statuses = &targets::systemverilog().statuses;
        s.push_str(&format!(
            "    typedef enum logic [{}:0] {{\n",
            enum_bits(statuses.len()) - 1
        ));
        for (i, st) in statuses.iter().enumerate() {
            let sep = if i + 1 < statuses.len() { "," } else { "" };
            s.push_str(&format!(
                "        {}{sep} // {}\n",
                self.status_named(&st.name),
                st.description
            ));
        }
        s.push_str(&format!("    }} {};\n", self.status_type()));

        for e in &self.model.enums {
            s.push('\n');
            s.push_str(&comment(
                &format!(
                    "{}\nModel element `{}`.",
                    e.description.as_deref().unwrap_or(&e.name),
                    e.id
                ),
                "    ",
            ));
            let names: Vec<String> = e
                .literals
                .iter()
                .map(|l| self.enum_literal(&l.id).unwrap_or_default())
                .collect();
            s.push_str(&enum_decl(&names, &self.enum_type(&e.id)));
        }

        for c in &self.classes {
            let Some(m) = c.b.machine else { continue };
            s.push('\n');
            s.push_str(&comment(
                &format!(
                    "{}\nModel element `{}`.",
                    m.description
                        .clone()
                        .unwrap_or_else(|| format!("The states of {} {}.", m.name, c.b.class.name)),
                    m.id
                ),
                "    ",
            ));
            let states: Vec<String> = m.states.iter().map(|st| c.state_literal(&st.id)).collect();
            s.push_str(&enum_decl(&states, &c.state.as_ref().unwrap().1));
            s.push_str(&format!(
                "\n    // The events of {}: at most one per clock cycle.\n",
                c.b.class.name
            ));
            let mut events = vec![c.event_literal(None)];
            events.extend(c.b.events.iter().map(|e| c.event_literal(Some(e))));
            s.push_str(&enum_decl(&events, &c.event_type));
        }
        s.push_str(&format!("\nendpackage : {}_pkg\n", self.prefix));
        s
    }

    /// An expression in 32-bit signed arithmetic: its text, its type, and
    /// whether it is a single operand. `suffix` selects the registers (``)
    /// or the next values (`_d`).
    fn expr(
        &self,
        c: &ClassGen<'_>,
        e: Option<&Event<'_>>,
        element: &str,
        x: &Value,
        suffix: &str,
    ) -> Result<(String, Ty, bool), CartridgeError> {
        let operand = |r: (String, Ty, bool)| {
            if r.2 { r.0 } else { format!("({})", r.0) }
        };
        Ok(match x {
            Value::Constant { value } => {
                let (t, atomic) = lit32(*value);
                (t, Ty::Int, atomic)
            }
            Value::Truth { value } => (
                if *value { "1'b1" } else { "1'b0" }.to_string(),
                Ty::Bool,
                true,
            ),
            Value::Literal { literal } => {
                let l = self
                    .enum_literal(literal)
                    .map(|l| self.q(l))
                    .ok_or_else(|| unsupported(element, format!("unknown value {literal}")))?;
                let owner = literal.rsplit_once('.').map_or("", |p| p.0).to_string();
                (l, Ty::Enum(owner), true)
            }
            Value::Field { attribute: attr } => {
                read_reg(c.reg(&Role::Value, attr, element)?, suffix)
            }
            // Lists are unrolled (`model/targets/systemverilog.tuml`): a
            // count register and one register per position.
            Value::Count { list } => read_reg(
                c.reg(&Role::Count { list: list.clone() }, list, element)?,
                suffix,
            ),
            Value::Element { list, position } => read_reg(
                c.reg(
                    &Role::Slot {
                        list: list.clone(),
                        position: *position,
                    },
                    list,
                    element,
                )?,
                suffix,
            ),
            Value::Choice {
                condition,
                chosen,
                other,
            } => {
                let k = self.expr(c, e, element, condition, suffix)?;
                let a = self.expr(c, e, element, chosen, suffix)?;
                let b = self.expr(c, e, element, other, suffix)?;
                if k.1 != Ty::Bool || a.1 != b.1 {
                    return Err(unsupported(element, "a choice between values of two types"));
                }
                (
                    format!("({} ? {} : {})", operand(k), operand(a.clone()), operand(b)),
                    a.1,
                    true,
                )
            }
            // In a postcondition, printed on the next values (`_d`): the
            // value before the event is the register.
            Value::Earlier { attribute } => self.expr(
                c,
                e,
                element,
                &Value::Field {
                    attribute: attribute.clone(),
                },
                "",
            )?,
            Value::Name { name } if self.names.borrow().iter().any(|(n, _, _)| n == name) => {
                let names = self.names.borrow();
                let (_, port, t) = names.iter().find(|(n, _, _)| n == name).unwrap();
                (port.clone(), t.clone(), true)
            }
            Value::Name { name } => {
                let e = e.ok_or_else(|| unsupported(element, "a parameter outside an event"))?;
                let (i, p) = e
                    .params
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.name == *name)
                    .ok_or_else(|| unsupported(element, format!("unknown parameter {name}")))?;
                (c.param_port(e, p), ty(&e.kinds[i]), true)
            }
            Value::Unary {
                operator: op,
                operand: inner,
            } => {
                let r = self.expr(c, e, element, inner, suffix)?;
                let t = r.1.clone();
                match op {
                    Operator::Not => (format!("!{}", operand(r)), Ty::Bool, false),
                    Operator::Neg => (format!("-{}", operand(r)), t, false),
                    _ => return Err(unsupported(element, format!("{op:?} on one value"))),
                }
            }
            Value::Binary {
                operator: op,
                left: lhs,
                right: rhs,
            } => {
                let l = self.expr(c, e, element, lhs, suffix)?;
                let r = self.expr(c, e, element, rhs, suffix)?;
                let (sym, t) = match op {
                    Operator::Add => ("+", Ty::Int),
                    Operator::Sub => ("-", Ty::Int),
                    Operator::Mul => ("*", Ty::Int),
                    Operator::Eq => ("==", Ty::Bool),
                    Operator::Ne => ("!=", Ty::Bool),
                    Operator::Lt => ("<", Ty::Bool),
                    Operator::Le => ("<=", Ty::Bool),
                    Operator::Gt => (">", Ty::Bool),
                    Operator::Ge => (">=", Ty::Bool),
                    Operator::And => ("&&", Ty::Bool),
                    Operator::Or => ("||", Ty::Bool),
                    Operator::Not | Operator::Neg => {
                        return Err(unsupported(element, format!("{op:?} on two values")));
                    }
                };
                (format!("{} {sym} {}", operand(l), operand(r)), t, false)
            }
            Value::Total { .. }
            | Value::Pick { .. }
            | Value::Exists { .. }
            | Value::ForAll { .. }
            | Value::Loop { .. } => {
                return Err(unsupported(
                    element,
                    "a list read without being unrolled (`model/targets/systemverilog.tuml` unrolls lists)",
                ));
            }
            Value::Length { .. } | Value::Contains { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on hardware targets yet",
                ));
            }
            Value::Fraction { .. } | Value::Text { .. } => {
                return Err(unsupported(
                    element,
                    "decimals and text are not supported on hardware targets",
                ));
            }
        })
    }

    /// The range checks of the registers (``) or next values (`_d`), without
    /// the bounds the register width already guarantees.
    fn range_checks(&self, c: &ClassGen<'_>, suffix: &str) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for r in &c.regs {
            let Kind::IntKind { range } = &r.kind else {
                continue;
            };
            let read = if r.signed {
                format!("32'({}{suffix})", r.name)
            } else {
                format!("$signed(32'({}{suffix}))", r.name)
            };
            let mut checks = Vec::new();
            if range.min > r.lo {
                checks.push(format!("({read} >= {})", lit32(range.min).0));
            }
            if range.max < r.hi {
                checks.push(format!("({read} <= {})", lit32(range.max).0));
            }
            if checks.is_empty() {
                continue;
            }
            let (check, note) = match &r.role {
                Role::Value => (checks.join(" && "), r.attr.id.clone()),
                Role::Count { .. } => (checks.join(" && "), format!("the number of {}", r.attr.id)),
                // A position beyond the count holds nothing.
                Role::Slot { list, position } => {
                    let count = c
                        .regs
                        .iter()
                        .find(|x| x.role == Role::Count { list: list.clone() })
                        .expect("a list has a count");
                    (
                        format!(
                            "(({} <= {}) || ({}))",
                            read_reg(count, suffix).0,
                            lit32(*position).0,
                            checks.join(" && ")
                        ),
                        format!("each value of {}", r.attr.id),
                    )
                }
            };
            out.push((
                check,
                r.name.clone(),
                format!(
                    "{note}: from {} to {}",
                    words_num(range.min),
                    words_num(range.max)
                ),
            ));
        }
        out
    }

    fn rule_checks(
        &self,
        c: &ClassGen<'_>,
        suffix: &str,
    ) -> Result<Vec<(String, String)>, CartridgeError> {
        let mut out = Vec::new();
        for inv in &c.b.class.invariants {
            let v = rewrite::value(self.model, targets::systemverilog(), &lower(&inv.expr));
            let (text, t, _) = self.expr(c, None, &inv.id, &v, suffix)?;
            if t != Ty::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            out.push((text, format!("{}: rule \"{}\"", inv.id, words(&inv.name))));
        }
        Ok(out)
    }

    fn module(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let cls = c.b.class;
        let mut s = self.header_comment();
        s.push_str("//\n");
        s.push_str(&comment(
            &format!(
                "{}\nModel element `{}`.",
                cls.description
                    .clone()
                    .unwrap_or_else(|| format!("A {}.", cls.name)),
                cls.id
            ),
            "",
        ));

        // Ports
        let mut ports: Vec<(String, Option<String>)> = vec![
            ("input  logic clk".into(), None),
            (
                "input  logic rst".into(),
                Some("synchronous, active high: every value to its initial value".into()),
            ),
        ];
        if c.state.is_some() {
            ports.push((
                format!("input  {} ev", self.q(c.event_type.clone())),
                Some("the event of this cycle".into()),
            ));
            for e in &c.b.events {
                for p in e.params {
                    let range = p.range.as_ref().map_or(String::new(), |r| {
                        format!(", from {} to {}", words_num(r.min), words_num(r.max))
                    });
                    ports.push((
                        format!("input  {} {}", self.param_decl(p), c.param_port(e, p)),
                        Some(format!("{} of `{}`{range}", words(&p.name), words(&e.name))),
                    ));
                }
            }
        }
        for q in self.class_queries(c) {
            for p in &q.query.params {
                let range = p.range.as_ref().map_or(String::new(), |r| {
                    format!(", from {} to {}", words_num(r.min), words_num(r.max))
                });
                ports.push((
                    format!("input  {} {}", self.param_decl(p), query_port(q, &p.name)),
                    Some(format!(
                        "{} of the query `{}`{range}",
                        words(&p.name),
                        words(&q.query.name)
                    )),
                ));
            }
        }
        for r in &c.regs {
            let mut note = match &r.role {
                Role::Value => r
                    .attr
                    .description
                    .as_deref()
                    .map(|d| doc::lines(d).next().unwrap_or_default().to_string()),
                Role::Count { .. } => Some(format!("the number of the {}", words(&r.attr.name))),
                Role::Slot { position, .. } => Some(format!(
                    "position {position} of the {}, held when the count is above {position}",
                    words(&r.attr.name)
                )),
            };
            if let Kind::IntKind { range } = &r.kind {
                let text = format!("from {} to {}", words_num(range.min), words_num(range.max));
                note = Some(match note {
                    Some(n) if !n.is_empty() => format!("{n} ({text})"),
                    _ => text,
                });
            }
            ports.push((format!("output {} {}", r.decl, r.name), note));
        }
        if let Some((name, t)) = &c.state {
            ports.push((format!("output {} {name}", self.q(t.clone())), None));
        }
        for q in self.class_queries(c) {
            let n = capacity(c, q.list);
            ports.push((
                format!("output logic [{}:0] {}", n - 1, query_name(q)),
                Some(format!(
                    "query `{}`: bit i is set when position i of the {} is selected",
                    words(&q.query.name),
                    words(
                        c.b.values
                            .iter()
                            .find(|v| v.attr.id == q.list)
                            .map_or(q.list, |v| v.attr.name.as_str())
                    )
                )),
            ));
            if q.query.params.iter().any(|p| p.range.is_some()) {
                ports.push((
                    format!("output logic {}_out_of_range", query_name(q)),
                    Some(
                        "a parameter of the query is outside its range: nothing is selected".into(),
                    ),
                ));
            }
        }
        ports.push((
            format!("output {} status", self.q(self.status_type())),
            Some("the result of the last event".into()),
        ));
        s.push_str(&format!("module {} (\n", c.prefix));
        for (i, (decl, note)) in ports.iter().enumerate() {
            let sep = if i + 1 < ports.len() { "," } else { "" };
            match note {
                Some(n) => s.push_str(&format!("    {decl}{sep} // {n}\n")),
                None => s.push_str(&format!("    {decl}{sep}\n")),
            }
        }
        s.push_str(");\n");

        // Next values
        s.push_str("\n    // Next values: the result of this cycle's event.\n");
        for r in &c.regs {
            s.push_str(&format!("    {} {}_d;\n", r.decl, r.name));
        }
        if let Some((name, t)) = &c.state {
            s.push_str(&format!("    {} {name}_d;\n", self.q(t.clone())));
        }
        s.push_str(&format!(
            "    {} status_d;\n    logic accepted;\n    logic rules_ok;\n",
            self.q(self.status_type())
        ));
        if c.state.is_some() {
            s.push_str(&format!(
                "`ifdef FORMAL\n    // The transition taken in this cycle (0: none), for the covers.\n    logic [{}:0] f_transition;\n`endif\n",
                c.transition_bits() - 1
            ));
        }

        s.push_str("\n    always_comb begin\n");
        for r in &c.regs {
            s.push_str(&format!("        {0}_d = {0};\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("        {name}_d = {name};\n"));
        }
        s.push_str("        status_d = status;\n        accepted = 1'b0;\n");
        if c.state.is_some() {
            s.push_str(&format!(
                "`ifdef FORMAL\n        f_transition = {}'d0;\n`endif\n",
                c.transition_bits()
            ));
            s.push_str(&self.events(c)?);
        }

        // Rules on the result
        s.push_str("        // The ranges and rules of the model must hold on the result.\n");
        s.push_str("        rules_ok = 1'b1;\n");
        for (check, _, note) in self.range_checks(c, "_d") {
            s.push_str(&format!(
                "        // {note}\n        rules_ok = rules_ok && {check};\n"
            ));
        }
        for (check, note) in self.rule_checks(c, "_d")? {
            s.push_str(&format!(
                "        // {note}\n        rules_ok = rules_ok && ({check});\n"
            ));
        }
        s.push_str("        if (accepted && !rules_ok) begin\n");
        for r in &c.regs {
            s.push_str(&format!("            {0}_d = {0};\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("            {name}_d = {name};\n"));
        }
        s.push_str(&format!(
            "            status_d = {};\n        end\n    end\n",
            self.qs(Outcome::RuleBroken)
        ));

        s.push_str(&self.query_logic(c)?);

        // Registers
        s.push_str("\n    always_ff @(posedge clk) begin\n        if (rst) begin\n");
        for r in &c.regs {
            s.push_str(&format!(
                "            {} <= {};\n",
                r.name,
                self.initial(c, r)?
            ));
        }
        if let Some((name, _)) = &c.state {
            let m = c.b.machine.unwrap();
            s.push_str(&format!(
                "            {name} <= {};\n",
                self.qsl(c, &m.initial)
            ));
        }
        s.push_str(&format!(
            "            status <= {};\n        end else begin\n",
            self.qs(Outcome::Ok)
        ));
        for r in &c.regs {
            s.push_str(&format!("            {0} <= {0}_d;\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("            {name} <= {name}_d;\n"));
        }
        s.push_str("            status <= status_d;\n        end\n    end\n");

        // Assertions
        let ranges = self.range_checks(c, "");
        let rules = self.rule_checks(c, "")?;
        s.push_str(&self.formal(c, &ranges, &rules)?);
        if !ranges.is_empty() || !rules.is_empty() {
            s.push_str(
                "`else\n`ifndef SYNTHESIS\n    // The ranges and rules hold in every cycle after reset (the gate proves\n    // it for the model; these check the design in simulation).\n",
            );
            for (check, name, note) in &ranges {
                s.push_str(&format!(
                    "    // {note}\n    {name}_in_range: assert property (@(posedge clk) disable iff (rst) {check});\n"
                ));
            }
            for ((check, note), inv) in rules.iter().zip(&cls.invariants) {
                s.push_str(&format!(
                    "    // {note}\n    rule_{}: assert property (@(posedge clk) disable iff (rst) ({check}));\n",
                    snake(&inv.name)
                ));
            }
            s.push_str("`endif\n");
        }
        s.push_str("`endif\n");
        s.push_str(&format!("\nendmodule : {}\n", c.prefix));
        Ok(s)
    }

    /// The formal section (`ifdef FORMAL`, read by Yosys for
    /// `scripts/check-formal.sh`): from reset, for every input sequence,
    /// the ranges, the rules and the encodings of enumerated registers hold
    /// (proved by k-induction), and every transition can happen and is kept.
    /// The casts that narrow a value to its register are checked where they
    /// are made, in the events.
    fn formal(
        &self,
        c: &ClassGen<'_>,
        ranges: &[(String, String, String)],
        rules: &[(String, String)],
    ) -> Result<String, CartridgeError> {
        let mut s = String::from(
            "\n`ifdef FORMAL\n    // Formal verification (scripts/check-formal.sh): every run starts in\n    // reset, then any input may come in any cycle.\n    initial assume (rst);\n",
        );
        // Enumerated inputs hold one of their values (their ports are typed).
        let mut assumes = Vec::new();
        for e in &c.b.events {
            for p in e.params {
                if let qed_model::ir::TypeRef::EnumTypeRef { target } = &p.r#type {
                    if let Some(last) = self.last_literal(target) {
                        assumes.push(format!("{} <= {last}", c.param_port(e, p)));
                    }
                }
            }
        }
        let mut valid = Vec::new();
        for r in &c.regs {
            if let Kind::EnumKind { enumeration } = &r.kind {
                if let Some(last) = self.last_literal(enumeration) {
                    valid.push((format!("{} <= {last}", r.name), r.attr.id.clone()));
                }
            }
        }
        if let (Some((name, _)), Some(m)) = (&c.state, c.b.machine) {
            if !m.states.len().is_power_of_two() {
                let last = m.states.last().expect("a state machine has states");
                valid.push((format!("{name} <= {}", self.qsl(c, &last.id)), m.id.clone()));
            }
        }
        let statuses = &targets::systemverilog().statuses;
        if !statuses.len().is_power_of_two() {
            let last = statuses.last().expect("the target has statuses");
            valid.push((
                format!("status <= {}", self.q(self.status_named(&last.name))),
                "the status".to_string(),
            ));
        }
        s.push_str("    always_comb begin\n");
        for a in &assumes {
            s.push_str(&format!("        assume ({a});\n"));
        }
        s.push_str("        if (!rst) begin\n");
        for (check, _, note) in ranges {
            s.push_str(&format!("            assert ({check}); // {note}\n"));
        }
        for (check, note) in rules {
            s.push_str(&format!("            assert ({check}); // {note}\n"));
        }
        for (check, note) in &valid {
            s.push_str(&format!(
                "            assert ({check}); // {note}: a declared value\n"
            ));
        }
        s.push_str("        end\n    end\n");
        if c.state.is_some() {
            s.push_str(
                "    // Every transition can happen, and is kept (no rule undoes it).\n    always_comb begin\n        if (!rst && accepted && rules_ok) begin\n",
            );
            let bits = c.transition_bits();
            let mut k = 0;
            for e in &c.b.events {
                for t in &e.transitions {
                    k += 1;
                    s.push_str(&format!(
                        "            cover (f_transition == {bits}'d{k}); // {}\n",
                        t.id
                    ));
                }
            }
            s.push_str("        end\n    end\n");
            // Postconditions: when a transition is taken, the next values
            // (`_d`) and the registers (the values before the event) meet
            // its `afterwards …`. The gate proved it of the model.
            let mut posts = Vec::new();
            let mut k = 0;
            let procedures = self
                .machines
                .iter()
                .find(|m| m.class == c.b.class.id)
                .map_or(&[][..], |m| &m.procedures[..]);
            for (e, p) in c.b.events.iter().zip(procedures) {
                for b in &p.branches {
                    k += 1;
                    if let Some(post) = &b.afterwards {
                        let (text, _, _) = self.expr(c, Some(e), &b.transition, post, "_d")?;
                        posts.push(format!(
                            "            if (f_transition == {bits}'d{k}) assert ({text}); // {}: afterwards\n",
                            b.transition
                        ));
                    }
                }
            }
            if !posts.is_empty() {
                s.push_str(
                    "    // Postconditions of transitions, on the values they leave.\n    always_comb begin\n        if (!rst && accepted && rules_ok) begin\n",
                );
                s.push_str(&posts.concat());
                s.push_str("        end\n    end\n");
            }
        }
        Ok(s)
    }

    /// The last value of an enumeration, qualified, when the type's width
    /// also holds undeclared values.
    fn last_literal(&self, enumeration: &str) -> Option<String> {
        let e = self.model.enums.iter().find(|e| e.id == enumeration)?;
        if e.literals.len().is_power_of_two() {
            return None;
        }
        let last = e.literals.last()?;
        Some(self.q(self.enum_literal(&last.id)?))
    }

    fn initial(&self, c: &ClassGen<'_>, r: &Reg<'_>) -> Result<String, CartridgeError> {
        let id = &r.attr.id;
        let _ = c;
        // A list starts empty; its positions hold nothing until added.
        if r.role != Role::Value {
            return Ok(match &r.kind {
                Kind::IntKind { .. } => lit_w(0, r.width, r.signed),
                Kind::BoolKind => "1'b0".to_string(),
                Kind::EnumKind { enumeration } => self
                    .model
                    .enums
                    .iter()
                    .find(|e| e.id == *enumeration)
                    .and_then(|e| e.literals.first())
                    .and_then(|l| self.enum_literal(&l.id))
                    .map(|l| self.q(l))
                    .ok_or_else(|| unsupported(id, "an enumeration without values"))?,
            });
        }
        let Some(initial) = r.initial else {
            return Err(unsupported(&r.attr.id, "a value without an initial value"));
        };
        Ok(match (initial, &r.kind) {
            (Expr::IntLit { value }, Kind::IntKind { .. }) => lit_w(*value, r.width, r.signed),
            (Expr::BoolLit { value }, Kind::BoolKind) => {
                if *value { "1'b1" } else { "1'b0" }.to_string()
            }
            (Expr::EnumLit { literal }, Kind::EnumKind { .. }) => self
                .enum_literal(literal)
                .map(|l| self.q(l))
                .ok_or_else(|| unsupported(id, "the initial value is not a known literal"))?,
            _ => return Err(unsupported(id, "the initial value does not match the type")),
        })
    }

    /// The declaration of a parameter's input port.
    fn param_decl(&self, p: &Parameter) -> String {
        match &p.r#type {
            qed_model::ir::TypeRef::EnumTypeRef { target } => self.q(self.enum_type(target)),
            qed_model::ir::TypeRef::PrimTypeRef {
                prim: qed_model::ir::PrimType::Bool,
            } => "logic".to_string(),
            _ => "logic signed [31:0]".to_string(),
        }
    }

    /// The queries of a class's lists.
    fn class_queries<'q>(&'q self, c: &ClassGen<'_>) -> impl Iterator<Item = &'q BoundedQuery<'a>> {
        let id = c.b.class.id.clone();
        self.queries.iter().filter(move |q| q.class == id)
    }

    /// Queries, answered from the registers in the same cycle: for each
    /// position of the list, whether it is held and meets the condition
    /// (`model/targets/systemverilog.tuml` unrolls lists).
    fn query_logic(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let mut s = String::new();
        let caps = rewrite::capacities(self.model);
        for q in self.class_queries(c) {
            let name = query_name(q);
            s.push_str(&format!(
                "\n    // Query `{}` ({}).\n    always_comb begin\n",
                words(&q.query.name),
                q.query.id
            ));
            *self.names.borrow_mut() = q
                .query
                .params
                .iter()
                .zip(&q.kinds)
                .map(|(p, k)| (p.name.clone(), query_port(q, &p.name), ty(k)))
                .collect();
            let mut checks = Vec::new();
            for p in &q.query.params {
                let Some(r) = &p.range else { continue };
                let port = query_port(q, &p.name);
                if r.min > INT32_MIN {
                    checks.push(format!("({port} < {})", lit32(r.min).0));
                }
                if r.max < INT32_MAX {
                    checks.push(format!("({port} > {})", lit32(r.max).0));
                }
            }
            let guard = if checks.is_empty() {
                String::new()
            } else {
                s.push_str(&format!(
                    "        {name}_out_of_range = {};\n",
                    checks.join(" || ")
                ));
                format!("!{name}_out_of_range && ")
            };
            let condition = q.query.condition.as_ref().map(lower);
            let selected = rewrite::selection(
                &caps,
                q.list,
                q.query.element.as_deref().unwrap_or_default(),
                condition.as_ref(),
            );
            for (i, v) in selected.iter().enumerate() {
                let printed = self.expr(c, None, &q.query.id, v, "");
                let (text, t, _) = match printed {
                    Ok(x) => x,
                    Err(e) => {
                        self.names.borrow_mut().clear();
                        return Err(e);
                    }
                };
                if t != Ty::Bool {
                    self.names.borrow_mut().clear();
                    return Err(unsupported(&q.query.id, "a condition is true or false"));
                }
                s.push_str(&format!("        {name}[{i}] = {guard}({text});\n"));
            }
            self.names.borrow_mut().clear();
            s.push_str("    end\n");
        }
        Ok(s)
    }

    /// `<register>_d = <value>;`, with, for an integer narrowed to its
    /// register, the formal check that the cast loses nothing (the gate
    /// proved the value fits).
    fn assign(
        &self,
        c: &ClassGen<'_>,
        e: &Event<'_>,
        id: &str,
        r: &Reg<'_>,
        v: &Value,
        indent: &str,
    ) -> Result<String, CartridgeError> {
        if let (Value::Constant { value }, Kind::IntKind { .. }) = (v, &r.kind) {
            return Ok(format!(
                "{indent}{}_d = {};\n",
                r.name,
                lit_w(*value, r.width, r.signed)
            ));
        }
        let (text, vt, _) = self.expr(c, Some(e), id, v, "")?;
        if vt != ty(&r.kind) {
            return Err(unsupported(
                id,
                "the value does not have the attribute's type",
            ));
        }
        if vt != Ty::Int {
            return Ok(format!("{indent}{}_d = {text};\n", r.name));
        }
        Ok(format!(
            "{indent}{}_d = {}'({text});\n`ifdef FORMAL\n{indent}if (!rst) assert ({} == ({text})); // the value fits {}\n`endif\n",
            r.name,
            r.width,
            read_reg(r, "_d").0,
            r.name
        ))
    }

    /// The `case` over the events of this cycle.
    fn events(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let m = c.b.machine.unwrap();
        let state = &c.state.as_ref().unwrap().0;
        let mut s = String::from("        case (ev)\n");
        let bits = c.transition_bits();
        let mut k = 0;
        let procedures = self
            .machines
            .iter()
            .find(|m| m.class == c.b.class.id)
            .map_or(&[][..], |m| &m.procedures[..]);
        for (e, p) in c.b.events.iter().zip(procedures) {
            s.push_str(&format!("            {}: begin\n", self.qel(c, Some(e))));
            let mut first = true;
            let mut open = |s: &mut String, cond: &str| {
                s.push_str(&format!(
                    "                {}if ({cond}) begin\n",
                    if first { "" } else { "end else " }
                ));
                first = false;
            };
            let mut range_checks = Vec::new();
            for (param, a) in e.params.iter().zip(&p.arguments) {
                let Some(r) = &a.range else { continue };
                let port = c.param_port(e, param);
                if r.min > INT32_MIN {
                    range_checks.push(format!("({port} < {})", lit32(r.min).0));
                }
                if r.max < INT32_MAX {
                    range_checks.push(format!("({port} > {})", lit32(r.max).0));
                }
            }
            if !range_checks.is_empty() {
                open(&mut s, &range_checks.join(" || "));
                s.push_str(&format!(
                    "                    status_d = {};\n",
                    self.qs(Outcome::OutOfRange)
                ));
            }
            for b in &p.branches {
                let id = &b.transition;
                if !b.updates.is_empty() {
                    return Err(unsupported(
                        id,
                        "a list changed without being unrolled (`model/targets/systemverilog.tuml` unrolls lists)",
                    ));
                }
                if !b.calls.is_empty() {
                    return Err(unsupported(
                        id,
                        "operations are not supported on hardware targets yet",
                    ));
                }
                let in_source = format!("({state} == {})", self.qsl(c, &b.source));
                let cond = match (&b.condition, b.guarded) {
                    (Some(g), true) => {
                        let (text, gt, _) = self.expr(c, Some(e), id, g, "")?;
                        if gt != Ty::Bool {
                            return Err(unsupported(id, "a condition is true or false"));
                        }
                        format!("{in_source} && ({text})")
                    }
                    _ => in_source,
                };
                open(&mut s, &cond);
                s.push_str(&format!("                    // {id}\n"));
                for a in &b.writes {
                    let r = c.reg(&Role::Value, &a.attribute, id)?;
                    s.push_str(&self.assign(c, e, id, r, &a.value, "                    ")?);
                }
                // Lists, unrolled: positions, then the count.
                for st in &b.stores {
                    let role = match st.position {
                        Some(position) => Role::Slot {
                            list: st.list.clone(),
                            position,
                        },
                        None => Role::Count {
                            list: st.list.clone(),
                        },
                    };
                    let r = c.reg(&role, &st.list, id)?;
                    match &st.when {
                        None => s.push_str(&self.assign(
                            c,
                            e,
                            id,
                            r,
                            &st.value,
                            "                    ",
                        )?),
                        Some(w) => {
                            let (text, wt, _) = self.expr(c, Some(e), id, w, "")?;
                            if wt != Ty::Bool {
                                return Err(unsupported(id, "a condition is true or false"));
                            }
                            s.push_str(&format!("                    if ({text}) begin\n"));
                            s.push_str(&self.assign(
                                c,
                                e,
                                id,
                                r,
                                &st.value,
                                "                        ",
                            )?);
                            s.push_str("                    end\n");
                        }
                    }
                }
                k += 1;
                s.push_str(&format!(
                    "                    {state}_d = {};\n                    status_d = {};\n                    accepted = 1'b1;\n`ifdef FORMAL\n                    f_transition = {bits}'d{k};\n`endif\n",
                    self.qsl(c, &b.target),
                    self.qs(Outcome::Ok)
                ));
            }
            for source in &p.refused {
                open(&mut s, &format!("{state} == {}", self.qsl(c, source)));
                s.push_str(&format!(
                    "                    // {} in {}: no condition holds\n                    status_d = {};\n",
                    words(&e.name),
                    c.b.state_name(source),
                    self.qs(Outcome::Refused)
                ));
            }
            s.push_str(&format!(
                "                end else begin\n                    // {}: {} is not allowed in this state\n                    status_d = {};\n                end\n            end\n",
                m.id,
                words(&e.name),
                self.qs(Outcome::NotAllowed)
            ));
        }
        s.push_str("            default: begin\n                // No event: nothing changes.\n            end\n        endcase\n");
        Ok(s)
    }
}

fn enum_decl(names: &[String], ty: &str) -> String {
    let mut s = format!(
        "    typedef enum logic [{}:0] {{\n",
        enum_bits(names.len()) - 1
    );
    for (i, n) in names.iter().enumerate() {
        let sep = if i + 1 < names.len() { "," } else { "" };
        s.push_str(&format!("        {n}{sep}\n"));
    }
    s.push_str(&format!("    }} {ty};\n"));
    s
}
