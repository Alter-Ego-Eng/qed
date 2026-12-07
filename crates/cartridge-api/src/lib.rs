//! Cartridge API: the extension point for generators, in the spirit of
//! AndroMDA cartridges. One crate per language/stack under `crates/cartridges/`,
//! registered explicitly in `qed-codegen` (no dynamic loading, so output stays
//! deterministic and auditable).

pub mod doc;

use std::collections::BTreeMap;
use std::fmt;

use qed_model::ir::Model;

/// What a cartridge receives. Domain cartridges will get the lowered PSM
/// (build step 7); the `self` cartridge works on the metamodel PIM directly.
pub struct Input<'a> {
    pub model: &'a Model,
    pub profile: &'a str,
}

/// Collects generated files in memory, ordered by path, before anything is
/// written to disk. Emitting the same path twice is an error.
#[derive(Debug, Default)]
pub struct Emitter {
    files: BTreeMap<String, String>,
}

impl Emitter {
    pub fn emit(
        &mut self,
        path: impl Into<String>,
        contents: impl Into<String>,
    ) -> Result<(), CartridgeError> {
        let path = path.into();
        if self.files.contains_key(&path) {
            return Err(CartridgeError::DuplicatePath(path));
        }
        self.files.insert(path, contents.into());
        Ok(())
    }

    /// Generated files, ordered by relative path.
    pub fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartridgeError {
    DuplicatePath(String),
    Unsupported { element: String, reason: String },
    NotImplemented(&'static str),
}

impl fmt::Display for CartridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePath(p) => write!(f, "file emitted twice: {p}"),
            Self::Unsupported { element, reason } => write!(f, "{element}: unsupported: {reason}"),
            Self::NotImplemented(what) => write!(f, "not implemented yet: {what}"),
        }
    }
}

impl std::error::Error for CartridgeError {}

/// A generator for one language/stack or deployment target.
pub trait Cartridge {
    /// Stable identifier, e.g. `rust-axum`, `deploy-k8s`, `self`.
    fn id(&self) -> &'static str;
    /// Cartridge version, recorded in `MANIFEST.json`.
    fn version(&self) -> &'static str;
    /// Profiles this cartridge can generate for, e.g. `["local", "cloud"]`.
    fn profiles(&self) -> &'static [&'static str];
    /// Generate artifacts. Must be a pure function of `input`.
    fn generate(&self, input: &Input<'_>, out: &mut Emitter) -> Result<(), CartridgeError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitter_orders_by_path_and_rejects_duplicates() {
        let mut e = Emitter::default();
        e.emit("b.rs", "b").unwrap();
        e.emit("a.rs", "a").unwrap();
        assert_eq!(e.files().keys().collect::<Vec<_>>(), ["a.rs", "b.rs"]);
        assert_eq!(
            e.emit("a.rs", "again"),
            Err(CartridgeError::DuplicatePath("a.rs".into()))
        );
    }
}
