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

fn gen_impl(view: &View<'_>, c: &ClassView<'_>) -> Result<String, CartridgeError> {
    let mut s = format!("\nimpl {} {{\n", c.name);
    // new
    s.push_str(&format!(
        "    /// A new {}{}.\n",
        c.class.name,
        if c.machine.is_some() {
            ", in its initial state"
        } else {
            ""
        }
    ));
    s.push_str(&layout::signature(
        4,
        "pub fn new",
        &[
            "id: Uuid".to_string(),
            format!(
                "{}: {}",
                if c.editable().next().is_none() {
                    "_new"
                } else {
                    "new"
                },
                c.new_name()
            ),
        ],
        " -> Self",
    ));
    let mut inits = Vec::new();
    for f in &c.fields {
        inits.push(match f.role {
            Role::Key => "id".to_string(),
            Role::State => {
                let (m, en) = c.machine.as_ref().unwrap();
                let initial = m
                    .states
                    .iter()
                    .find(|st| st.id == m.initial)
                    .ok_or_else(|| {
                        unsupported(&m.id, "the initial state is not one of the states")
                    })?;
                format!("{}: {en}::{}", f.ident, rust::pascal(&initial.name))
            }
            Role::Plain => match initial_value(view, c, f)? {
                Some((value, false)) => format!("{0}: new.{0}.unwrap_or({value})", f.ident),
                Some((value, true)) => {
                    format!("{0}: new.{0}.unwrap_or_else(|| {value})", f.ident)
                }
                None => format!("{}: new.{}", f.ident, f.ident),
            },
        });
    }
    s.push_str(&format!(
        "        {}\n    }}\n",
        layout::struct_lit(8, &c.name, &inits)
    ));

    // apply
    let editable: Vec<&Field<'_>> = c.editable().collect();
    s.push_str("\n    /// Apply the changes of an update.\n");
    let changes = if editable.is_empty() {
        "_changes"
    } else {
        "changes"
    };
    s.push_str(&layout::signature(
        4,
        "pub fn apply",
        &[
            "&mut self".to_string(),
            format!("{changes}: {}", c.changes_name()),
        ],
        "",
    ));
    for f in &editable {
        s.push_str(&format!(
            "        if let Some(value) = changes.{} {{\n            self.{} = value;\n        }}\n",
            f.ident, f.ident
        ));
    }
    s.push_str("    }\n");

    // violations
    s.push_str("\n    /// The rules of the model that do not hold for this object.\n");
    s.push_str("    pub fn violations(&self) -> Vec<Violation> {\n");
    let ranged: Vec<(&Field<'_>, &Attribute, &Range)> = c
        .fields
        .iter()
        .filter_map(|f| {
            let a = f.attr?;
            Some((f, a, a.range.as_ref()?))
        })
        .collect();
    // Sizes: the most values of a list, the most characters of a text.
    let sized: Vec<(&Field<'_>, &Attribute)> = c
        .fields
        .iter()
        .filter_map(|f| {
            let a = f.attr?;
            (f.column.max_elements.is_some() || f.column.max_length.is_some()).then_some((f, a))
        })
        .collect();
    if c.rules.is_empty() && ranged.is_empty() && sized.is_empty() {
        s.push_str("        Vec::new()\n    }\n");
    } else {
        s.push_str("        let mut violations = Vec::new();\n");
        for (f, a) in &sized {
            let mut checks = Vec::new();
            if let Some(n) = f.column.max_elements {
                checks.push((
                    format!("self.{}.len() > {n}", f.ident),
                    format!("the {} must hold at most {n} values", tuml_words(&a.name)),
                ));
            }
            if let Some(n) = f.column.max_length {
                let cond = match (f.column.max_elements.is_some(), f.column.nullable) {
                    (true, _) => {
                        format!("self.{}.iter().any(|v| v.chars().count() > {n})", f.ident)
                    }
                    (false, true) => {
                        format!(
                            "self.{}.as_ref().is_some_and(|v| v.chars().count() > {n})",
                            f.ident
                        )
                    }
                    (false, false) => format!("self.{}.chars().count() > {n}", f.ident),
                };
                checks.push((
                    cond,
                    format!(
                        "the {} must have at most {n} characters",
                        tuml_words(&a.name)
                    ),
                ));
            }
            for (cond, message) in checks {
                s.push_str(&format!("        if {cond} {{\n"));
                let call = layout::list(
                    12,
                    "violations.push(Violation::rule(",
                    &[rust::string(&a.id), rust::string(&message)],
                    "));",
                    CALL - "Violation::rule()".len(),
                );
                s.push_str(&format!("            {call}\n        }}\n"));
            }
        }
        for (f, a, r) in &ranged {
            let cond = if f.column.max_elements.is_some() {
                format!(
                    "self.{}.iter().any(|v| !{}.contains(v))",
                    f.ident,
                    range_expr(r)
                )
            } else if f.column.nullable {
                format!(
                    "self.{}.is_some_and(|v| !{}.contains(&v))",
                    f.ident,
                    range_expr(r)
                )
            } else {
                format!("!{}.contains(&self.{})", range_expr(r), f.ident)
            };
            s.push_str(&format!("        if {cond} {{\n"));
            let call = layout::list(
                12,
                "violations.push(Violation::rule(",
                &[
                    rust::string(&a.id),
                    rust::string(&range_message(&a.name, r)),
                ],
                "));",
                // The whole `Violation::rule(..)` is the argument of `push`.
                CALL - "Violation::rule()".len(),
            );
            s.push_str(&format!("            {call}\n        }}\n"));
        }
        let scope = ClassScope {
            view,
            class: c,
            params: &[],
        };
        for r in &c.rules {
            let (cond, _) = rust::expr(&r.id, &r.expr, &scope)?;
            let text =
                qed_model::tuml::rule_condition(r).map_err(|e| unsupported(&r.id, e.message))?;
            let message = format!("rule \"{}\": {}", tuml_words(&r.name), text);
            let holds = format!("let holds = {cond};");
            let parts = top_level(&cond);
            if 8 + holds.len() <= layout::WIDTH {
                s.push_str(&format!("        {holds}\n"));
            } else if parts.len() > 1
                && 20 + parts[0].1.len() <= layout::WIDTH
                && parts[1..]
                    .iter()
                    .all(|(op, p)| 12 + op.len() + 1 + p.len() < layout::WIDTH)
            {
                // As rustfmt does: one operand of the `||` or `&&` per line.
                s.push_str(&format!("        let holds = {}\n", parts[0].1));
                let last = parts.len() - 1;
                for (i, (op, p)) in parts[1..].iter().enumerate() {
                    let end = if i + 1 == last { ";" } else { "" };
                    s.push_str(&format!("            {op} {p}{end}\n"));
                }
            } else {
                s.push_str(&format!("        let holds =\n            {cond};\n"));
            }
            s.push_str("        if !holds {\n");
            let call = layout::list(
                12,
                "violations.push(Violation::rule(",
                &[rust::string(&r.id), rust::string(&message)],
                "));",
                // The whole `Violation::rule(..)` is the argument of `push`.
                CALL - "Violation::rule()".len(),
            );
            s.push_str(&format!("            {call}\n        }}\n"));
        }
        s.push_str("        violations\n    }\n");
    }

    // events
    if let Some((m, en)) = &c.machine {
        let state = c.state_field().map(|f| f.ident.clone()).unwrap_or_default();
        for e in &c.events {
            s.push_str(&gen_event(view, c, m, en, &state, e)?);
        }
    }
    s.push_str("}\n");
    Ok(s)
}

fn gen_event(
    view: &View<'_>,
    c: &ClassView<'_>,
    m: &StateMachine,
    en: &str,
    state: &str,
    e: &Event<'_>,
) -> Result<String, CartridgeError> {
    let state_name = |id: &str| {
        m.states
            .iter()
            .find(|st| st.id == id)
            .map(|st| rust::pascal(&st.name))
            .unwrap_or_default()
    };
    let mut params = vec!["&mut self".to_string()];
    for p in e.params {
        let (ty, _) = prim_type(view.model, &p.r#type)
            .ok_or_else(|| unsupported(&m.id, format!("parameter {} has a class type", p.name)))?;
        let used = p.range.is_some()
            || p.length.is_some()
            || e.transitions.iter().any(|t| {
                t.guard.as_ref().is_some_and(|g| uses_param(g, &p.name))
                    || t.effect.iter().any(|a| uses_param(&a.value, &p.name))
                    || t.updates
                        .iter()
                        .any(|u| u.value.as_ref().is_some_and(|v| uses_param(v, &p.name)))
            });
        let name = rust::ident(&rust::snake(&p.name));
        params.push(if used {
            format!("{name}: {ty}")
        } else {
            format!("_{name}: {ty}")
        });
    }
    let mut s = format!("\n    /// The event `{}`.\n", e.name);
    s.push_str(&layout::signature(
        4,
        &format!("pub fn {}", e.method),
        &params,
        " -> Result<(), Refusal>",
    ));
    // Parameters outside their ranges are refused before anything else.
    for p in e.params {
        let Some(r) = &p.range else { continue };
        let name = rust::ident(&rust::snake(&p.name));
        s.push_str(&format!(
            "        if !{}.contains(&{name}) {{\n",
            range_expr(r)
        ));
        let call = layout::list(
            12,
            "return refuse(",
            &[
                rust::string(&e.transitions[0].id),
                rust::string(&range_message(&p.name, r)),
            ],
            ");",
            CALL,
        );
        s.push_str(&format!("            {call}\n        }}\n"));
    }
    // Texts longer than their length are refused too.
    for p in e.params {
        let Some(n) = p.length else { continue };
        let name = rust::ident(&rust::snake(&p.name));
        s.push_str(&format!("        if {name}.chars().count() > {n} {{\n"));
        let call = layout::list(
            12,
            "return refuse(",
            &[
                rust::string(&e.transitions[0].id),
                rust::string(&format!(
                    "the {} must have at most {n} characters",
                    tuml_words(&p.name)
                )),
            ],
            ");",
            CALL,
        );
        s.push_str(&format!("            {call}\n        }}\n"));
    }
    s.push_str(&format!("        match self.{state} {{\n"));
    let scope = ClassScope {
        view,
        class: c,
        params: e.params,
    };
    // Sources whose transitions are all guarded: when no guard holds, the
    // event is refused with the conditions it needs.
    let mut guarded_only: Vec<(String, Vec<&Transition>)> = Vec::new();
    let mut handled = BTreeSet::new();
    for t in &e.transitions {
        if let Some(call) = t.calls.first() {
            return Err(unsupported(
                &t.id,
                format!(
                    "the operation {} is a bridge: services do not bind operations to libraries yet (embedded C and no_std Rust do)",
                    tuml_words(&call.operation)
                ),
            ));
        }
        let source = state_name(&t.source);
        let arm = match &t.guard {
            Some(g) => {
                let (cond, _) = rust::expr(&t.id, g, &scope)?;
                format!("{en}::{source} if {cond} => {{")
            }
            None => format!("{en}::{source} => {{"),
        };
        if 12 + arm.len() > layout::WIDTH {
            return Err(unsupported(
                &t.id,
                "the condition is too long for the generated layout; split it into a rule",
            ));
        }
        s.push_str(&format!("            {arm}\n"));
        // Effects see the values from before the event.
        let mut assigns: Vec<(String, String, &str)> = Vec::new();
        for a in &t.effect {
            let f = c
                .fields
                .iter()
                .find(|f| f.attr.is_some_and(|x| x.id == a.target))
                .ok_or_else(|| unsupported(&t.id, format!("{} is not stored", a.target)))?;
            let attr = f.attr.unwrap();
            let (_, target_ty) = prim_type(view.model, &attr.r#type)
                .ok_or_else(|| unsupported(&t.id, "only values can be assigned"))?;
            let (mut value, ty) = rust::expr(&t.id, &a.value, &scope)?;
            if target_ty == Ty::Decimal && ty == Ty::Int {
                value = format!("Decimal::from({value})");
            }
            if ty == Ty::Text {
                value = match &a.value {
                    Expr::StringLit { .. } => format!("{value}.to_string()"),
                    _ => format!("{value}.clone()"),
                };
            }
            if f.column.nullable {
                value = format!("Some({value})");
            }
            assigns.push((format!("self.{} = ", f.ident), value, ";"));
        }
        for u in &t.updates {
            let f = c
                .fields
                .iter()
                .find(|f| {
                    f.attr.is_some_and(|x| x.id == u.target) && f.column.max_elements.is_some()
                })
                .ok_or_else(|| unsupported(&t.id, format!("{} is not a stored list", u.target)))?;
            let Some(x) = &u.value else {
                assigns.push((format!("self.{}.clear()", f.ident), String::new(), ";"));
                continue;
            };
            let (_, target_ty) = prim_type(view.model, &f.attr.unwrap().r#type)
                .ok_or_else(|| unsupported(&t.id, "only values can be added to a list"))?;
            let (mut value, ty) = rust::expr(&t.id, x, &scope)?;
            if target_ty == Ty::Decimal && ty == Ty::Int {
                value = format!("Decimal::from({value})");
            }
            if ty == Ty::Text {
                value = match x {
                    Expr::StringLit { .. } => format!("{value}.to_string()"),
                    _ => format!("{value}.clone()"),
                };
            }
            assigns.push((format!("self.{}.push(", f.ident), value, ");"));
        }
        // Effects read the values from before the event: with more than one,
        // every value is computed first.
        if assigns.len() == 1 {
            for (head, value, tail) in &assigns {
                s.push_str(&format!("                {head}{value}{tail}\n"));
            }
        } else {
            let mut names = Vec::new();
            for (i, (_, value, _)) in assigns.iter().enumerate() {
                if value.is_empty() {
                    names.push(String::new());
                } else {
                    s.push_str(&format!("                let value_{i} = {value};\n"));
                    names.push(format!("value_{i}"));
                }
            }
            for ((head, _, tail), name) in assigns.iter().zip(&names) {
                s.push_str(&format!("                {head}{name}{tail}\n"));
            }
        }
        s.push_str(&format!(
            "                self.{state} = {en}::{};\n                Ok(())\n            }}\n",
            state_name(&t.target)
        ));
        if t.guard.is_some() {
            match guarded_only.iter_mut().find(|(src, _)| *src == source) {
                Some((_, ts)) => ts.push(t),
                None => guarded_only.push((source.clone(), vec![t])),
            }
        } else {
            handled.insert(source.clone());
        }
    }
    for (source, ts) in &guarded_only {
        if handled.contains(source) {
            continue;
        }
        let mut conditions = Vec::new();
        for t in ts {
            if let Some(text) =
                qed_model::tuml::guard_condition(t).map_err(|x| unsupported(&t.id, x.message))?
            {
                conditions.push(text);
            }
        }
        let message = format!(
            "{} needs this condition, which does not hold: {}",
            e.name,
            conditions.join(" or ")
        );
        s.push_str(&layout::arm(
            12,
            &format!("{en}::{source}"),
            "refuse",
            &[rust::string(&ts[0].id), rust::string(&message)],
        ));
        handled.insert(source.clone());
    }
    if m.states.len() > handled.len() {
        s.push_str(&layout::arm(
            12,
            "state",
            "not_allowed",
            &[
                rust::string(&m.id),
                rust::string(&e.name),
                "state.as_str()".to_string(),
            ],
        ));
    }
    s.push_str("        }\n    }\n");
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
    for c in &view.classes {
        s.push_str(&gen_struct(c));
        s.push_str(&gen_params(view, c)?);
        s.push_str(&gen_impl(view, c)?);
        s.push_str(&crate::query::model_part(view, c)?);
    }
    Ok(s)
}
