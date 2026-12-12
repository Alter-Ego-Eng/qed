//! The `rust-no-std` cartridge: a `#![no_std]` Rust crate from the domain
//! model, for microcontrollers and as the core of WebAssembly components.
//!
//! - No heap, no `unsafe` (`#![forbid(unsafe_code)]`), no panics: every event
//!   returns `Result<(), Refusal>`.
//! - Fixed-width integer types chosen from the ranges; fields are private, so
//!   the ranges and rules can only change through events.
//! - Calculations in `i32`, which the gate proves cannot overflow
//!   (`R.Overflow`); results converted back with `TryFrom`, which the gate
//!   proves cannot fail (`R.EffectRange`): a failure would be refused as a
//!   broken rule, never a panic.
//! - An event works on a copy: effects read the values from before the
//!   event, the rules are checked on the copy, and the object changes only
//!   if they hold.
//! - Each branch carries the id of the transition it implements.
//! - A list (`list of at most N`) is a `List<T, N>`: an array and a length,
//!   with no heap; the gate proves that adding never exceeds the maximum
//!   (`R.ListFull`).
//!
//! The output is rustfmt- and clippy-clean.

use std::cell::RefCell;
use std::collections::BTreeSet;

use qed_cartridge_api::bounded::Range;
use qed_cartridge_api::bounded::{self, BoundedClass, Event, Kind, unsupported, words, words_num};
use qed_cartridge_api::procedure::{
    self, Branch, Invocation, Machine, Operator, Procedure, Value, lower,
};
use qed_cartridge_api::rust::{ident, idiom, int, pascal, snake};
use qed_cartridge_api::targets::{self, Outcome, Status, StorageType};
use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input, doc};
use qed_model::ir::{Expr, Model, Parameter};
use qed_model::target::Idiom;

pub struct RustNoStd;

impl Cartridge for RustNoStd {
    fn id(&self) -> &'static str {
        "rust-no-std"
    }
    fn version(&self) -> &'static str {
        "0.1.0"
    }
    fn profiles(&self) -> &'static [&'static str] {
        &["embedded", "wasm"]
    }
    fn generate(&self, input: &Input<'_>, out: &mut Emitter) -> Result<(), CartridgeError> {
        let core = Core::new(input.model)?;
        out.emit("Cargo.toml", core.cargo_toml())?;
        out.emit(".gitignore", "/target\n/Cargo.lock\n")?;
        out.emit("src/lib.rs", core.lib_rs()?)?;
        Ok(())
    }
}

/// Longest line rustfmt allows by default.
const WIDTH: usize = 100;

/// Names the generated code declares itself.
const LOCALS: &[&str] = &["next", "self"];

/// The crate name of a model's core: `pump-model` (`pump_model` in code).
pub fn crate_name(model: &Model) -> String {
    format!("{}-model", snake(&model.name).replace('_', "-"))
}

/// The type that stores a range: the first type of `model/targets/rust.tuml`
/// that holds it. The bounded view keeps ranges within 32 bits, and the
/// target gate proves there is then always one (`choose_total`).
pub fn storage(r: &Range) -> &'static StorageType {
    targets::choose(targets::rust(), r).expect("the Rust target holds every 32-bit range")
}

/// The name of the type that stores a range (`u8`, `i16`, ...).
pub fn int_type(r: &Range) -> &'static str {
    &storage(r).name
}

/// A local name that does not hide the generated code's own names.
fn local(name: &str) -> String {
    let n = ident(&snake(name));
    if LOCALS.contains(&n.as_str()) {
        format!("{n}_value")
    } else {
        n
    }
}

/// The Rust type of a kind.
pub fn rust_type(model: &Model, k: &Kind) -> String {
    match k {
        Kind::IntKind { range: r } => int_type(r).to_string(),
        Kind::BoolKind => "bool".to_string(),
        Kind::EnumKind { enumeration: e } => pascal(
            model
                .enums
                .iter()
                .find(|x| x.id == *e)
                .map_or(e.as_str(), |x| x.name.as_str()),
        ),
    }
}

/// The type of a stored value: `List<T, N>` for a list.
pub fn value_type(model: &Model, v: &bounded::Value<'_>) -> String {
    match v.capacity {
        Some(n) => format!("List<{}, {n}>", rust_type(model, &v.kind)),
        None => rust_type(model, &v.kind),
    }
}

/// Type names in the crate: the class, its state enumeration, the model's
/// enumerations and `Refusal`.
pub fn state_type(c: &BoundedClass<'_>) -> Option<String> {
    c.machine
        .map(|m| format!("{}{}", pascal(&c.class.name), pascal(&m.name)))
}

/// Expression precedence, as Rust parses it.
const OR: u8 = 1;
const AND: u8 = 2;
const CMP: u8 = 3;
const ADD: u8 = 4;
const MUL: u8 = 5;
const UNARY: u8 = 6;
const ATOM: u8 = 7;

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

pub struct Core<'a> {
    model: &'a Model,
    classes: Vec<BoundedClass<'a>>,
    /// The operations the model calls: the methods of `Library`.
    bridges: Vec<bounded::Bridge<'a>>,
    /// The elements of the quantifiers being written, innermost last.
    scope: RefCell<Vec<(String, Ty)>>,
    /// What each event does (`model/transformations/procedures.tuml`).
    machines: Vec<Machine>,
    /// The queries of the model (step 24): methods giving iterators.
    queries: Vec<bounded::BoundedQuery<'a>>,
}

impl<'a> Core<'a> {
    pub fn new(model: &'a Model) -> Result<Core<'a>, CartridgeError> {
        let classes = bounded::classes(model, targets::rust())?;
        let bridges = bounded::bridges(model, targets::rust())?;
        let machines = procedure::procedures(model, targets::rust())?.machines;
        let queries = bounded::queries(model, targets::rust())?;
        let core = Core {
            model,
            classes,
            bridges,
            scope: RefCell::new(Vec::new()),
            machines,
            queries,
        };
        core.check_unique()?;
        Ok(core)
    }

    pub fn classes(&self) -> &[BoundedClass<'a>] {
        &self.classes
    }

    /// Every branch of the procedures of a class's events.
    fn branches(&self, c: &BoundedClass<'_>) -> impl Iterator<Item = &Branch> {
        self.machines
            .iter()
            .filter(move |m| m.class == c.class.id)
            .flat_map(|m| m.procedures.iter().flat_map(|p| p.branches.iter()))
    }

    fn check_unique(&self) -> Result<(), CartridgeError> {
        let mut types = BTreeSet::from(["Refusal".to_string()]);
        let mut add = |name: String, element: &str| {
            if types.insert(name.clone()) {
                Ok(())
            } else {
                Err(unsupported(
                    element,
                    format!(
                        "the generated Rust type `{name}` is declared twice; rename an element"
                    ),
                ))
            }
        };
        for e in &self.model.enums {
            add(pascal(&e.name), &e.id)?;
        }
        if let Some(b) = self.bridges.iter().find(|b| b.op.cases.is_empty()) {
            add("Library".to_string(), &b.op.id)?;
        }
        for c in &self.classes {
            add(pascal(&c.class.name), &c.class.id)?;
            if let Some(t) = state_type(c) {
                add(t, &c.class.id)?;
            }
            // Methods: getters, events and the generated ones.
            let mut methods = BTreeSet::from(["new", "rules_hold", "commit"].map(String::from));
            let mut method = |name: String, element: &str| {
                if methods.insert(name.clone()) {
                    Ok(())
                } else {
                    Err(unsupported(
                        element,
                        format!(
                            "the generated method `{name}` is declared twice; rename an element"
                        ),
                    ))
                }
            };
            for v in &c.values {
                method(ident(&snake(&v.attr.name)), &v.attr.id)?;
            }
            if let Some(m) = c.machine {
                method(ident(&snake(&m.name)), &m.id)?;
            }
            for e in &c.events {
                method(ident(&snake(&e.name)), &e.transitions[0].id)?;
            }
        }
        Ok(())
    }

    pub fn cargo_toml(&self) -> String {
        format!(
            "# @generated by qed cartridge `rust-no-std` from the model `{}`, version {}.\n\
             # Do not edit: change the model, then run `qed gen`.\n\
             [package]\n\
             name = \"{}\"\n\
             version = \"{}.0.0\"\n\
             edition = \"2024\"\n\
             publish = false\n\
             \n\
             # A project of its own, outside any enclosing workspace.\n\
             [workspace]\n",
            self.model.name,
            self.model.version,
            crate_name(self.model),
            self.model.version
        )
    }

    pub fn lib_rs(&self) -> Result<String, CartridgeError> {
        let mut s = format!(
            "// @generated by qed cartridge `rust-no-std` from the model `{}`, version {}.\n\
             // Do not edit: change the model, then run `qed gen`.\n",
            self.model.name, self.model.version
        );
        if let Some(d) = &self.model.description {
            s.push_str(&doc::rust(d, "").replace("///", "//!"));
            s.push_str("//!\n");
        }
        s.push_str(
            "//! No heap, no `unsafe`, no panics: every event returns `Result<(), Refusal>`.\n\
             //! The ranges and rules of the model always hold: the gate proves that no\n\
             //! event can break a range, and each event checks the rules on its result.\n\
             #![no_std]\n#![forbid(unsafe_code)]\n",
        );
        s.push_str(&refusal());
        if self.uses_fit()? {
            s.push_str(&format!(
                "\n/// A calculated value in its attribute's type. The gate proved that it fits\n/// (rule `R.EffectRange`); if it did not, the event would be refused as a\n/// broken rule, never panic.\nfn fit<T: TryFrom<i32>>(value: i32) -> Result<T, Refusal> {{\n    T::try_from(value).map_err(|_| Refusal::{})\n}}\n",
                refusal_name(Outcome::RuleBroken)
            ));
        }
        s.push_str(&self.list_type());
        for e in &self.model.enums {
            s.push('\n');
            s.push_str(&doc::rust(
                &format!(
                    "{}\n\nModel element `{}`.",
                    e.description.as_deref().unwrap_or(&e.name),
                    e.id
                ),
                "",
            ));
            s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
            s.push_str(&format!("pub enum {} {{\n", pascal(&e.name)));
            for l in &e.literals {
                if let Some(d) = &l.description {
                    s.push_str(&doc::rust(d, "    "));
                }
                s.push_str(&format!("    {},\n", pascal(&l.name)));
            }
            s.push_str("}\n");
        }
        s.push_str(&self.library());
        for b in &self.bridges {
            if !b.op.cases.is_empty() && bounded::is_called(self.model, &b.op.id) {
                s.push_str(&self.library_function(b)?);
            }
        }
        for c in &self.classes {
            s.push_str(&self.class(c)?);
        }
        Ok(s)
    }

    /// The type of an operation's parameter or result in `Library`.
    fn bridge_type(&self, k: &Kind) -> String {
        match k {
            Kind::IntKind { .. } => "i32".to_string(),
            other => rust_type(self.model, other),
        }
    }

    /// `Library`: the operations of the model, one method each, documented
    /// with their contracts; the integrator implements it with libraries.
    fn library(&self) -> String {
        if self.bridges.iter().all(|b| !b.op.cases.is_empty()) {
            return String::new();
        }
        let mut s = String::from(
            "\n/// The operations the model calls, known by their contracts: implement them\n\
             /// with the libraries of the target. Integers are passed as `i32`, within the\n\
             /// stated ranges; a result outside its contract breaks a rule, and the event\n\
             /// is refused.\npub trait Library {\n",
        );
        for (i, b) in self
            .bridges
            .iter()
            .filter(|b| b.op.cases.is_empty())
            .enumerate()
        {
            if i > 0 {
                s.push('\n');
            }
            let mut text =
                b.op.description
                    .clone()
                    .unwrap_or_else(|| format!("The operation `{}`.", words(&b.op.name)));
            text.push_str(&format!("\n\nModel element `{}`.", b.op.id));
            if !b.op.params.is_empty() {
                text.push('\n');
            }
            let mut params = vec!["&self".to_string()];
            for (p, k) in b.op.params.iter().zip(&b.kinds) {
                let name = local(&p.name);
                let ty = self.bridge_type(k);
                let mut line = format!("\n- `{name}`: ");
                if let Some(n) = p.capacity {
                    line.push_str(&format!("at most {n} values"));
                    if let Some(r) = &p.range {
                        line.push_str(&format!(
                            ", each from {} to {}",
                            words_num(r.min),
                            words_num(r.max)
                        ));
                    }
                    params.push(format!("{name}: impl Iterator<Item = {ty}>"));
                } else {
                    match &p.range {
                        Some(r) => line.push_str(&format!(
                            "from {} to {}",
                            words_num(r.min),
                            words_num(r.max)
                        )),
                        None => line.push_str("any value"),
                    }
                    params.push(format!("{name}: {ty}"));
                }
                line.push('.');
                text.push_str(&line);
            }
            let result = self.bridge_type(&b.result);
            let gives = match &b.op.result.range {
                Some(r) => format!("a value from {} to {}", words_num(r.min), words_num(r.max)),
                None => "a value".to_string(),
            };
            if b.op.refuses {
                text.push_str(&format!(
                    "\n\nGives {gives}, or `None` when it refuses (the event is then refused)."
                ));
            } else {
                text.push_str(&format!("\n\nGives {gives}."));
            }
            s.push_str(&doc::rust(&text, "    "));
            let ret = if b.op.refuses {
                format!(" -> Option<{result}>")
            } else {
                format!(" -> {result}")
            };
            s.push_str(&signature_end(
                4,
                &format!("fn {}", ident(&snake(&b.op.name))),
                &params,
                &ret,
                ";",
            ));
        }
        s.push_str("}\n");
        s
    }

    /// Whether any effect converts a calculation back to a stored type.
    fn uses_fit(&self) -> Result<bool, CartridgeError> {
        for c in &self.classes {
            for b in self.branches(c) {
                let values = b.writes.iter().map(|w| (&w.attribute, &w.value)).chain(
                    b.updates
                        .iter()
                        .filter_map(|u| u.value.as_ref().map(|v| (&u.list, v))),
                );
                for (target, value) in values {
                    let v = c.values.iter().find(|v| v.attr.id == *target);
                    if v.is_some_and(|v| matches!(v.kind, Kind::IntKind { .. }))
                        && !matches!(value, Value::Constant { .. })
                    {
                        return Ok(true);
                    }
                }
                // An integer result is stored with `fit`.
                if b.calls.iter().any(|call| {
                    c.values.iter().any(|v| {
                        v.attr.id == call.attribute && matches!(v.kind, Kind::IntKind { .. })
                    })
                }) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The list attribute an aggregate or quantifier reads.
    fn list<'c>(
        &self,
        c: &'c BoundedClass<'_>,
        element: &str,
        id: &str,
    ) -> Result<&'c bounded::Value<'c>, CartridgeError> {
        c.values
            .iter()
            .find(|v| v.attr.id == id && v.capacity.is_some())
            .ok_or_else(|| unsupported(element, format!("{id} is not a stored list")))
    }

    /// `List<T, N>`, with only the operations the model uses (so none is
    /// dead code), or nothing if the model has no list.
    fn list_type(&self) -> String {
        let lists = self
            .classes
            .iter()
            .any(|c| c.values.iter().any(|v| v.capacity.is_some()));
        if !lists {
            return String::new();
        }
        let uses = RefCell::new(BTreeSet::new());
        for c in &self.classes {
            let rules: Vec<Value> = c.class.invariants.iter().map(|i| lower(&i.expr)).collect();
            let mut values: Vec<&Value> = rules.iter().collect();
            for b in self.branches(c) {
                values.extend(procedure::reads(b));
                for u in &b.updates {
                    uses.borrow_mut().insert(match u.value {
                        Some(_) => "push",
                        None => "clear",
                    });
                }
                // A list passed to an operation: its values.
                for call in &b.calls {
                    let o = self.bridges.iter().find(|o| o.op.id == call.operation);
                    for (p, a) in o
                        .iter()
                        .flat_map(|o| o.op.params.iter().zip(&call.arguments))
                    {
                        if let (Some(_), Value::Field { attribute: attr }) = (p.capacity, a) {
                            let int = c.values.iter().any(|v| {
                                v.attr.id == *attr && matches!(v.kind, Kind::IntKind { .. })
                            });
                            uses.borrow_mut().insert(if int { "ints" } else { "items" });
                        }
                    }
                }
            }
            for x in values {
                procedure::any(x, &|y| {
                    match y {
                        Value::Count { .. } => {
                            uses.borrow_mut().insert("count");
                        }
                        Value::Total { .. } => {
                            uses.borrow_mut().insert("sum");
                        }
                        Value::Pick { largest, .. } => {
                            uses.borrow_mut()
                                .insert(if *largest { "largest" } else { "smallest" });
                        }
                        Value::Exists { list, .. } | Value::ForAll { list, .. } => {
                            let int = c.values.iter().any(|v| {
                                v.attr.id == *list && matches!(v.kind, Kind::IntKind { .. })
                            });
                            let exists = matches!(y, Value::Exists { .. });
                            uses.borrow_mut().insert(match (exists, int) {
                                (true, true) => "any_int",
                                (false, true) => "all_int",
                                (true, false) => "any",
                                (false, false) => "all",
                            });
                        }
                        _ => {}
                    }
                    false
                });
            }
        }
        // A query gives the values of its list.
        for q in &self.queries {
            let int = self.classes.iter().any(|c| {
                c.values
                    .iter()
                    .any(|v| v.attr.id == q.list && matches!(v.kind, Kind::IntKind { .. }))
            });
            uses.borrow_mut().insert(if int { "ints" } else { "items" });
            if let Some(cond) = &q.query.condition {
                procedure::any(&lower(cond), &|y| {
                    match y {
                        Value::Count { .. } => {
                            uses.borrow_mut().insert("count");
                        }
                        Value::Total { .. } => {
                            uses.borrow_mut().insert("sum");
                        }
                        Value::Pick { largest, .. } => {
                            uses.borrow_mut()
                                .insert(if *largest { "largest" } else { "smallest" });
                        }
                        _ => {}
                    }
                    false
                });
            }
        }
        // The range check of a list of integers narrower than its storage.
        for c in &self.classes {
            for v in c.values.iter().filter(|v| v.capacity.is_some()) {
                if let Kind::IntKind { range: r } = &v.kind {
                    let st = storage(r);
                    if r.min > st.min || r.max < st.max {
                        uses.borrow_mut().insert("all_int");
                    }
                }
            }
        }
        let uses = uses.into_inner();
        // The count in the smallest unsigned type that holds the largest
        // list's maximum (a usize is 4 or 8 bytes).
        let most = self
            .classes
            .iter()
            .flat_map(|c| c.values.iter().filter_map(|v| v.capacity))
            .max()
            .unwrap_or(0);
        let len = if most <= i64::from(u8::MAX) {
            "u8"
        } else if most <= i64::from(u16::MAX) {
            "u16"
        } else {
            "usize"
        };
        let at = if len == "usize" {
            "self.len"
        } else {
            "usize::from(self.len)"
        };
        // As rustfmt writes it: the longer chain on several lines.
        let slot = if len == "usize" {
            "self.items.get_mut(self.len)".to_string()
        } else {
            "self\n            .items\n            .get_mut(usize::from(self.len))\n            "
                .to_string()
        };
        let mut s = format!(
            "\n/// A list of at most `N` values, oldest first: the first `len` elements of\n\
             /// `items`. No heap; the gate proves that adding never exceeds the maximum\n\
             /// (rule `R.ListFull`).\n\
             #[derive(Debug, Clone, Copy)]\n\
             pub struct List<T: Copy, const N: usize> {{\n    items: [T; N],\n    len: {len},\n}}\n\
             \n\
             impl<T: Copy, const N: usize> List<T, N> {{\n\
             \x20   const fn new(fill: T) -> Self {{\n\
             \x20       List {{\n            items: [fill; N],\n            len: 0,\n        }}\n    }}\n\
             \n\
             \x20   /// The values, oldest first.\n\
             \x20   #[must_use]\n\
             \x20   pub fn as_slice(&self) -> &[T] {{\n\
             \x20       self.items.get(..{at}).unwrap_or(&[])\n    }}\n",
        );
        let ops: [(&str, String); 6] = [
            (
                "any",
                "\n    /// Whether some value meets `f` (`there is`).\n    #[inline]\n    fn any(&self, f: impl Fn(T) -> bool) -> bool {\n        for &x in self.as_slice() {\n            if f(x) {\n                return true;\n            }\n        }\n        false\n    }\n".to_string(),
            ),
            (
                "all",
                "\n    /// Whether every value meets `f` (`for each`).\n    #[inline]\n    fn all(&self, f: impl Fn(T) -> bool) -> bool {\n        for &x in self.as_slice() {\n            if !f(x) {\n                return false;\n            }\n        }\n        true\n    }\n".to_string(),
            ),
            (
                "items",
                "\n    fn items(&self) -> impl Iterator<Item = T> + '_ {\n        self.as_slice().iter().copied()\n    }\n".to_string(),
            ),
            (
                "count",
                format!(
                    "\n    fn count(&self) -> i32 {{\n        {}\n    }}\n",
                    if len == "usize" {
                        "i32::try_from(self.len).unwrap_or(i32::MAX)"
                    } else {
                        "i32::from(self.len)"
                    }
                ),
            ),
            (
                "push",
                format!(
                    "\n    /// Add a value; refused if the list is full, which the gate proved\n    /// cannot happen.\n    fn push(&mut self, value: T) -> Result<(), Refusal> {{\n        let slot = {slot}.ok_or(Refusal::{})?;\n        *slot = value;\n        self.len += 1;\n        Ok(())\n    }}\n",
                    refusal_name(Outcome::RuleBroken)
                ),
            ),
            (
                "clear",
                "\n    fn clear(&mut self) {\n        self.len = 0;\n    }\n".to_string(),
            ),
        ];
        for (op, text) in &ops {
            if uses.contains(op) {
                s.push_str(text);
            }
        }
        s.push_str("}\n");
        let int_ops = ["ints", "sum", "largest", "smallest", "any_int", "all_int"];
        if int_ops.iter().any(|o| uses.contains(o)) {
            s.push_str("\nimpl<T: Copy, const N: usize> List<T, N>\nwhere\n    i32: From<T>,\n{");
            // After `{` a newline; each text ends with one, so between two
            // the newline makes a blank line.
            let put = |s: &mut String, text: &str| {
                s.push('\n');
                s.push_str(text);
            };
            if uses.contains("ints") {
                put(
                    &mut s,
                    "    fn ints(&self) -> impl Iterator<Item = i32> + '_ {\n        self.as_slice().iter().copied().map(i32::from)\n    }\n",
                );
            }
            if uses.contains("sum") {
                put(
                    &mut s,
                    "    /// The sum, which the gate proved fits (rule `R.Aggregate`).\n    #[inline]\n    fn sum(&self) -> i32 {\n        let mut total = 0;\n        for &x in self.as_slice() {\n            total += i32::from(x);\n        }\n        total\n    }\n",
                );
            }
            for (op, keep) in [("largest", ">"), ("smallest", "<")] {
                if uses.contains(op) {
                    put(
                        &mut s,
                        &format!(
                            "    /// The {op} value, or `empty` when there is none.\n    #[inline]\n    /// Every value lies within the range whose end is `empty`.\n    fn {op}(&self, empty: i32) -> i32 {{\n        let mut best = empty;\n        for &x in self.as_slice() {{\n            let x = i32::from(x);\n            if x {keep} best {{\n                best = x;\n            }}\n        }}\n        best\n    }}\n"
                        ),
                    );
                }
            }
            if uses.contains("any_int") {
                put(
                    &mut s,
                    "    /// Whether some value meets `f` (`there is`).\n    #[inline]\n    fn any_int(&self, f: impl Fn(i32) -> bool) -> bool {\n        for &x in self.as_slice() {\n            if f(i32::from(x)) {\n                return true;\n            }\n        }\n        false\n    }\n",
                );
            }
            if uses.contains("all_int") {
                put(
                    &mut s,
                    "    /// Whether every value meets `f` (`for each`).\n    #[inline]\n    fn all_int(&self, f: impl Fn(i32) -> bool) -> bool {\n        for &x in self.as_slice() {\n            if !f(i32::from(x)) {\n                return false;\n            }\n        }\n        true\n    }\n",
                );
            }
            s.push_str("}\n");
        }
        s.push_str(
            "\nimpl<T: Copy + PartialEq, const N: usize> PartialEq for List<T, N> {\n    fn eq(&self, other: &Self) -> bool {\n        self.as_slice() == other.as_slice()\n    }\n}\n\nimpl<T: Copy + Eq, const N: usize> Eq for List<T, N> {}\n",
        );
        s
    }

    fn enum_literal(&self, id: &str) -> Option<String> {
        let e = self
            .model
            .enums
            .iter()
            .find(|e| e.literals.iter().any(|l| l.id == id))?;
        let l = e.literals.iter().find(|l| l.id == id)?;
        Some(format!("{}::{}", pascal(&e.name), pascal(&l.name)))
    }

    fn state_literal(&self, c: &BoundedClass<'_>, id: &str) -> String {
        format!("{}::{}", state_type(c).unwrap(), pascal(c.state_name(id)))
    }

    fn class(&self, c: &BoundedClass<'_>) -> Result<String, CartridgeError> {
        let name = pascal(&c.class.name);
        let mut s = String::from("\n");
        if let Some(m) = c.machine {
            s.push_str(&doc::rust(
                &format!(
                    "{}\n\nModel element `{}`.",
                    m.description
                        .clone()
                        .unwrap_or_else(|| format!("The states of {} {}.", m.name, c.class.name)),
                    m.id
                ),
                "",
            ));
            s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
            s.push_str(&format!("pub enum {} {{\n", state_type(c).unwrap()));
            for st in &m.states {
                if let Some(d) = &st.description {
                    s.push_str(&doc::rust(d, "    "));
                }
                s.push_str(&format!("    {},\n", pascal(&st.name)));
            }
            s.push_str("}\n\n");
        }
        s.push_str(&doc::rust(
            &format!(
                "{}\n\nModel element `{}`. Its values change only through its events.",
                c.class
                    .description
                    .clone()
                    .unwrap_or_else(|| format!("A {}.", c.class.name)),
                c.class.id
            ),
            "",
        ));
        s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
        s.push_str(&format!("pub struct {name} {{\n"));
        // Each field with its model element, for `qed trace`; the
        // comments aligned, as rustfmt does.
        let mut fields: Vec<(String, &str)> = c
            .values
            .iter()
            .map(|v| {
                (
                    format!(
                        "    {}: {},",
                        ident(&snake(&v.attr.name)),
                        value_type(self.model, v)
                    ),
                    v.attr.id.as_str(),
                )
            })
            .collect();
        if let Some(m) = c.machine {
            fields.push((
                format!(
                    "    {}: {},",
                    ident(&snake(&m.name)),
                    state_type(c).unwrap()
                ),
                m.id.as_str(),
            ));
        }
        let width = fields.iter().map(|(f, _)| f.len()).max().unwrap_or(0);
        for (f, id) in &fields {
            s.push_str(&format!("{f:width$} // {id}\n"));
        }
        s.push_str("}\n");

        s.push_str(&format!("\nimpl {name} {{\n"));
        // new
        s.push_str(&format!(
            "    /// A new {} with its initial values{}.\n    ///\n    /// # Errors\n    ///\n    /// `Refusal::{}` if the initial values break a rule.\n",
            c.class.name,
            if c.machine.is_some() {
                ", in its initial state"
            } else {
                ""
            },
            refusal_name(Outcome::RuleBroken)
        ));
        s.push_str("    pub fn new() -> Result<Self, Refusal> {\n");
        let var = local(&c.class.name);
        s.push_str(&format!("        let {var} = {name} {{\n"));
        for v in &c.values {
            s.push_str(&format!(
                "            {}: {},\n",
                ident(&snake(&v.attr.name)),
                self.initial(v)?
            ));
        }
        if let Some(m) = c.machine {
            s.push_str(&format!(
                "            {}: {},\n",
                ident(&snake(&m.name)),
                self.state_literal(c, &m.initial)
            ));
        }
        s.push_str(&format!(
            "        }};\n        if {var}.rules_hold() {{\n            Ok({var})\n        }} else {{\n            Err(Refusal::{})\n        }}\n    }}\n",
            refusal_name(Outcome::RuleBroken)
        ));

        // getters
        for v in &c.values {
            let mut text =
                v.attr.description.clone().unwrap_or_else(|| {
                    format!("The {} of the {}.", words(&v.attr.name), c.class.name)
                });
            match (&v.kind, v.capacity) {
                (Kind::IntKind { range: r }, None) => text.push_str(&format!(
                    "\n\nFrom {} to {}.",
                    words_num(r.min),
                    words_num(r.max)
                )),
                (Kind::IntKind { range: r }, Some(n)) => text.push_str(&format!(
                    "\n\nAt most {n} values, each from {} to {}.",
                    words_num(r.min),
                    words_num(r.max)
                )),
                (_, Some(n)) => text.push_str(&format!("\n\nAt most {n} values.")),
                _ => {}
            }
            text.push_str(&format!("\n\nModel element `{}`.", v.attr.id));
            s.push('\n');
            s.push_str(&doc::rust(&text, "    "));
            let f = ident(&snake(&v.attr.name));
            if v.capacity.is_some() {
                s.push_str(&format!(
                    "    #[must_use]\n    pub fn {f}(&self) -> &[{}] {{\n        self.{f}.as_slice()\n    }}\n",
                    rust_type(self.model, &v.kind)
                ));
            } else {
                s.push_str(&format!(
                    "    #[must_use]\n    pub fn {f}(&self) -> {} {{\n        self.{f}\n    }}\n",
                    rust_type(self.model, &v.kind)
                ));
            }
        }
        if let Some(m) = c.machine {
            let f = ident(&snake(&m.name));
            s.push_str(&format!(
                "\n    /// The current state of `{}`.\n    ///\n    /// Model element `{}`.\n    #[must_use]\n    pub fn {f}(&self) -> {} {{\n        self.{f}\n    }}\n",
                m.name,
                m.id,
                state_type(c).unwrap()
            ));
        }

        s.push_str(&self.rules_hold(c)?);
        let procedures = self
            .machines
            .iter()
            .find(|m| m.class == c.class.id)
            .map_or(&[][..], |m| &m.procedures[..]);
        for (e, p) in c.events.iter().zip(procedures) {
            s.push_str(&self.event(c, e, p)?);
        }
        for q in self.queries.iter().filter(|q| q.class == c.class.id) {
            s.push_str(&self.query(c, q)?);
        }
        if !c.events.is_empty() {
            s.push_str(&format!(
                "\n    /// Keep the result of an event if the ranges and rules hold on it.\n    /// By reference whatever the state's size: a state with lists is too\n    /// large to copy, one of a few bytes would be passed by value.\n    #[allow(clippy::trivially_copy_pass_by_ref)]\n    fn commit(&mut self, next: &Self) -> Result<(), Refusal> {{\n        if next.rules_hold() {{\n            *self = *next;\n            Ok(())\n        }} else {{\n            Err(Refusal::{})\n        }}\n    }}\n",
                refusal_name(Outcome::RuleBroken)
            ));
        }
        s.push_str("}\n");
        Ok(s)
    }

    fn initial(&self, v: &bounded::Value<'_>) -> Result<String, CartridgeError> {
        if v.capacity.is_some() {
            // A list starts empty; the unused elements hold a value of the type.
            let fill = match &v.kind {
                Kind::IntKind { .. } => "0".to_string(),
                Kind::BoolKind => "false".to_string(),
                Kind::EnumKind { enumeration } => self
                    .model
                    .enums
                    .iter()
                    .find(|e| e.id == *enumeration)
                    .and_then(|e| e.literals.first())
                    .and_then(|l| self.enum_literal(&l.id))
                    .ok_or_else(|| unsupported(&v.attr.id, "an enumeration without values"))?,
            };
            return Ok(format!("List::new({fill})"));
        }
        let Some(initial) = v.initial else {
            return Err(unsupported(&v.attr.id, "a value without an initial value"));
        };
        Ok(match (initial, &v.kind) {
            (Expr::IntLit { value }, Kind::IntKind { .. }) => int(*value),
            (Expr::BoolLit { value }, Kind::BoolKind) => value.to_string(),
            (Expr::EnumLit { literal }, Kind::EnumKind { .. }) => self
                .enum_literal(literal)
                .ok_or_else(|| unsupported(&v.attr.id, "unknown initial value"))?,
            _ => {
                return Err(unsupported(
                    &v.attr.id,
                    "the initial value does not match the type",
                ));
            }
        })
    }

    /// `let rate = i32::from(self.rate);` for each integer attribute read.
    fn bindings(&self, c: &BoundedClass<'_>, exprs: &[&Value], obj: &str) -> String {
        let mut s = String::new();
        for v in &c.values {
            let Kind::IntKind { range: r } = &v.kind else {
                continue;
            };
            if v.capacity.is_some() || !exprs.iter().any(|e| reads(e, &v.attr.id)) {
                continue;
            }
            let field = format!("{obj}.{}", ident(&snake(&v.attr.name)));
            let read = if int_type(r) == "i32" {
                field
            } else {
                format!("i32::from({field})")
            };
            s.push_str(&format!("        let {} = {read};\n", local(&v.attr.name)));
        }
        s
    }

    fn rules_hold(&self, c: &BoundedClass<'_>) -> Result<String, CartridgeError> {
        let mut s = String::from(
            "\n    /// Whether the ranges and rules of the model hold.\n    #[must_use]\n    pub fn rules_hold(&self) -> bool {\n",
        );
        let mut checks: Vec<(String, String)> = Vec::new();
        for v in &c.values {
            let Kind::IntKind { range: r } = &v.kind else {
                continue;
            };
            let (lo, hi) = (storage(r).min, storage(r).max);
            let x = if v.capacity.is_some() {
                "x".to_string()
            } else {
                local(&v.attr.name)
            };
            let check = match (r.min > lo, r.max < hi) {
                (true, true) => format!("({}..={}).contains(&{x})", int(r.min), int(r.max)),
                (true, false) => format!("{x} >= {}", int(r.min)),
                (false, true) => format!("{x} <= {}", int(r.max)),
                (false, false) => continue,
            };
            let check = if v.capacity.is_some() {
                format!("self.{}.all_int(|x| {check})", ident(&snake(&v.attr.name)))
            } else {
                check
            };
            checks.push((
                check,
                format!(
                    "{}: from {} to {}",
                    v.attr.id,
                    words_num(r.min),
                    words_num(r.max)
                ),
            ));
        }
        for inv in &c.class.invariants {
            let (text, t, _) = self.expr(c, None, &inv.id, &lower(&inv.expr), "self")?;
            if t != Ty::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            checks.push((text, format!("{}: rule \"{}\"", inv.id, words(&inv.name))));
        }
        if checks.is_empty() {
            s.push_str("        true\n    }\n");
            return Ok(s);
        }
        // Integer values read by the checks.
        let mut exprs: Vec<Value> = Vec::new();
        for v in &c.values {
            if let (Kind::IntKind { range: r }, None) = (&v.kind, v.capacity) {
                let (lo, hi) = (storage(r).min, storage(r).max);
                if r.min > lo || r.max < hi {
                    exprs.push(Value::Field {
                        attribute: v.attr.id.clone(),
                    });
                }
            }
        }
        exprs.extend(c.class.invariants.iter().map(|i| lower(&i.expr)));
        let refs: Vec<&Value> = exprs.iter().collect();
        s.push_str(&self.bindings(c, &refs, "self"));
        s.push_str("        let mut holds = true;\n");
        for (check, note) in checks {
            s.push_str(&format!("        // {note}\n"));
            s.push_str(&statement(8, "holds &= ", &check, ";"));
        }
        s.push_str("        holds\n    }\n");
        Ok(s)
    }

    fn param_type(&self, k: &Kind) -> String {
        match k {
            Kind::IntKind { .. } => "i32".to_string(),
            other => rust_type(self.model, other),
        }
    }

    fn event(
        &self,
        c: &BoundedClass<'_>,
        e: &Event<'_>,
        p: &Procedure,
    ) -> Result<String, CartridgeError> {
        let m = c.machine.unwrap();
        let state = format!("self.{}", ident(&snake(&m.name)));
        let mut text = format!("The event `{}`.", words(&e.name));
        for t in &e.transitions {
            text.push_str(&format!("\n\n- `{}`", t.id));
            if let Some(d) = &t.description {
                text.push(':');
                for line in doc::lines(d) {
                    text.push_str(&format!("\n  {line}"));
                }
            }
        }
        let ranged: Vec<String> = p
            .arguments
            .iter()
            .filter_map(|a| {
                a.range.as_ref().map(|r| {
                    format!(
                        "the {} is from {} to {}",
                        words(&a.name),
                        words_num(r.min),
                        words_num(r.max)
                    )
                })
            })
            .collect();
        text.push_str("\n\n# Errors\n\nThe object is unchanged, and the event refused with:");
        if !ranged.is_empty() {
            text.push_str(&format!(
                "\n- `Refusal::{}` unless {};",
                refusal_name(Outcome::OutOfRange),
                ranged.join("; ")
            ));
        }
        text.push_str(&format!(
            "\n- `Refusal::{}` in a state without a transition on it;",
            refusal_name(Outcome::NotAllowed)
        ));
        let why = match (!p.refused.is_empty(), p.calls_refuse) {
            (true, true) => {
                Some("when none of its conditions holds, or an operation it calls refuses")
            }
            (true, false) => Some("when none of its conditions holds"),
            (false, true) => Some("when an operation it calls refuses"),
            (false, false) => None,
        };
        if let Some(why) = why {
            text.push_str(&format!(
                "\n- `Refusal::{}` {why};",
                refusal_name(Outcome::Refused)
            ));
        }
        text.push_str(&format!(
            "\n- `Refusal::{}` if its result would break a rule.",
            refusal_name(Outcome::RuleBroken)
        ));
        let mut s = String::from("\n");
        s.push_str(&doc::rust(&text, "    "));
        let mut params = vec!["&mut self".to_string()];
        for (a, k) in p.arguments.iter().zip(&e.kinds) {
            let name = local(&a.name);
            let name = if a.read { name } else { format!("_{name}") };
            params.push(format!("{name}: {}", self.param_type(k)));
        }
        let bridge = |op: &str| {
            self.bridges
                .iter()
                .any(|b| b.op.id == op && b.op.cases.is_empty())
        };
        if p.branches
            .iter()
            .any(|b| b.calls.iter().any(|call| bridge(&call.operation)))
        {
            params.push("library: &impl Library".to_string());
        }
        s.push_str(&signature(
            4,
            &format!("pub fn {}", ident(&snake(&e.name))),
            &params,
            " -> Result<(), Refusal>",
        ));
        for a in &p.arguments {
            let Some(r) = &a.range else { continue };
            s.push_str(&format!(
                "        if !({}..={}).contains(&{}) {{\n            return Err(Refusal::{});\n        }}\n",
                int(r.min),
                int(r.max),
                local(&a.name),
                refusal_name(Outcome::OutOfRange)
            ));
        }
        let exprs: Vec<&Value> = p.branches.iter().flat_map(procedure::reads).collect();
        s.push_str(&self.bindings(c, &exprs, "self"));
        s.push_str("        let mut next = *self;\n");
        let mut first = true;
        for b in &p.branches {
            let id = &b.transition;
            let in_source = format!("{state} == {}", self.state_literal(c, &b.source));
            let cond = match (&b.condition, b.guarded) {
                (Some(g), true) => {
                    let (text, gt, prec) = self.expr(c, Some(e), id, g, "self")?;
                    if gt != Ty::Bool {
                        return Err(unsupported(id, "a condition is true or false"));
                    }
                    let g = if prec >= AND {
                        text
                    } else {
                        format!("({text})")
                    };
                    format!("{in_source} && {g}")
                }
                _ => in_source,
            };
            s.push_str(&branch(first, &cond));
            first = false;
            s.push_str(&format!("            // {id}\n"));
            // The state first: the effects after it are then the same in
            // transitions that differ only in their target, and the
            // compiler shares them (effects read `self`, never the state
            // of `next`).
            s.push_str(&format!(
                "            next.{} = {};\n",
                ident(&snake(&m.name)),
                self.state_literal(c, &b.target)
            ));
            for a in &b.writes {
                let v = c
                    .values
                    .iter()
                    .find(|v| v.attr.id == a.attribute)
                    .ok_or_else(|| unsupported(id, format!("{} is not stored", a.attribute)))?;
                let field = ident(&snake(&v.attr.name));
                let value = match (&a.value, &v.kind) {
                    (Value::Constant { value }, Kind::IntKind { .. }) => int(*value),
                    _ => {
                        let (text, vt, _) = self.expr(c, Some(e), id, &a.value, "self")?;
                        if vt != ty(&v.kind) {
                            return Err(unsupported(
                                id,
                                "the value does not have the attribute's type",
                            ));
                        }
                        if vt == Ty::Int {
                            format!("fit({text})?")
                        } else {
                            text
                        }
                    }
                };
                s.push_str(&statement(12, &format!("next.{field} = "), &value, ";"));
            }
            for call in &b.calls {
                s.push_str(&self.call(c, e, id, call)?);
            }
            for u in &b.updates {
                let v = c
                    .values
                    .iter()
                    .find(|v| v.attr.id == u.list && v.capacity.is_some())
                    .ok_or_else(|| unsupported(id, format!("{} is not a list", u.list)))?;
                let field = ident(&snake(&v.attr.name));
                match &u.value {
                    None => s.push_str(&format!("            next.{field}.clear();\n")),
                    Some(x) => {
                        let value = match (x, &v.kind) {
                            (Value::Constant { value }, Kind::IntKind { .. }) => int(*value),
                            _ => {
                                let (text, vt, _) = self.expr(c, Some(e), id, x, "self")?;
                                if vt != ty(&v.kind) {
                                    return Err(unsupported(
                                        id,
                                        "the value does not have the type of the list's elements",
                                    ));
                                }
                                if vt == Ty::Int {
                                    format!("fit({text})?")
                                } else {
                                    text
                                }
                            }
                        };
                        s.push_str(&statement(
                            12,
                            &format!("next.{field}.push("),
                            &value,
                            ")?;",
                        ));
                    }
                }
            }
        }
        for source in &p.refused {
            s.push_str(&branch(
                false,
                &format!("{state} == {}", self.state_literal(c, source)),
            ));
            s.push_str(&format!(
                "            // {} in {}: no condition holds\n            return Err(Refusal::{});\n",
                words(&e.name),
                c.state_name(source),
                refusal_name(Outcome::Refused)
            ));
        }
        s.push_str(&format!(
            "        }} else {{\n            // {}: {} is not allowed in this state\n            return Err(Refusal::{});\n        }}\n        self.commit(&next)\n    }}\n",
            m.id,
            words(&e.name),
            refusal_name(Outcome::NotAllowed)
        ));
        Ok(s)
    }

    /// A query (step 24): a method giving the elements of a list that meet
    /// its condition, as an iterator (no storage is needed).
    fn query(
        &self,
        c: &BoundedClass<'_>,
        bq: &bounded::BoundedQuery<'_>,
    ) -> Result<String, CartridgeError> {
        let q = bq.query;
        let list = self.list(c, &q.id, bq.list)?;
        let int = matches!(list.kind, Kind::IntKind { .. });
        let (elements, item) = if int {
            ("ints", "i32".to_string())
        } else {
            ("items", rust_type(self.model, &list.kind))
        };
        let element = q.element.clone().unwrap_or_default();
        let condition = q.condition.as_ref().map(lower);
        let mut params = vec!["&self".to_string()];
        for (p, k) in q.params.iter().zip(&bq.kinds) {
            let used = condition
                .as_ref()
                .is_some_and(|v| procedure::uses_name(v, &p.name));
            let name = if used {
                local(&p.name)
            } else {
                format!("_{}", local(&p.name))
            };
            params.push(format!("{name}: {}", self.param_type(k)));
            self.scope.borrow_mut().push((p.name.clone(), ty(k)));
        }
        self.scope
            .borrow_mut()
            .push((element.clone(), ty(&list.kind)));
        let filter = condition
            .as_ref()
            .map(|v| self.expr(c, None, &q.id, v, "self"));
        {
            let mut sc = self.scope.borrow_mut();
            let keep = sc.len() - q.params.len() - 1;
            sc.truncate(keep);
        }
        let mut text = q
            .description
            .clone()
            .unwrap_or_else(|| format!("The query `{}`.", words(&q.name)));
        text.push_str(&format!("\n\nModel element `{}`.", q.id));
        // A parameter's range is a precondition: outside it, the query is
        // refused, as an event is.
        let ranged: Vec<(String, i64, i64)> = q
            .params
            .iter()
            .zip(&bq.kinds)
            .filter_map(|(p, k)| match k {
                Kind::IntKind { range: r } => Some((local(&p.name), r.min, r.max)),
                _ => None,
            })
            .collect();
        if !ranged.is_empty() {
            text.push_str(&format!(
                "\n\n# Errors\n\n`Refusal::{}` if a parameter is outside its range.",
                refusal_name(Outcome::OutOfRange)
            ));
        }
        let mut s = String::from("\n");
        s.push_str(&doc::rust(&text, "    "));
        s.push_str(&signature(
            4,
            &format!("pub fn {}", ident(&snake(&q.name))),
            &params,
            &if ranged.is_empty() {
                format!(" -> impl Iterator<Item = {item}> + '_")
            } else {
                format!(" -> Result<impl Iterator<Item = {item}> + '_, Refusal>")
            },
        ));
        for (name, min, max) in &ranged {
            s.push_str(&format!(
                "        if !({}..={}).contains(&{name}) {{\n            return Err(Refusal::{});\n        }}\n",
                qed_cartridge_api::rust::int(*min),
                qed_cartridge_api::rust::int(*max),
                refusal_name(Outcome::OutOfRange)
            ));
        }
        let mut chain = vec![
            format!("self.{}", ident(&snake(&list.attr.name))),
            format!("{elements}()"),
        ];
        if let (Some(f), Some(v)) = (filter, &condition) {
            let (text, t, _) = f?;
            if t != Ty::Bool {
                return Err(unsupported(&q.id, "a condition is true or false"));
            }
            s.push_str(&self.bindings(c, &[v], "self"));
            chain.push(format!("filter(move |&{}| {text})", local(&element)));
        }
        // As rustfmt lays out a chain: on one line up to 60 characters,
        // otherwise one call per line.
        let one = chain.join(".");
        if ranged.is_empty() {
            if one.len() <= 60 {
                s.push_str(&format!("        {one}\n"));
            } else {
                s.push_str(&format!("        {}\n", chain[0]));
                for link in &chain[1..] {
                    s.push_str(&format!("            .{link}\n"));
                }
            }
        } else if one.len() <= 60 {
            s.push_str(&format!("        Ok({one})\n"));
        } else {
            // Inside `Ok(…)` the root breaks from its field.
            let (root, field) = chain[0].split_once('.').expect("self.list");
            s.push_str(&format!("        Ok({root}\n            .{field}\n"));
            let last = chain.len() - 1;
            for (i, link) in chain[1..].iter().enumerate() {
                let end = if i + 1 == last { ")" } else { "" };
                s.push_str(&format!("            .{link}{end}\n"));
            }
        }
        s.push_str("    }\n");
        Ok(s)
    }

    /// A call of an operation of `Library`, setting an attribute of `next`:
    /// refused if the operation refuses, and the result checked against the
    /// contract, which the target cannot trust the library to meet.
    fn call(
        &self,
        c: &BoundedClass<'_>,
        e: &Event<'_>,
        element: &str,
        call: &Invocation,
    ) -> Result<String, CartridgeError> {
        let b = self
            .bridges
            .iter()
            .find(|b| b.op.id == call.operation)
            .ok_or_else(|| unsupported(element, format!("no operation {}", call.operation)))?;
        let target = c
            .values
            .iter()
            .find(|v| v.attr.id == call.attribute && v.capacity.is_none())
            .ok_or_else(|| unsupported(element, format!("{} is not stored", call.attribute)))?;
        let mut args = Vec::new();
        for ((p, k), a) in b.op.params.iter().zip(&b.kinds).zip(&call.arguments) {
            if p.capacity.is_some() {
                let Value::Field { attribute: attr } = a else {
                    return Err(unsupported(element, "a list is passed as `the L`"));
                };
                let list = self.list(c, element, attr)?;
                let items = if matches!(k, Kind::IntKind { .. }) {
                    "ints"
                } else {
                    "items"
                };
                args.push(format!("self.{}.{items}()", ident(&snake(&list.attr.name))));
            } else {
                let (text, t, _) = self.expr(c, Some(e), element, a, "self")?;
                if t != ty(k) {
                    return Err(unsupported(
                        element,
                        "the value does not have the parameter's type",
                    ));
                }
                args.push(text);
            }
        }
        let op = ident(&snake(&b.op.name));
        let call = format!("{op}({})", args.join(", "));
        // A library operation is a function of the crate; a bridge, a method
        // of the integrator's library.
        let proved = !b.op.cases.is_empty();
        let receiver = if proved { "" } else { "library." };
        let value = if b.op.refuses {
            let refused = format!("ok_or(Refusal::{})?", refusal_name(Outcome::Refused));
            // As rustfmt does: a chain longer than 60 characters, one call per line.
            if format!("{receiver}{call}.{refused};").len() > 60 {
                if proved {
                    format!("{call}\n                .{refused}")
                } else {
                    format!("library\n                .{call}\n                .{refused}")
                }
            } else {
                format!("{receiver}{call}.{refused}")
            }
        } else {
            format!("{receiver}{call}")
        };
        let field = ident(&snake(&target.attr.name));
        let mut s = String::new();
        match (&b.result, &b.op.result.range) {
            (Kind::IntKind { .. }, Some(_)) if proved => {
                // The gate proved the result within the contract (L.Meets).
                let local = format!("{}_result", snake(&b.op.name));
                s.push_str(&statement(12, &format!("let {local} = "), &value, ";"));
                s.push_str(&format!("            next.{field} = fit({local})?;\n"));
            }
            (Kind::IntKind { .. }, Some(r)) => {
                let local = format!("{}_result", snake(&b.op.name));
                s.push_str(&statement(12, &format!("let {local} = "), &value, ";"));
                s.push_str(&format!(
                    "            // The contract of {}: from {} to {}.\n            if !({}..={}).contains(&{local}) {{\n                return Err(Refusal::{});\n            }}\n",
                    words(&b.op.name),
                    words_num(r.min),
                    words_num(r.max),
                    int(r.min),
                    int(r.max),
                    refusal_name(Outcome::RuleBroken)
                ));
                s.push_str(&format!("            next.{field} = fit({local})?;\n"));
            }
            _ => s.push_str(&statement(12, &format!("next.{field} = "), &value, ";")),
        }
        Ok(s)
    }

    /// A library operation: a function whose body the gate proved to meet the
    /// contract (L.Meets).
    fn library_function(&self, b: &bounded::Bridge<'_>) -> Result<String, CartridgeError> {
        let class = bounded::body_class(b.op);
        let scope = BoundedClass {
            class: &class,
            values: Vec::new(),
            machine: None,
            events: Vec::new(),
        };
        let element = b.op.id.as_str();
        let mut text =
            b.op.description
                .clone()
                .unwrap_or_else(|| format!("The operation `{}`.", words(&b.op.name)));
        text.push_str(&format!(
            "\n\nModel element `{}`, a library operation: the gate proved that its\nbody meets the contract, so its results are not checked again.",
            b.op.id
        ));
        let mut params = Vec::new();
        for (p, k) in b.op.params.iter().zip(&b.kinds) {
            self.scope.borrow_mut().push((p.name.clone(), ty(k)));
            let used = b.op.cases.iter().any(|c| {
                c.condition
                    .as_ref()
                    .is_some_and(|g| bounded::uses_param(g, &p.name))
                    || c.result
                        .as_ref()
                        .is_some_and(|v| bounded::uses_param(v, &p.name))
            });
            let name = if used {
                local(&p.name)
            } else {
                format!("_{}", local(&p.name))
            };
            params.push(format!("{name}: {}", self.bridge_type(k)));
        }
        let result = self.bridge_type(&b.result);
        let ret = if b.op.refuses {
            format!(" -> Option<{result}>")
        } else {
            format!(" -> {result}")
        };
        let mut s = String::from("\n");
        s.push_str(&doc::rust(&text, ""));
        s.push_str(&signature_end(
            0,
            &format!("fn {}", ident(&snake(&b.op.name))),
            &params,
            &ret,
            " {",
        ));
        let body = (|| -> Result<String, CartridgeError> {
            let mut s = String::new();
            // As clippy asks: `if !c { a } else { b }` is `if c { b } else { a }`.
            // Each case as (condition, result).
            let mut cases: Vec<(Option<Value>, Option<Value>)> =
                b.op.cases
                    .iter()
                    .map(|k| {
                        (
                            k.condition.as_ref().map(lower),
                            k.result.as_ref().map(lower),
                        )
                    })
                    .collect();
            if let [first, last] = cases.as_mut_slice()
                && last.0.is_none()
                && let Some(g) = &first.0
            {
                let positive = match g {
                    Value::Unary {
                        operator: Operator::Not,
                        operand,
                    } => Some(operand.as_ref().clone()),
                    Value::Binary {
                        operator: Operator::Ne,
                        left,
                        right,
                    } => Some(Value::Binary {
                        operator: Operator::Eq,
                        left: left.clone(),
                        right: right.clone(),
                    }),
                    Value::Binary {
                        operator,
                        left,
                        right,
                    } => match range_test(operator, left, right) {
                        Some((false, x, lo, hi)) => Some(Value::Binary {
                            operator: Operator::And,
                            left: Box::new(Value::Binary {
                                operator: Operator::Ge,
                                left: Box::new(x.clone()),
                                right: Box::new(Value::Constant { value: lo }),
                            }),
                            right: Box::new(Value::Binary {
                                operator: Operator::Le,
                                left: Box::new(x.clone()),
                                right: Box::new(Value::Constant { value: hi }),
                            }),
                        }),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(p) = positive {
                    std::mem::swap(&mut first.1, &mut last.1);
                    first.0 = Some(p);
                }
            }
            let last = cases.len() - 1;
            for (i, case) in cases.iter().enumerate() {
                let value = match &case.1 {
                    None => "None".to_string(),
                    Some(v) => {
                        let (t, vt, _) = self.expr(&scope, None, element, v, "")?;
                        if vt != ty(&b.result) {
                            return Err(unsupported(
                                element,
                                "a case gives a value of another type",
                            ));
                        }
                        if b.op.refuses {
                            format!("Some({t})")
                        } else {
                            t
                        }
                    }
                };
                match &case.0 {
                    Some(g) => {
                        let (gt, _, _) = self.expr(&scope, None, element, g, "")?;
                        let open = if i == 0 { "if" } else { "} else if" };
                        s.push_str(&format!("    {open} {gt} {{\n        {value}\n"));
                    }
                    None if i == 0 => s.push_str(&format!("    {value}\n")),
                    None => s.push_str(&format!("    }} else {{\n        {value}\n    }}\n")),
                }
                if i == last && case.0.is_some() {
                    s.push_str("    }\n");
                }
            }
            Ok(s)
        })();
        let n = b.op.params.len();
        {
            let mut sc = self.scope.borrow_mut();
            let keep = sc.len() - n;
            sc.truncate(keep);
        }
        s.push_str(&body?);
        s.push_str("}\n");
        Ok(s)
    }

    /// An expression in `i32` arithmetic: its text, type and precedence.
    fn expr(
        &self,
        c: &BoundedClass<'_>,
        e: Option<&Event<'_>>,
        element: &str,
        x: &Value,
        obj: &str,
    ) -> Result<(String, Ty, u8), CartridgeError> {
        let wrap = |r: &(String, Ty, u8), min: u8| {
            if r.2 >= min {
                r.0.clone()
            } else {
                format!("({})", r.0)
            }
        };
        Ok(match x {
            Value::Constant { value } if *value < 0 => (int(*value), Ty::Int, UNARY),
            Value::Constant { value } => (int(*value), Ty::Int, ATOM),
            Value::Truth { value } => (value.to_string(), Ty::Bool, ATOM),
            Value::Literal { literal } => {
                let l = self
                    .enum_literal(literal)
                    .ok_or_else(|| unsupported(element, format!("unknown value {literal}")))?;
                let owner = literal.rsplit_once('.').map_or("", |p| p.0).to_string();
                (l, Ty::Enum(owner), ATOM)
            }
            Value::Field { attribute: attr } => {
                let v = c
                    .values
                    .iter()
                    .find(|v| v.attr.id == *attr)
                    .ok_or_else(|| unsupported(element, format!("{attr} is not stored")))?;
                match &v.kind {
                    Kind::IntKind { .. } => (local(&v.attr.name), Ty::Int, ATOM),
                    k => (
                        format!("{obj}.{}", ident(&snake(&v.attr.name))),
                        ty(k),
                        ATOM,
                    ),
                }
            }
            Value::Earlier { .. } => {
                return Err(unsupported(
                    element,
                    "a value before the event is read only in a postcondition",
                ));
            }
            Value::Name { name } if self.scope.borrow().iter().any(|(v, _)| v == name) => {
                let scope = self.scope.borrow();
                let (_, t) = scope.iter().rev().find(|(v, _)| v == name).unwrap();
                (local(name), t.clone(), ATOM)
            }
            Value::Name { name } => {
                let e = e.ok_or_else(|| unsupported(element, "a parameter outside an event"))?;
                let i = e
                    .params
                    .iter()
                    .position(|p| p.name == *name)
                    .ok_or_else(|| unsupported(element, format!("unknown parameter {name}")))?;
                (local(name), ty(&e.kinds[i]), ATOM)
            }
            Value::Unary {
                operator: op,
                operand,
            } => {
                let r = self.expr(c, e, element, operand, obj)?;
                match op {
                    Operator::Not => (format!("!{}", wrap(&r, UNARY)), Ty::Bool, UNARY),
                    Operator::Neg => (format!("-{}", wrap(&r, UNARY)), r.1, UNARY),
                    _ => return Err(unsupported(element, format!("{op:?} on one value"))),
                }
            }
            Value::Binary {
                operator: op,
                left: lhs,
                right: rhs,
            } if range_test(op, lhs, rhs).is_some() => {
                // As clippy asks: `x < 50 || x > 4000` is `!(50..=4000).contains(&x)`.
                let (inside, v, lo, hi) = range_test(op, lhs, rhs).expect("a range test");
                let x = self.expr(c, e, element, v, obj)?;
                let test = format!("({}..={}).contains(&{})", int(lo), int(hi), wrap(&x, UNARY));
                if inside {
                    (test, Ty::Bool, ATOM)
                } else {
                    (format!("!{test}"), Ty::Bool, UNARY)
                }
            }
            Value::Binary {
                operator: op,
                left: lhs,
                right: rhs,
            } => {
                let l = self.expr(c, e, element, lhs, obj)?;
                let r = self.expr(c, e, element, rhs, obj)?;
                let (sym, t, p) = match op {
                    Operator::Add => ("+", Ty::Int, ADD),
                    Operator::Sub => ("-", Ty::Int, ADD),
                    Operator::Mul => ("*", Ty::Int, MUL),
                    Operator::Eq => ("==", Ty::Bool, CMP),
                    Operator::Ne => ("!=", Ty::Bool, CMP),
                    Operator::Lt => ("<", Ty::Bool, CMP),
                    Operator::Le => ("<=", Ty::Bool, CMP),
                    Operator::Gt => (">", Ty::Bool, CMP),
                    Operator::Ge => (">=", Ty::Bool, CMP),
                    Operator::And => ("&&", Ty::Bool, AND),
                    Operator::Or => ("||", Ty::Bool, OR),
                    Operator::Not | Operator::Neg => {
                        return Err(unsupported(element, format!("{op:?} on two values")));
                    }
                };
                // Comparisons do not chain; the right operand of `-` binds tighter.
                let lmin = if p == CMP { p + 1 } else { p };
                (
                    format!("{} {sym} {}", wrap(&l, lmin), wrap(&r, p + 1)),
                    t,
                    p,
                )
            }
            Value::Count { list } | Value::Total { list } => {
                let v = self.list(c, element, list)?;
                let op = if matches!(x, Value::Count { .. }) {
                    "count"
                } else {
                    "sum"
                };
                (
                    format!("{obj}.{}.{op}()", ident(&snake(&v.attr.name))),
                    Ty::Int,
                    ATOM,
                )
            }
            Value::Pick {
                list,
                largest,
                empty,
            } => {
                let v = self.list(c, element, list)?;
                let op = if *largest { "largest" } else { "smallest" };
                (
                    format!(
                        "{obj}.{}.{op}({})",
                        ident(&snake(&v.attr.name)),
                        int(*empty)
                    ),
                    Ty::Int,
                    ATOM,
                )
            }
            Value::Exists {
                variable: var,
                list,
                condition: body,
            }
            | Value::ForAll {
                variable: var,
                list,
                condition: body,
            } => {
                let v = self.list(c, element, list)?;
                let elements = if matches!(v.kind, Kind::IntKind { .. }) {
                    "ints"
                } else {
                    "items"
                };
                self.scope.borrow_mut().push((var.clone(), ty(&v.kind)));
                let b = self.expr(c, e, element, body, obj);
                self.scope.borrow_mut().pop();
                let b = b?;
                let quantifier = if matches!(x, Value::Exists { .. }) {
                    "any"
                } else {
                    "all"
                };
                // Plain loops on the list (no iterator adapters to
                // instantiate per condition): `any_int` for integers.
                let suffix = if elements == "ints" { "_int" } else { "" };
                (
                    format!(
                        "{obj}.{}.{quantifier}{suffix}(|{}| {})",
                        ident(&snake(&v.attr.name)),
                        local(var),
                        b.0
                    ),
                    Ty::Bool,
                    ATOM,
                )
            }
            Value::Length { .. } | Value::Contains { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on no_std targets",
                ));
            }
            Value::Choice {
                condition,
                chosen,
                other,
            } => {
                let k = self.expr(c, e, element, condition, obj)?;
                let a = self.expr(c, e, element, chosen, obj)?;
                let b = self.expr(c, e, element, other, obj)?;
                if a.1 != b.1 {
                    return Err(unsupported(element, "a choice between values of two types"));
                }
                // An `if` expression binds loosest: in parentheses as an operand.
                idiom(element, Idiom::Selections)?;
                (
                    format!(
                        "core::hint::select_unpredictable({}, {}, {})",
                        k.0, a.0, b.0
                    ),
                    a.1,
                    ATOM,
                )
            }
            Value::Element { .. } | Value::Loop { .. } => {
                return Err(unsupported(
                    element,
                    "no_std targets read lists with iterators: they are not unrolled or written as loops",
                ));
            }
            Value::Fraction { .. } | Value::Text { .. } => {
                return Err(unsupported(
                    element,
                    "decimals and text are not supported on no_std targets",
                ));
            }
        })
    }
}

/// Whether an expression reads an attribute.
fn reads(e: &Value, attr: &str) -> bool {
    procedure::any(e, &|x| match x {
        Value::Field { attribute: a }
        | Value::Count { list: a }
        | Value::Total { list: a }
        | Value::Pick { list: a, .. } => a == attr,
        Value::Exists { list, .. } | Value::ForAll { list, .. } => list == attr,
        _ => false,
    })
}

/// Top-level `&&`-separated parts of a condition (outside parentheses).
fn and_parts(cond: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, ch) in cond.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' if depth == 0 && cond[i..].starts_with(" && ") => {
                parts.push(&cond[start..i]);
                start = i + 4;
            }
            _ => {}
        }
    }
    parts.push(&cond[start..]);
    parts
}

/// `if cond {` / `} else if cond {`, as rustfmt lays it out: on one line if
/// it fits, otherwise one `&&` operand per line and the brace on its own.
fn branch(first: bool, cond: &str) -> String {
    let open = if first {
        "        if "
    } else {
        "        } else if "
    };
    let one = format!("{open}{cond} {{\n");
    if one.len() - 1 <= WIDTH {
        return one;
    }
    let parts = and_parts(cond);
    let mut s = format!("{open}{}\n", parts[0]);
    for p in &parts[1..] {
        s.push_str(&format!("            && {p}\n"));
    }
    s.push_str("        {\n");
    s
}

/// `prefix value suffix` at `indent`, breaking after `=` as rustfmt does
/// when the line is too long.
/// A comparison of a value with a number, as an inclusive bound: `(true,
/// k)` for a lower bound (`x >= k`), `(false, k)` for an upper one.
fn bound_of(e: &Value) -> Option<(&Value, bool, i64)> {
    let Value::Binary {
        operator: op,
        left: lhs,
        right: rhs,
    } = e
    else {
        return None;
    };
    let (x, op, k) = match (lhs.as_ref(), rhs.as_ref()) {
        (x, Value::Constant { value }) if !matches!(x, Value::Constant { .. }) => {
            (x, op.clone(), *value)
        }
        (Value::Constant { value }, x) => {
            let flipped = match op {
                Operator::Lt => Operator::Gt,
                Operator::Le => Operator::Ge,
                Operator::Gt => Operator::Lt,
                Operator::Ge => Operator::Le,
                other => other.clone(),
            };
            (x, flipped, *value)
        }
        _ => return None,
    };
    match op {
        Operator::Ge => Some((x, true, k)),
        Operator::Gt => Some((x, true, k.checked_add(1)?)),
        Operator::Le => Some((x, false, k)),
        Operator::Lt => Some((x, false, k.checked_sub(1)?)),
        _ => None,
    }
}

/// `x >= a && x <= b` (inside) or `x < a || x > b` (outside), in any order:
/// the value and the inclusive range, which clippy asks to write with
/// `contains`.
fn range_test<'e>(
    op: &Operator,
    l: &'e Value,
    r: &'e Value,
) -> Option<(bool, &'e Value, i64, i64)> {
    let (x, xl, a) = bound_of(l)?;
    let (y, yl, b) = bound_of(r)?;
    if x != y || xl == yl {
        return None;
    }
    let (lo, hi) = if xl { (a, b) } else { (b, a) };
    match op {
        // Both bounds hold.
        Operator::And => Some((true, x, lo, hi)),
        // Below one bound or above the other: outside `lo + 1 ..= hi - 1`
        // read from the negated bounds.
        Operator::Or => {
            // `x < a || x > b`: `x <= a - 1` is an upper bound `a - 1`, so
            // the excluded range is `a ..= b`.
            let (below, above) = if xl { (b, a) } else { (a, b) };
            // `below` is the upper bound of the low side, `above` the lower
            // bound of the high side.
            Some((false, x, below.checked_add(1)?, above.checked_sub(1)?))
        }
        _ => None,
    }
}

fn statement(indent: usize, prefix: &str, value: &str, suffix: &str) -> String {
    let pad = " ".repeat(indent);
    let one = format!("{pad}{prefix}{value}{suffix}");
    // A value laid out on several lines (a chain) starts on the first.
    if one.lines().next().is_some_and(|l| l.len() <= WIDTH) && value.contains('\n')
        || one.len() <= WIDTH
    {
        return format!("{one}\n");
    }
    format!("{pad}{}\n{pad}    {value}{suffix}\n", prefix.trim_end())
}

/// A function signature, one parameter per line when it does not fit.
fn signature(indent: usize, head: &str, params: &[String], ret: &str) -> String {
    signature_end(indent, head, params, ret, " {")
}

/// A signature ending with `end`: ` {` for a body, `;` for a declaration.
fn signature_end(indent: usize, head: &str, params: &[String], ret: &str, end: &str) -> String {
    let pad = " ".repeat(indent);
    let one = format!("{pad}{head}({}){ret}{end}", params.join(", "));
    if one.len() <= WIDTH {
        return format!("{one}\n");
    }
    let mut s = format!("{pad}{head}(\n");
    for p in params {
        s.push_str(&format!("{pad}    {p},\n"));
    }
    s.push_str(&format!("{pad}){ret}{end}\n"));
    s
}

/// The outcomes an event can be refused with, in the order of the target.
pub fn refusals() -> Vec<&'static Status> {
    targets::rust()
        .statuses
        .iter()
        .filter(|s| !matches!(s.meaning, Outcome::Ok | Outcome::InvalidArgument))
        .collect()
}

/// `enum Refusal`, from the statuses of `model/targets/rust.tuml`.
fn refusal() -> String {
    let mut s = String::from(
        "\n/// Why an event did not happen. The object is then unchanged.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum Refusal {\n",
    );
    for st in refusals() {
        s.push_str(&doc::rust(&st.description, "    "));
        s.push_str(&format!("    {},\n", st.name));
    }
    s.push_str("}\n");
    s
}

/// The name of a refusal (`OutOfRange`).
pub fn refusal_name(outcome: Outcome) -> &'static str {
    &targets::status(targets::rust(), outcome).name
}

pub use bounded::words as model_words;

/// The parameters of an event, for other cartridges (the component wrapper).
pub fn param_local(p: &Parameter) -> String {
    local(&p.name)
}
