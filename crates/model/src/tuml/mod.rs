//! The `.tuml` controlled natural language: deterministic parser and canonical
//! printer. Grammar: `model/grammar/tuml.ebnf`.
//!
//! `parse` = tokenize, parse to a syntax tree, resolve names to IR ids.
//! `print` = the one canonical spelling of an IR model, so that
//! `parse(print(m)) == m` for every model `parse` can produce.

mod lexer;
pub mod names;
mod print;
mod resolve;
mod syntax;

use std::fmt;

pub use lexer::Pos;

use crate::ir::Model;

/// A parse or resolution error at a source position (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub pos: Pos,
    pub message: String,
}

impl Error {
    pub(crate) fn at(pos: Pos, message: impl Into<String>) -> Self {
        Self {
            pos,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.pos.line, self.pos.column, self.message
        )
    }
}

impl std::error::Error for Error {}

/// Parse `.tuml` text into the canonical IR.
pub fn parse(text: &str) -> Result<Model, Error> {
    let tokens = lexer::tokenize(text)?;
    let doc = syntax::parse(&tokens)?;
    resolve::resolve(&doc)
}

/// Print an IR model in canonical `.tuml` form.
pub fn print(model: &Model) -> Result<String, print::PrintError> {
    print::print(model)
}

pub use print::PrintError;
