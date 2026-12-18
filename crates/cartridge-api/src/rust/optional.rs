//! Optional values in generated Rust: an `Option` tested with
//! `is_some_and`, so a comparison holds only when the value is given.

use super::{Scope, Ty};
use crate::procedure::Value;
use crate::rust_layout::Doc;

/// An optional value, as Rust reads it: `self.age` (an `Option`), and how
/// the value given is read inside `is_some_and(|given| …)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Optional {
    /// The `Option`: `self.nickname`, `assignee`.
    pub option: String,
    /// Borrowed before testing (`self.nickname.as_ref()`): a value that is
    /// not `Copy`, read as `*given`.
    pub by_ref: bool,
    /// A field of the object given (`given.away`), or the value itself.
    pub field: Option<String>,
    /// An optional object's field that is itself optional, read through it:
    /// `assignee.and_then(|o| o.age)`.
    pub through: Option<String>,
    /// The type of the value given.
    pub ty: Ty,
}

/// The variable naming an optional value given, in `is_some_and`.
pub const GIVEN: &str = "given";

impl Optional {
    /// The value given, inside the closure.
    pub(super) fn given(&self) -> String {
        match &self.field {
            Some(f) => format!("{GIVEN}.{f}"),
            None if self.by_ref => format!("*{GIVEN}"),
            None => GIVEN.to_string(),
        }
    }

    /// The `Option` to test: borrowed when it holds no `Copy` value.
    pub(super) fn tested(&self) -> Doc {
        let mut d = Doc::atom(self.option.clone());
        if let Some(f) = &self.through {
            d = d.method(
                "and_then",
                vec![Doc::closure("|o|", Doc::atom(format!("o.{f}")))],
            );
        }
        if self.by_ref {
            d.method("as_ref", vec![])
        } else {
            d
        }
    }
}

/// The scope of a comparison inside `is_some_and`: the optional value is
/// the value given, every other name is the enclosing scope's.
pub(super) struct Given<'s> {
    pub inner: &'s dyn Scope,
    pub input: &'s str,
    pub given: String,
    pub ty: Ty,
}

impl Scope for Given<'_> {
    fn attr(&self, id: &str) -> Option<(String, Ty)> {
        if id == self.input {
            return Some((self.given.clone(), self.ty.clone()));
        }
        self.inner.attr(id)
    }
    fn param(&self, name: &str) -> Option<(String, Ty)> {
        if name == self.input {
            return Some((self.given.clone(), self.ty.clone()));
        }
        self.inner.param(name)
    }
    fn literal(&self, id: &str) -> Option<(String, String)> {
        self.inner.literal(id)
    }
    fn list(&self, id: &str) -> Option<(String, Ty)> {
        self.inner.list(id)
    }
    fn before(&self, id: &str) -> Option<(String, Ty)> {
        self.inner.before(id)
    }
    fn call(&self, id: &str) -> Option<(String, Ty)> {
        self.inner.call(id)
    }
    fn optional(&self, input: &str) -> Option<Optional> {
        self.inner.optional(input)
    }
}

/// The optional value an operand reads directly, with its input name.
pub(super) fn optional_operand(v: &Value, scope: &dyn Scope) -> Option<(String, Optional)> {
    let input = match v {
        Value::Field { attribute } if scope.attr(attribute).is_none() => attribute,
        Value::Name { name } if scope.param(name).is_none() => name,
        _ => return None,
    };
    scope.optional(input).map(|o| (input.clone(), o))
}
