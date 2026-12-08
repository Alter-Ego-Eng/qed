//! The `.tuml` controlled natural language: deterministic parser and canonical
//! printer. Grammar: `model/grammar/tuml.ebnf`.
//!
//! `parse` = tokenize, parse to a syntax tree, resolve names to IR ids.
//! `print` = the one canonical spelling of an IR model, so that
//! `parse(print(m)) == m` for every model `parse` can produce.

pub mod fix;
mod lexer;
mod locate;
pub mod names;
mod patch;
mod print;
mod resolve;
mod syntax;
pub mod target;

use std::fmt;

pub use lexer::Pos;
pub use locate::SourceMap;
pub use syntax::Expected;

use crate::ir::Model;

/// A parse or resolution error at a source position (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub pos: Pos,
    pub message: String,
    /// For a syntax error: what the grammar allows at `pos` (for completion
    /// and repair); empty otherwise.
    pub expected: Vec<Expected>,
    /// For a name that does not resolve: the name as written, and the names
    /// of the right kind it could have meant, as written in a model (for
    /// spelling fixes).
    pub unknown: Option<String>,
    pub candidates: Vec<String>,
}

impl Error {
    pub(crate) fn at(pos: Pos, message: impl Into<String>) -> Self {
        Self {
            pos,
            message: message.into(),
            expected: Vec::new(),
            unknown: None,
            candidates: Vec::new(),
        }
    }

    /// About a name that does not resolve: the name as written and the
    /// names of the right kind it could have meant.
    pub(crate) fn about(
        mut self,
        name: impl Into<String>,
        candidates: impl IntoIterator<Item = String>,
    ) -> Self {
        let mut c: Vec<String> = candidates.into_iter().collect();
        c.sort();
        c.dedup();
        self.unknown = Some(name.into());
        self.candidates = c;
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}line {}, column {}: {}",
            if self.pos.patch { "patch " } else { "" },
            self.pos.line,
            self.pos.column,
            self.message
        )
    }
}

impl std::error::Error for Error {}

/// Every problem of a model text, for an editor: all syntax errors (the
/// parser resumes at the next declaration), or, if there is none, every name
/// that does not resolve. Empty when the text parses.
pub fn problems(text: &str) -> Vec<Error> {
    let tokens = match lexer::tokenize(text) {
        Ok(t) => t,
        Err(e) => return vec![e],
    };
    match syntax::parse_recovering(&tokens) {
        (Some(doc), errors) if errors.is_empty() => {
            resolve::resolve_all(&doc).err().unwrap_or_default()
        }
        (_, errors) => errors,
    }
}

/// The syntax errors of a patch text (the parser resumes at the next
/// `Add`, `Replace` or `Remove`). Empty when the patch parses.
pub fn patch_problems(text: &str) -> Vec<Error> {
    match lexer::tokenize_in(text, true) {
        Ok(t) => syntax::parse_patch_recovering(&t).1,
        Err(e) => vec![e],
    }
}

/// The model a text is about: its name, from `Model Name, version N.` or
/// `Patch for Name, version N.` on the first line.
pub fn header_name(text: &str) -> Option<&str> {
    let first = text.lines().next()?;
    let rest = first
        .strip_prefix("Model ")
        .or_else(|| first.strip_prefix("Patch for "))?;
    rest.split(',').next().map(str::trim)
}

/// What the grammar allows at a cursor (1-based line and column) in a model
/// or a patch: the text before the cursor is parsed, without the word being
/// typed. Kinds of names (`Expected::Upper`, `Expected::Name`) are filled in by
/// the caller from the model.
pub fn expected_at(text: &str, line: u32, column: u32, patch: bool) -> Vec<Expected> {
    let mut end = 0;
    for (n, l) in text.split_inclusive('\n').enumerate() {
        if n + 1 == line as usize {
            end += l
                .char_indices()
                .nth(column.saturating_sub(1) as usize)
                .map_or(l.trim_end_matches('\n').len(), |(i, _)| i);
            break;
        }
        end += l.len();
    }
    let before = text[..end].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    match lexer::tokenize_in(before, patch) {
        Ok(tokens) => syntax::expected_at_end(&tokens, patch),
        Err(_) => Vec::new(),
    }
}

/// Parse `.tuml` text into the canonical IR.
pub fn parse(text: &str) -> Result<Model, Error> {
    let tokens = lexer::tokenize(text)?;
    let doc = syntax::parse(&tokens)?;
    resolve::resolve(&doc)
}

/// Apply a patch (`.tpatch` text) to a model (`.tuml` text) and resolve the
/// result. Errors in the patch have `pos.patch` set; errors in the model that
/// the patch causes (for example a rule that refers to a removed attribute)
/// point into the model.
pub fn apply(model_text: &str, patch_text: &str) -> Result<Model, Error> {
    let doc = syntax::parse(&lexer::tokenize(model_text)?)?;
    let patch = syntax::parse_patch(&lexer::tokenize_in(patch_text, true)?)?;
    resolve::resolve(&patch::apply(doc, &patch)?)
}

/// Parse `.tuml` text, and also return the position of every element.
pub fn parse_located(text: &str) -> Result<(Model, SourceMap), Error> {
    let doc = syntax::parse(&lexer::tokenize(text)?)?;
    Ok((resolve::resolve(&doc)?, locate::positions(&doc)))
}

/// Apply a patch, and also return the position of every element of the
/// result: in the patch (`pos.patch`) for elements the patch wrote, in the
/// model otherwise.
pub fn apply_located(model_text: &str, patch_text: &str) -> Result<(Model, SourceMap), Error> {
    let doc = syntax::parse(&lexer::tokenize(model_text)?)?;
    let patch = syntax::parse_patch(&lexer::tokenize_in(patch_text, true)?)?;
    let doc = patch::apply(doc, &patch)?;
    Ok((resolve::resolve(&doc)?, locate::positions(&doc)))
}

/// Parse `.tuml` text with every problem at once: all syntax errors, or, if
/// there is none, every name that does not resolve (in source order).
pub fn parse_all(text: &str) -> Result<(Model, SourceMap), Vec<Error>> {
    let tokens = lexer::tokenize(text).map_err(|e| vec![e])?;
    match syntax::parse_recovering(&tokens) {
        (Some(doc), errors) if errors.is_empty() => {
            let model = resolve::resolve_all(&doc)?;
            Ok((model, locate::positions(&doc)))
        }
        (_, errors) => Err(errors),
    }
}

/// Apply a patch with every problem at once: the patch's syntax errors; or
/// else the operations that do not apply (each skipped); or else every name
/// of the result that does not resolve. Problems in the patch have
/// `pos.patch` set; the model's own syntax errors come first.
pub fn apply_all(model_text: &str, patch_text: &str) -> Result<(Model, SourceMap), Vec<Error>> {
    let doc = match syntax::parse_recovering(&lexer::tokenize(model_text).map_err(|e| vec![e])?) {
        (Some(doc), errors) if errors.is_empty() => doc,
        (_, errors) => return Err(errors),
    };
    let patch = match syntax::parse_patch_recovering(
        &lexer::tokenize_in(patch_text, true).map_err(|e| vec![e])?,
    ) {
        (Some(patch), errors) if errors.is_empty() => patch,
        (_, errors) => return Err(errors),
    };
    let (doc, errors) = patch::apply_all(doc, &patch);
    if !errors.is_empty() {
        return Err(errors);
    }
    let model = resolve::resolve_all(&doc)?;
    Ok((model, locate::positions(&doc)))
}

/// Print an IR model in canonical `.tuml` form.
pub fn print(model: &Model) -> Result<String, print::PrintError> {
    print::print(model)
}

pub use print::{
    Detail, Element, ElementKind, PrintError, attribute_type, elements, end_line, guard_condition,
    rule_condition, summary, transition_label,
};

/// Print an IR model with descriptions in full, as a summary, or not at all.
pub fn print_with(model: &Model, detail: Detail) -> Result<String, PrintError> {
    print::print_with(model, detail)
}
