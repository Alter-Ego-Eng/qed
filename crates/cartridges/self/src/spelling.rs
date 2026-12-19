//! Spelling of types, identifiers, documentation and catalogues in the
//! generated Rust and Lean.

use super::*;
use qed_cartridge_api::targets::{self, Target, ValueKind};

/// The encoder of an attribute's value; `rec`: the union being defined,
/// whose own values use its function (its instance does not exist yet).
pub(crate) fn lean_enc(a: &Attribute, rec: Option<&str>) -> String {
    let base = base_type(a, false);
    let f = match rec {
        Some(r) if r == base => format!("{r}.toJsonImpl"),
        _ => "toJson".to_string(),
    };
    match (a.multiplicity.lower, a.multiplicity.upper) {
        (_, None) => format!("(Json.ofArray {f})"),
        (0, Some(1)) => format!("(Json.ofOption {f})"),
        _ => f,
    }
}

pub(crate) fn lean_dec(a: &Attribute, rec: Option<&str>) -> String {
    let base = base_type(a, false);
    let f = match rec {
        Some(r) if r == base => format!("{r}.fromJsonImpl"),
        _ => "fromJson?".to_string(),
    };
    match (a.multiplicity.lower, a.multiplicity.upper) {
        (_, None) => format!("(Json.toArray {f})"),
        (0, Some(1)) => format!("(Json.toOption {f})"),
        _ => f,
    }
}

/// Every value of an enumeration, its name and its description, so that a
/// model listing things (the rules of `model/self/diagnostics.tuml`) is
/// read as data: `ALL`, `name`, `description`.
pub(crate) fn rust_catalogue(e: &Enum) -> String {
    // One value per line, whatever rustfmt would choose for the width.
    let mut s = format!(
        "\nimpl {} {{\n    /// Every value, in the order of the model.\n    #[rustfmt::skip]\n    pub const ALL: [Self; {}] = [\n",
        e.name,
        e.literals.len()
    );
    for l in &e.literals {
        s.push_str(&format!("        Self::{},\n", l.name));
    }
    s.push_str("    ];\n");
    s.push_str("\n    /// The value's name in the model.\n    pub fn name(&self) -> &'static str {\n        match self {\n");
    for l in &e.literals {
        s.push_str(&format!(
            "            Self::{} => \"{}\",\n",
            l.name, l.name
        ));
    }
    s.push_str("        }\n    }\n\n    /// The value's description in the model (empty if it has none).\n    pub fn description(&self) -> &'static str {\n        match self {\n");
    for l in &e.literals {
        let text = format!("{:?}", l.description.as_deref().unwrap_or(""));
        let arm = format!("            Self::{} => {text},", l.name);
        // rustfmt (style 2024) puts an arm longer than 100 columns in a block.
        if arm.chars().count() > 100 {
            s.push_str(&format!(
                "            Self::{} => {{\n                {text}\n            }}\n",
                l.name
            ));
        } else {
            s.push_str(&arm);
            s.push('\n');
        }
    }
    s.push_str("        }\n    }\n}\n");
    s
}

/// The Lean counterpart of [`rust_catalogue`]: `all`, `name`, `description`.
pub(crate) fn lean_catalogue(e: &Enum) -> String {
    let n = &e.name;
    let mut s = format!(
        "\n/-- Every value, in the order of the model. -/\ndef {n}.all : _root_.List {n} :=\n  ["
    );
    let values: Vec<String> = e
        .literals
        .iter()
        .map(|l| format!(".{}", lean_ident(&l.name)))
        .collect();
    s.push_str(&values.join(", "));
    s.push_str(&format!(
        "]\n\n/-- The value's name in the model. -/\ndef {n}.name : {n} → _root_.String\n"
    ));
    for l in &e.literals {
        s.push_str(&format!("  | .{} => \"{}\"\n", lean_ident(&l.name), l.name));
    }
    s.push_str(&format!(
        "\n/-- The value's description in the model (empty if it has none). -/\ndef {n}.description : {n} → _root_.String\n"
    ));
    for l in &e.literals {
        s.push_str(&format!(
            "  | .{} => {}\n",
            lean_ident(&l.name),
            lean_string(l.description.as_deref().unwrap_or(""))
        ));
    }
    s
}

/// A Lean string literal.
pub(crate) fn lean_string(t: &str) -> String {
    let mut s = String::from("\"");
    for c in t.chars() {
        match c {
            '\\' => s.push_str("\\\\"),
            '"' => s.push_str("\\\""),
            '\n' => s.push_str("\\n"),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

pub(crate) fn rust_doc(text: &Option<String>, indent: &str) -> String {
    text.as_deref()
        .map(|t| qed_cartridge_api::doc::rust(t, indent))
        .unwrap_or_default()
}

/// A Lean name, escaped (`«class»`) if it is a reserved word of
/// `model/targets/lean.tuml`. JSON keys stay the plain name.
pub(crate) fn lean_ident(name: &str) -> String {
    qed_cartridge_api::targets::escape(qed_cartridge_api::targets::lean(), name)
}

pub(crate) fn lean_doc(text: &Option<String>, indent: &str) -> String {
    text.as_deref()
        .map(|t| qed_cartridge_api::doc::lean(t, indent))
        .unwrap_or_default()
}

/// The target whose types a generated file is written in.
fn target(rust: bool) -> &'static Target {
    if rust {
        targets::rust()
    } else {
        targets::lean()
    }
}

/// The kind of value of a primitive type.
fn prim_kind(p: &PrimType) -> ValueKind {
    match p {
        PrimType::Bool => ValueKind::TruthValues,
        PrimType::Int => ValueKind::Integers,
        PrimType::Decimal => ValueKind::Decimals,
        PrimType::String => ValueKind::Texts,
        PrimType::Id => ValueKind::Identifiers,
    }
}

/// A primitive type, as the Rust (`rust`) or Lean target spells it.
pub(crate) fn prim_type(p: &PrimType, rust: bool) -> String {
    targets::spell(target(rust), prim_kind(p), "")
}

/// A list of `held`, as the Rust (`rust`) or Lean target spells it.
pub(crate) fn list_of(held: &str, rust: bool) -> String {
    targets::spell(target(rust), ValueKind::Lists, held)
}

pub(crate) fn base_type(a: &Attribute, rust: bool) -> String {
    let kind = if a.kind == AttrKind::Ref {
        ValueKind::Identifiers
    } else {
        match &a.r#type {
            TypeRef::PrimTypeRef { prim } => prim_kind(prim),
            TypeRef::EnumTypeRef { target } | TypeRef::ClassTypeRef { target } => {
                return target.clone();
            }
        }
    };
    targets::spell(target(rust), kind, "")
}

/// The type of an attribute: its base type, held by the forms its
/// multiplicity needs (`Vec<…>`, `Option<…>`), as the target spells them.
fn wrapped(a: &Attribute, base: &str, rust: bool) -> String {
    let form = match (a.multiplicity.lower, a.multiplicity.upper) {
        (_, None) => ValueKind::Lists,
        (0, Some(1)) => ValueKind::OptionalValues,
        _ => return base.to_string(),
    };
    targets::spell(target(rust), form, base)
}

/// `boxed_in`: the tagged union being generated, whose direct self-references need a `Box`.
pub(crate) fn rust_type(a: &Attribute, boxed_in: Option<&str>) -> String {
    let mut base = base_type(a, true);
    let many = a.multiplicity.upper.is_none();
    if !many && boxed_in == Some(base.as_str()) {
        base = targets::spell(targets::rust(), ValueKind::OwnKind, &base);
    }
    wrapped(a, &base, true)
}

/// A list of the union being defined (`args: list of Expr` in `Expr`).
pub(crate) fn is_self_list(a: &Attribute, union: &str) -> bool {
    a.kind == AttrKind::Value
        && a.multiplicity.upper.is_none()
        && matches!(&a.r#type, TypeRef::ClassTypeRef { target } if target == union)
}

pub(crate) fn lean_type(a: &Attribute) -> String {
    wrapped(a, &base_type(a, false), false)
}

/// `an Expr`, `a Value`: the class name with its article, for documentation.
pub(crate) fn article_name(name: &str) -> String {
    let an = name.starts_with(['A', 'E', 'I', 'O', 'U']);
    format!("{} {name}", if an { "an" } else { "a" })
}
