//! Canonical IR JSON: keys sorted, absent values written as `null`,
//! two-space indentation, trailing newline. Byte-identical to what Lean's
//! derived `ToJson` produces after sorting, so Rust and Lean agree exactly.

use serde::{Serialize, de::DeserializeOwned};

/// Serialize any IR value to canonical JSON text.
pub fn to_string<T: Serialize>(value: &T) -> serde_json::Result<String> {
    // `serde_json::Value` objects are BTreeMaps (no `preserve_order`), so
    // converting first yields sorted keys at every level.
    let value = serde_json::to_value(value)?;
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    Ok(text)
}

/// Parse IR JSON (canonical or not).
pub fn from_str<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(text)
}

/// Re-format IR JSON text into canonical form, validating it against `T`.
pub fn reformat<T: Serialize + DeserializeOwned>(text: &str) -> serde_json::Result<String> {
    to_string(&from_str::<T>(text)?)
}

/// JSON Schema (draft 2020-12) of the IR exchange format, in canonical form.
pub fn ir_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::ir::Model);
    schema.insert("$id".into(), "https://qed.dev/schema/ir/v1.json".into());
    schema.insert("title".into(), "qed IR v1".into());
    to_string(&schema)
}

/// The IR's packages, each with the types it declares (step 32c): the
/// root package first, then the packages it uses.
fn ir_packages() -> [(&'static str, &'static [&'static str]); 5] {
    [
        ("qed", crate::ir::DECLARED),
        ("expressions", crate::expressions::DECLARED),
        ("types", crate::types::DECLARED),
        ("machines", crate::machines::DECLARED),
        ("instances", crate::instances::DECLARED),
    ]
}

/// The JSON Schema of the IR in one file per package (step 32c), as
/// `(path, text)` pairs relative to a reference directory:
/// `ir.v1.schema.json`, a root of a few lines, and `ir/PACKAGE.v1.schema.json`,
/// each holding the definitions of the types its package declares and
/// naming the others by `$ref` across files. [`ir_schema`] is the same
/// schema in one file, for tools that do not follow references.
pub fn ir_schema_files() -> serde_json::Result<Vec<(String, String)>> {
    use serde_json::{Map, Value};
    let bundle = serde_json::to_value(schemars::schema_for!(crate::ir::Model))?;
    let Value::Object(mut root) = bundle else {
        unreachable!("a schema is an object")
    };
    let draft = root.remove("$schema").unwrap_or(Value::Null);
    let mut defs = match root.remove("$defs") {
        Some(Value::Object(d)) => d,
        _ => Map::new(),
    };
    // The root type is a definition of its package like any other.
    defs.insert("Model".into(), Value::Object(root));
    let packages = ir_packages();
    let owner = |name: &str| {
        packages
            .iter()
            .find(|(_, declared)| declared.contains(&name))
            .map_or("qed", |(p, _)| *p)
    };
    fn relink(v: &mut Value, here: &str, owner: &dyn Fn(&str) -> &'static str) {
        match v {
            Value::Object(o) => {
                if let Some(Value::String(r)) = o.get_mut("$ref")
                    && let Some(name) = r.strip_prefix("#/$defs/")
                    && owner(name) != here
                {
                    *r = format!("{}.v1.schema.json#/$defs/{name}", owner(name));
                }
                o.values_mut().for_each(|v| relink(v, here, owner));
            }
            Value::Array(a) => a.iter_mut().for_each(|v| relink(v, here, owner)),
            _ => {}
        }
    }
    let mut files = vec![];
    let mut head = Map::new();
    head.insert("$schema".into(), draft.clone());
    head.insert(
        "$id".into(),
        "https://qed.dev/schema/ir.v1.schema.json".into(),
    );
    head.insert("title".into(), "qed IR v1".into());
    head.insert(
        "description".into(),
        "A qed model: the root of the IR schema, whose packages are in `ir/`.".into(),
    );
    head.insert("$ref".into(), "ir/qed.v1.schema.json#/$defs/Model".into());
    files.push(("ir.v1.schema.json".to_string(), to_string(&head)?));
    for (package, _) in packages {
        let mut own = Map::new();
        for (name, def) in &defs {
            if owner(name) == package {
                let mut def = def.clone();
                relink(&mut def, package, &owner);
                own.insert(name.clone(), def);
            }
        }
        let mut file = Map::new();
        file.insert("$schema".into(), draft.clone());
        file.insert(
            "$id".into(),
            format!("https://qed.dev/schema/ir/{package}.v1.schema.json").into(),
        );
        file.insert(
            "title".into(),
            format!("qed IR v1, package {package}").into(),
        );
        file.insert("$defs".into(), Value::Object(own));
        files.push((format!("ir/{package}.v1.schema.json"), to_string(&file)?));
    }
    Ok(files)
}

/// Every published schema, as `(path, text)` pairs relative to
/// `docs/reference`: the IR in packages, the platform model, target models
/// and bounded views (`qed schema --dir`).
pub fn schema_files() -> serde_json::Result<Vec<(String, String)>> {
    let mut files = ir_schema_files()?;
    files.push(("psm.v1.schema.json".into(), platform_schema()?));
    files.push(("target.v1.schema.json".into(), target_schema()?));
    files.push(("view.v1.schema.json".into(), view_schema()?));
    files.push(("profile.v1.schema.json".into(), profile_schema()?));
    Ok(files)
}

/// JSON Schema (draft 2020-12) of the platform-specific model, in canonical form.
pub fn platform_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::psm::Platform);
    schema.insert("$id".into(), "https://qed.dev/schema/psm/v1.json".into());
    schema.insert("title".into(), "qed platform-specific model v1".into());
    to_string(&schema)
}

/// JSON Schema of bounded views (`qed view`).
pub fn view_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::bounded::View);
    schema.insert("$id".into(), "https://qed.dev/schema/view/v1.json".into());
    schema.insert("title".into(), "qed bounded view v1".into());
    to_string(&schema)
}

/// JSON Schema of target profiles as models (`qed profile NAME`).
pub fn profile_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::profile::Profile);
    schema.insert(
        "$id".into(),
        "https://qed.dev/schema/profile/v1.json".into(),
    );
    schema.insert("title".into(), "qed target profile v1".into());
    to_string(&schema)
}

/// JSON Schema of target models (`*.target.json`).
pub fn target_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::target::Target);
    schema.insert("$id".into(), "https://qed.dev/schema/target/v1.json".into());
    schema.insert("title".into(), "qed target model v1".into());
    to_string(&schema)
}
