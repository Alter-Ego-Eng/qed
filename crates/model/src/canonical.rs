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

/// JSON Schema of target models (`*.target.json`).
pub fn target_schema() -> serde_json::Result<String> {
    let mut schema = schemars::schema_for!(crate::target::Target);
    schema.insert("$id".into(), "https://qed.dev/schema/target/v1.json".into());
    schema.insert("title".into(), "qed target model v1".into());
    to_string(&schema)
}
