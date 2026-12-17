//! The domain module of the service (`src/model.rs`): one struct per class,
//! its rules and its life cycle, generated from the domain model and laid out
//! as its table in the platform model. Pure Rust: no database, no HTTP.

use std::collections::BTreeSet;

use qed_cartridge_api::rust::{self, Scope, Ty};
use qed_cartridge_api::{CartridgeError, doc};
use qed_model::ir::{
    AttrKind, Attribute, Class, Expr, Invariant, Model, Parameter, PrimType, Range, StateMachine,
    Transition, TypeRef,
};
use qed_model::psm::{Column, Platform, SqlType, Table};

use crate::layout::{self, CALL, pad};

mod functions;
mod methods;
use methods::*;

pub fn unsupported(element: &str, reason: impl Into<String>) -> CartridgeError {
    CartridgeError::Unsupported {
        element: element.to_string(),
        reason: reason.into(),
    }
}

/// What a field stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Key,
    State,
    Plain,
}

pub struct Field<'a> {
    pub column: &'a Column,
    pub ident: String,
    /// The Rust type, `Option<..>` when the column is nullable.
    pub ty: String,
    pub role: Role,
    /// The attribute it stores, when it stores one.
    pub attr: Option<&'a Attribute>,
}

pub struct Event<'a> {
    pub name: String,
    pub method: String,
    pub params: &'a [Parameter],
    pub transitions: Vec<&'a Transition>,
}

/// An object an event reads values of, reached through associations (step
/// 28d): the handler loads it by its foreign key before the event, and the
/// event's method takes it as an argument.
pub struct Link {
    /// The far ends followed from the object of the event.
    pub path: Vec<String>,
    /// The Rust variable, from the ends' names: `customer`, `customer_country`.
    pub var: String,
    /// The variable it is reached from (`None`: the object of the event).
    pub from: Option<String>,
    /// The field of that object holding the foreign key, and its column.
    pub key: String,
    pub column: String,
    /// The store prefix and the type of the object loaded.
    pub store: String,
    pub ty: String,
}

/// The objects an event reads values of, in the order to load them.
pub fn event_links(
    view: &View<'_>,
    c: &ClassView<'_>,
    e: &Event<'_>,
) -> Result<Vec<Link>, CartridgeError> {
    let values: Vec<&Expr> = e
        .transitions
        .iter()
        .flat_map(|t| {
            t.guard
                .iter()
                .chain(t.effect.iter().map(|a| &a.value))
                .chain(t.updates.iter().filter_map(|u| u.value.as_ref()))
        })
        .collect();
    let element = e.transitions.first().map_or("", |t| t.id.as_str());
    links_of(view, c, &values, e.params, element)
}

/// Whether a rule reads values of another object (step 28d): it is checked
/// apart, once the handler has loaded that object.
pub fn reads_linked(e: &Expr) -> bool {
    let mut paths = Vec::new();
    qed_cartridge_api::procedure::linked_paths(e, &mut paths);
    !paths.is_empty()
}

/// The objects the rules of a class that read other objects need.
pub fn rule_links(view: &View<'_>, c: &ClassView<'_>) -> Result<Vec<Link>, CartridgeError> {
    let values: Vec<&Expr> = c
        .rules
        .iter()
        .map(|r| &r.expr)
        .filter(|e| reads_linked(e))
        .collect();
    let element = c
        .rules
        .iter()
        .find(|r| reads_linked(&r.expr))
        .map_or("", |r| r.id.as_str());
    let links = links_of(view, c, &values, &[], element)?;
    // A rule is checked again when an object it reads changes: the handler
    // of that object finds the objects whose rules read it by their foreign
    // key, which one association away is a column of their table.
    if links.iter().any(|l| l.from.is_some()) {
        return Err(unsupported(
            element,
            "a rule that reads through more than one association (\"the code of the country of the customer\") is not checked by services yet",
        ));
    }
    for (i, l) in links.iter().enumerate() {
        if l.ty == c.name || links[..i].iter().any(|m| m.ty == l.ty) {
            return Err(unsupported(
                element,
                format!(
                    "the rules of {} read two objects of the class {}, or one of their own class: not checked by services yet",
                    c.class.name, l.ty
                ),
            ));
        }
    }
    Ok(links)
}

/// The objects the values read, through associations, in the order to load
/// them (prefixes first).
pub fn links_of(
    view: &View<'_>,
    c: &ClassView<'_>,
    values: &[&Expr],
    params: &[Parameter],
    element: &str,
) -> Result<Vec<Link>, CartridgeError> {
    use qed_cartridge_api::procedure::linked_paths;
    let mut paths = Vec::new();
    for v in values {
        linked_paths(v, &mut paths);
    }
    let mut links: Vec<Link> = Vec::new();
    for path in paths {
        let (near, from) = match &path[..path.len() - 1] {
            [] => (c.class.id.clone(), None),
            before => {
                let prev = links
                    .iter()
                    .find(|l| l.path == before)
                    .expect("prefixes come first");
                (
                    participant(view.model, &before[before.len() - 1]),
                    Some(prev.var.clone()),
                )
            }
        };
        let end = path.last().expect("a path has an end");
        let name = |id: &str| id.rsplit_once('.').map_or(id, |(_, n)| n).to_string();
        let words: Vec<String> = path.iter().map(|p| rust::snake(&name(p))).collect();
        let var = rust::ident(&words.join("_"));
        let near_view = view
            .classes
            .iter()
            .find(|v| v.class.id == near)
            .ok_or_else(|| unsupported(element, format!("{near} is not stored")))?;
        let key = near_view
            .fields
            .iter()
            .find(|f| f.column.source.as_deref() == Some(end.as_str()) && !f.column.nullable)
            .ok_or_else(|| {
                unsupported(
                    element,
                    format!(
                        "{near} does not hold the key of its {}: services follow an association from the class that refers to the other (its table has the foreign key)",
                        tuml_words(&name(end))
                    ),
                )
            })?;
        let target = participant(view.model, end);
        let target_view = view
            .classes
            .iter()
            .find(|v| v.class.id == target)
            .ok_or_else(|| unsupported(element, format!("{target} is not stored")))?;
        if params
            .iter()
            .any(|p| rust::ident(&rust::snake(&p.name)) == var)
            || [
                "item", "db", "tx", "id", "app", "params", "new", "changes", "other",
            ]
            .contains(&var.as_str())
        {
            return Err(unsupported(
                element,
                format!(
                    "the {} has the name of a parameter of the event or of the handler",
                    words.join(" ")
                ),
            ));
        }
        links.push(Link {
            path,
            var,
            from,
            key: key.ident.clone(),
            column: key.column.name.clone(),
            store: target_view.var.clone(),
            ty: target_view.name.clone(),
        });
    }
    Ok(links)
}

fn participant(model: &Model, end: &str) -> String {
    model
        .associations
        .iter()
        .flat_map(|a| &a.ends)
        .find(|e| e.id == end)
        .map(|e| e.participant.clone())
        .unwrap_or_default()
}

pub struct ClassView<'a> {
    pub class: &'a Class,
    pub table: &'a Table,
    /// Rust type name.
    pub name: String,
    /// Prefix of the store and handler functions: the table name.
    pub var: String,
    pub fields: Vec<Field<'a>>,
    pub machine: Option<(&'a StateMachine, String)>,
    pub rules: Vec<&'a Invariant>,
    pub events: Vec<Event<'a>>,
}

impl ClassView<'_> {
    pub fn state_field(&self) -> Option<&Field<'_>> {
        self.fields.iter().find(|f| f.role == Role::State)
    }
    /// Fields a client sets: all but the key and the state.
    pub fn editable(&self) -> impl Iterator<Item = &Field<'_>> {
        self.fields.iter().filter(|f| f.role == Role::Plain)
    }
    pub fn new_name(&self) -> String {
        format!("New{}", self.name)
    }
    pub fn changes_name(&self) -> String {
        format!("{}Changes", self.name)
    }
    pub fn params_name(&self, e: &Event<'_>) -> String {
        format!("{}{}", self.name, rust::pascal(&e.name))
    }
}

/// An enumeration to generate: a model enumeration or the states of a
/// machine.
pub struct EnumView {
    pub name: String,
    pub description: Option<String>,
    /// (variant, stored text, description)
    pub variants: Vec<(String, String, Option<String>)>,
    /// Stored in a column (needs its text form both ways).
    pub stored: bool,
}

pub struct View<'a> {
    pub model: &'a Model,
    pub platform: &'a Platform,
    pub classes: Vec<ClassView<'a>>,
    pub enums: Vec<EnumView>,
}

fn class_chain<'a>(model: &'a Model, class: &'a Class) -> Vec<&'a Class> {
    let mut chain = vec![class];
    let mut current = class;
    while let Some(sup) = &current.superclass {
        match model.classes.iter().find(|c| &c.id == sup) {
            Some(c) if !chain.iter().any(|x| x.id == c.id) => {
                chain.push(c);
                current = c;
            }
            _ => break,
        }
    }
    chain
}

fn enum_name(model: &Model, id: &str) -> Option<String> {
    model
        .enums
        .iter()
        .find(|e| e.id == id)
        .map(|e| rust::pascal(&e.name))
}

/// The Rust type of a value of a model type.
pub fn prim_type(model: &Model, t: &TypeRef) -> Option<(String, Ty)> {
    match t {
        TypeRef::PrimTypeRef { prim } => Some(match prim {
            PrimType::Bool => ("bool".into(), Ty::Bool),
            PrimType::Int => ("i64".into(), Ty::Int),
            PrimType::Decimal => ("Decimal".into(), Ty::Decimal),
            PrimType::String | PrimType::Id => ("String".into(), Ty::Text),
        }),
        TypeRef::EnumTypeRef { target } => {
            enum_name(model, target).map(|n| (n, Ty::Enum(target.clone())))
        }
        TypeRef::ClassTypeRef { .. } => None,
    }
}

fn sql_rust(t: &SqlType) -> &'static str {
    match t {
        SqlType::Uuid => "Uuid",
        SqlType::Text => "String",
        SqlType::BigInt => "i64",
        SqlType::Numeric => "Decimal",
        SqlType::Boolean => "bool",
    }
}

impl<'a> View<'a> {
    pub fn new(model: &'a Model, platform: &'a Platform) -> Result<View<'a>, CartridgeError> {
        let mut classes = Vec::new();
        let mut stored_enums = BTreeSet::new();
        let mut used_enums = BTreeSet::new();
        let mut machines = Vec::new();
        for table in &platform.database.tables {
            let Some(class) = model.classes.iter().find(|c| c.id == table.source) else {
                continue;
            };
            let chain = class_chain(model, class);
            let attrs: Vec<&Attribute> = chain.iter().flat_map(|c| c.attrs.iter()).collect();
            let machine = chain.iter().find_map(|c| c.statemachine.as_ref());
            let rules: Vec<&Invariant> = chain
                .iter()
                .rev()
                .flat_map(|c| c.invariants.iter())
                .collect();
            let name = rust::pascal(&class.name);
            let state_enum = machine.map(|m| format!("{name}{}", rust::pascal(&m.name)));
            let mut fields = Vec::new();
            for column in &table.columns {
                let attr = column
                    .source
                    .as_ref()
                    .and_then(|s| attrs.iter().copied().find(|a| &a.id == s));
                let is_state = machine.is_some_and(|m| column.source.as_ref() == Some(&m.id));
                let (role, base) = if column.primary_key && column.name == "id" {
                    (Role::Key, "Uuid".to_string())
                } else if is_state {
                    (Role::State, state_enum.clone().unwrap())
                } else {
                    let base = match attr {
                        Some(a) if a.kind == AttrKind::Value => match &a.r#type {
                            TypeRef::EnumTypeRef { target } => {
                                stored_enums.insert(target.clone());
                                enum_name(model, target).unwrap_or_default()
                            }
                            _ => sql_rust(&column.r#type).to_string(),
                        },
                        _ => sql_rust(&column.r#type).to_string(),
                    };
                    (Role::Plain, base)
                };
                // A bounded list: a `Vec`, whose size the rules check.
                let base = if column.max_elements.is_some() {
                    format!("Vec<{base}>")
                } else {
                    base
                };
                let ty = if column.nullable {
                    format!("Option<{base}>")
                } else {
                    base
                };
                fields.push(Field {
                    column,
                    ident: rust::ident(&column.name),
                    ty,
                    role,
                    attr,
                });
            }
            let mut events: Vec<Event<'a>> = Vec::new();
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
                        None => events.push(Event {
                            name: t.event.name.clone(),
                            method: rust::ident(&rust::snake(&t.event.name)),
                            params: &t.event.params,
                            transitions: vec![t],
                        }),
                    }
                }
                for e in &events {
                    if ["new", "apply", "violations"].contains(&e.method.as_str()) {
                        return Err(unsupported(
                            &m.id,
                            format!(
                                "the event `{}` has the name of a generated method; rename it",
                                e.name
                            ),
                        ));
                    }
                    for p in e.params {
                        if let TypeRef::EnumTypeRef { target } = &p.r#type {
                            used_enums.insert(target.clone());
                        }
                    }
                }
                machines.push((m, state_enum.clone().unwrap()));
            }
            classes.push(ClassView {
                class,
                table,
                name,
                var: table.name.clone(),
                fields,
                machine: machine.map(|m| (m, state_enum.unwrap())),
                rules,
                events,
            });
        }
        let mut enums = Vec::new();
        for e in &model.enums {
            let stored = stored_enums.contains(&e.id);
            if !stored && !used_enums.contains(&e.id) {
                continue;
            }
            enums.push(EnumView {
                name: rust::pascal(&e.name),
                description: e.description.clone(),
                variants: e
                    .literals
                    .iter()
                    .map(|l| (rust::pascal(&l.name), l.name.clone(), l.description.clone()))
                    .collect(),
                stored,
            });
        }
        for (m, name) in machines {
            enums.push(EnumView {
                name,
                description: Some(
                    m.description
                        .clone()
                        .unwrap_or_else(|| format!("The states of the life cycle `{}`.", m.name)),
                ),
                variants: m
                    .states
                    .iter()
                    .map(|s| (rust::pascal(&s.name), s.name.clone(), s.description.clone()))
                    .collect(),
                stored: true,
            });
        }
        Ok(View {
            model,
            platform,
            classes,
            enums,
        })
    }

    pub fn any_type(&self, name: &str) -> bool {
        self.classes.iter().any(|c| {
            c.fields.iter().any(|f| f.ty.contains(name))
                || c.events.iter().any(|e| {
                    e.params
                        .iter()
                        .any(|p| prim_type(self.model, &p.r#type).is_some_and(|(t, _)| t == name))
                })
        }) || self.model.queries.iter().any(|q| {
            q.params
                .iter()
                .any(|p| prim_type(self.model, &p.r#type).is_some_and(|(t, _)| t == name))
        })
    }
}

/// Names in guards, effects and rules of one class.
pub(crate) struct ClassScope<'v, 'a> {
    pub view: &'v View<'a>,
    pub class: &'v ClassView<'a>,
    pub params: &'a [Parameter],
    /// The objects the event reads values of (step 28d).
    pub links: &'v [Link],
}

impl Scope for ClassScope<'_, '_> {
    fn attr(&self, id: &str) -> Option<(String, Ty)> {
        let f = self
            .class
            .fields
            .iter()
            .find(|f| f.attr.is_some_and(|a| a.id == id))?;
        let a = f.attr?;
        if f.column.nullable || a.kind != AttrKind::Value || f.column.max_elements.is_some() {
            return None;
        }
        let (_, ty) = prim_type(self.view.model, &a.r#type)?;
        Some((format!("self.{}", f.ident), ty))
    }
    fn list(&self, id: &str) -> Option<(String, Ty)> {
        let f = self
            .class
            .fields
            .iter()
            .find(|f| f.attr.is_some_and(|a| a.id == id))?;
        f.column.max_elements?;
        let (_, ty) = prim_type(self.view.model, &f.attr?.r#type)?;
        Some((format!("self.{}", f.ident), ty))
    }
    fn param(&self, name: &str) -> Option<(String, Ty)> {
        // A value of an object reached through associations: a field of
        // the argument the handler loaded.
        if let Some((path, attr)) = qed_cartridge_api::procedure::parse_linked_input(name) {
            let link = self.links.iter().find(|l| l.path == path)?;
            let target = self.view.classes.iter().find(|v| v.name == link.ty)?;
            let f = target
                .fields
                .iter()
                .find(|f| f.attr.is_some_and(|a| a.id == attr))?;
            let a = f.attr?;
            if f.column.nullable || a.kind != AttrKind::Value || f.column.max_elements.is_some() {
                return None;
            }
            let (_, ty) = prim_type(self.view.model, &a.r#type)?;
            return Some((format!("{}.{}", link.var, f.ident), ty));
        }
        let p = self.params.iter().find(|p| p.name == name)?;
        let (_, ty) = prim_type(self.view.model, &p.r#type)?;
        Some((rust::ident(&rust::snake(name)), ty))
    }
    fn literal(&self, id: &str) -> Option<(String, String)> {
        let e = self
            .view
            .model
            .enums
            .iter()
            .find(|e| e.literals.iter().any(|l| l.id == id))?;
        let l = e.literals.iter().find(|l| l.id == id)?;
        Some((
            format!("{}::{}", rust::pascal(&e.name), rust::pascal(&l.name)),
            e.id.clone(),
        ))
    }
    fn call(&self, id: &str) -> Option<(String, Ty)> {
        functions::function(self.view.model, id)
    }
}

/// The operands of the top-level `||` (or else `&&`) of a condition, outside
/// parentheses, each with the operator before it (empty for the first).
fn top_level(cond: &str) -> Vec<(&'static str, &str)> {
    for op in ["||", "&&"] {
        let sep = format!(" {op} ");
        let mut parts: Vec<(&'static str, &str)> = Vec::new();
        let (mut depth, mut start, mut prev) = (0i32, 0usize, "");
        for (i, ch) in cond.char_indices() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ' ' if depth == 0 && cond[i..].starts_with(&sep) => {
                    parts.push((prev, &cond[start..i]));
                    prev = op;
                    start = i + sep.len();
                }
                _ => {}
            }
        }
        if !parts.is_empty() {
            parts.push((prev, &cond[start..]));
            return parts;
        }
    }
    vec![("", cond)]
}

/// A number as the model writes it: `negative 40`.
fn num(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

/// `(0..=1200)`, the Rust form of a range.
pub(crate) fn range_expr(r: &Range) -> String {
    format!("({}..={})", r.min, r.max)
}

/// The message of a value outside its range.
pub(crate) fn range_message(name: &str, r: &Range) -> String {
    format!(
        "the {} must be from {} to {}",
        tuml_words(name),
        num(r.min),
        num(r.max)
    )
}

pub(crate) fn tuml_words(name: &str) -> String {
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

/// The initial value of a field, as Rust, and whether building it calls a
/// function (then it is built lazily).
fn initial_value(
    view: &View<'_>,
    c: &ClassView<'_>,
    f: &Field<'_>,
) -> Result<Option<(String, bool)>, CartridgeError> {
    let Some(attr) = f.attr else { return Ok(None) };
    let Some(e) = &attr.initial else {
        return Ok(None);
    };
    let scope = ClassScope {
        links: &[],
        view,
        class: c,
        params: &[],
    };
    let (mut value, ty) = rust::expr(&attr.id, e, &scope)?;
    let (_, target) = prim_type(view.model, &attr.r#type)
        .ok_or_else(|| unsupported(&attr.id, "only values have initial values"))?;
    let mut call = matches!(ty, Ty::Decimal | Ty::Text);
    if target == Ty::Decimal && ty == Ty::Int {
        value = format!("Decimal::from({value})");
        call = true;
    }
    if ty == Ty::Text {
        value = format!("{value}.to_string()");
    }
    if f.column.nullable {
        value = format!("Some({value})");
    }
    Ok(Some((value, call)))
}

fn uses_param(e: &Expr, name: &str) -> bool {
    qed_model::expr::uses_param(e, name)
}

fn header(view: &View<'_>) -> String {
    format!(
        "// @generated by qed cartridge `rust-axum` from model {} version {}, profile `{}`.\n\
         // Do not edit: change the model, then run `qed gen`.\n",
        view.model.name, view.model.version, view.platform.profile
    )
}

pub fn header_for(view: &View<'_>) -> String {
    header(view)
}

fn doc_of(text: &Option<String>, indent: usize) -> String {
    text.as_deref()
        .map(|t| doc::rust(t, &pad(indent)))
        .unwrap_or_default()
}

fn gen_enum(e: &EnumView) -> String {
    let mut s = String::from("\n");
    s.push_str(&doc_of(&e.description, 0));
    s.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]\n");
    s.push_str(&format!("pub enum {} {{\n", e.name));
    for (variant, text, description) in &e.variants {
        s.push_str(&doc_of(description, 4));
        if variant != text {
            s.push_str(&format!("    #[serde(rename = {})]\n", rust::string(text)));
        }
        s.push_str(&format!("    {variant},\n"));
    }
    s.push_str("}\n");
    if !e.stored {
        return s;
    }
    s.push_str(&format!(
        "\nimpl {} {{\n    /// The stored text.\n    pub fn as_str(self) -> &'static str {{\n        match self {{\n",
        e.name
    ));
    for (variant, text, _) in &e.variants {
        s.push_str(&format!(
            "            {}::{variant} => {},\n",
            e.name,
            rust::string(text)
        ));
    }
    s.push_str("        }\n    }\n}\n");
    s.push_str(&format!(
        "\nimpl FromStr for {} {{\n    type Err = UnknownLiteral;\n\n    fn from_str(s: &str) -> Result<Self, Self::Err> {{\n        match s {{\n",
        e.name
    ));
    for (variant, text, _) in &e.variants {
        s.push_str(&format!(
            "            {} => Ok({}::{variant}),\n",
            rust::string(text),
            e.name
        ));
    }
    s.push_str("            _ => Err(UnknownLiteral(s.to_string())),\n        }\n    }\n}\n");
    s
}

fn gen_struct(c: &ClassView<'_>) -> String {
    let has_initial = |f: &Field<'_>| f.attr.is_some_and(|a| a.initial.is_some());
    let mut s = String::from("\n");
    s.push_str(&doc_of(&c.class.description, 0));
    s.push_str("#[derive(Debug, Clone, PartialEq, Serialize)]\n");
    s.push_str(&format!("pub struct {} {{\n", c.name));
    for f in &c.fields {
        s.push_str(&doc_of(&f.column.comment, 4));
        s.push_str(&format!("    pub {}: {},\n", f.ident, f.ty));
    }
    s.push_str("}\n");

    let empty = c.editable().next().is_none();
    s.push_str(&format!(
        "\n/// A new {}, as a client creates it.\n#[derive(Debug, Deserialize)]\n#[serde(deny_unknown_fields)]\npub struct {} {{{}",
        c.class.name,
        c.new_name(),
        if empty { "" } else { "\n" }
    ));
    for f in c.editable() {
        if has_initial(f) {
            // Absent: the initial value of the model.
            if f.column.nullable {
                s.push_str("    #[serde(default, deserialize_with = \"present\")]\n");
            } else {
                s.push_str("    #[serde(default)]\n");
            }
            s.push_str(&format!("    pub {}: Option<{}>,\n", f.ident, f.ty));
            continue;
        }
        // A list is empty unless given.
        if f.column.nullable || f.column.max_elements.is_some() {
            s.push_str("    #[serde(default)]\n");
        }
        s.push_str(&format!("    pub {}: {},\n", f.ident, f.ty));
    }
    s.push_str("}\n");

    s.push_str(&format!(
        "\n/// Changes to {}: absent fields stay as they are{}.\n#[derive(Debug, Deserialize)]\n#[serde(deny_unknown_fields)]\npub struct {} {{{}",
        c.class.name,
        if c.machine.is_some() {
            "; the state changes only through events"
        } else {
            ""
        },
        c.changes_name(),
        if empty { "" } else { "\n" }
    ));
    for f in c.editable() {
        if f.column.nullable {
            s.push_str("    #[serde(default, deserialize_with = \"present\")]\n");
            s.push_str(&format!("    pub {}: Option<{}>,\n", f.ident, f.ty));
        } else {
            s.push_str("    #[serde(default)]\n");
            s.push_str(&format!("    pub {}: Option<{}>,\n", f.ident, f.ty));
        }
    }
    s.push_str("}\n");
    s
}

fn gen_params(view: &View<'_>, c: &ClassView<'_>) -> Result<String, CartridgeError> {
    let mut s = String::new();
    for e in &c.events {
        if e.params.is_empty() {
            continue;
        }
        s.push_str(&format!(
            "\n/// The parameters of `{}`.\n#[derive(Debug, Deserialize)]\n#[serde(deny_unknown_fields)]\npub struct {} {{\n",
            e.name,
            c.params_name(e)
        ));
        for p in e.params {
            let (ty, _) = prim_type(view.model, &p.r#type).ok_or_else(|| {
                unsupported(
                    &e.transitions[0].id,
                    format!("parameter {} has a class type", p.name),
                )
            })?;
            s.push_str(&format!(
                "    pub {}: {ty},\n",
                rust::ident(&rust::snake(&p.name))
            ));
        }
        s.push_str("}\n");
    }
    Ok(s)
}

const SUPPORT: &str = r#"
/// A rule of the model that does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Violation {
    /// The rule's id in the model.
    pub element: &'static str,
    pub message: &'static str,
}

/// An event that cannot happen now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    /// The state machine or transition involved, by its id in the model.
    pub element: &'static str,
    pub message: String,
}
"#;

const RULE: &str = r#"
impl Violation {
    fn rule(element: &'static str, message: &'static str) -> Self {
        Violation { element, message }
    }
}
"#;

const CONDITION: &str = r#"
/// Refuse an event whose condition does not hold.
fn refuse(element: &'static str, message: &str) -> Result<(), Refusal> {
    Err(Refusal {
        element,
        message: message.to_string(),
    })
}
"#;

const NOT_ALLOWED: &str = r#"
/// Refuse an event that cannot happen in the current state.
fn not_allowed(element: &'static str, event: &str, state: &str) -> Result<(), Refusal> {
    Err(Refusal {
        element,
        message: format!("{event} cannot happen in the state {state}"),
    })
}
"#;

const UNKNOWN: &str = r#"
/// Stored text that is not one of an enumeration's values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownLiteral(pub String);

impl fmt::Display for UnknownLiteral {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown value {:?}", self.0)
    }
}

impl std::error::Error for UnknownLiteral {}
"#;

const PRESENT: &str = r#"
/// A field that is present in a request, possibly as `null`: `Some(None)`
/// clears an optional value, an absent field keeps it.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
"#;

/// `src/model.rs`.
pub fn model_rs(view: &View<'_>) -> Result<String, CartridgeError> {
    let mut s = header(view);
    s.push_str(&format!(
        "//! The domain of `{}`: one type per class, with its rules and its life\n\
         //! cycle. Pure code, without storage or HTTP, generated from the model.\n",
        view.model.name
    ));
    let stored_enums = view.enums.iter().any(|e| e.stored);
    let nullable = view
        .classes
        .iter()
        .any(|c| c.editable().any(|f| f.column.nullable));
    let mut uses = Vec::new();
    if stored_enums {
        uses.push("use std::fmt;\nuse std::str::FromStr;\n".to_string());
    }
    let mut external = Vec::new();
    if view.any_type("Decimal") {
        external.push("use rust_decimal::Decimal;".to_string());
    }
    if nullable {
        external.push("use serde::{Deserialize, Deserializer, Serialize};".to_string());
    } else {
        external.push("use serde::{Deserialize, Serialize};".to_string());
    }
    external.push("use uuid::Uuid;".to_string());
    s.push('\n');
    for u in &uses {
        s.push_str(u);
        s.push('\n');
    }
    s.push_str(&external.join("\n"));
    s.push('\n');
    s.push_str(SUPPORT);
    let any_condition = view.classes.iter().any(|c| {
        c.events.iter().any(|e| {
            let mut handled = BTreeSet::new();
            let mut guarded = BTreeSet::new();
            for t in &e.transitions {
                if t.guard.is_some() {
                    guarded.insert(&t.source);
                } else {
                    handled.insert(&t.source);
                }
            }
            guarded.iter().any(|g| !handled.contains(g))
        })
    });
    let any_not_allowed = view.classes.iter().any(|c| {
        c.machine.as_ref().is_some_and(|(m, _)| {
            c.events.iter().any(|e| {
                let sources: BTreeSet<&String> = e.transitions.iter().map(|t| &t.source).collect();
                m.states.len() > sources.len()
            })
        })
    });
    let any_range = view.classes.iter().any(|c| {
        c.fields
            .iter()
            .any(|f| f.attr.is_some_and(|a| a.range.is_some()))
    });
    let any_param_range = view.classes.iter().any(|c| {
        c.events
            .iter()
            .any(|e| e.params.iter().any(|p| p.range.is_some()))
    }) || view.model.queries.iter().any(|q| {
        q.params
            .iter()
            .any(|p| p.range.is_some() || p.length.is_some())
    });
    if any_range || view.classes.iter().any(|c| !c.rules.is_empty()) {
        s.push_str(RULE);
    }
    if any_condition || any_param_range {
        s.push_str(CONDITION);
    }
    if any_not_allowed {
        s.push_str(NOT_ALLOWED);
    }
    if stored_enums {
        s.push_str(UNKNOWN);
    }
    if nullable {
        s.push_str(PRESENT);
    }
    for e in &view.enums {
        s.push_str(&gen_enum(e));
    }
    s.push_str(&functions::gen_functions(view)?);
    for c in &view.classes {
        s.push_str(&gen_struct(c));
        s.push_str(&gen_params(view, c)?);
        s.push_str(&gen_impl(view, c)?);
        s.push_str(&crate::query::model_part(view, c)?);
    }
    Ok(s)
}
