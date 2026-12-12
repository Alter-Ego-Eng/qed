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
pub mod syntax;
pub mod target;
pub mod transformation;

use std::fmt;

pub use lexer::Pos;
pub use locate::SourceMap;
pub use resolve::{code_id, code_words};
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
    /// For a syntax error the parser recovered from: the lines it skipped
    /// (first, and the one where it resumed, excluded).
    pub skipped: Option<(u32, u32)>,
}

impl Error {
    pub(crate) fn at(pos: Pos, message: impl Into<String>) -> Self {
        Self {
            pos,
            message: message.into(),
            expected: Vec::new(),
            unknown: None,
            candidates: Vec::new(),
            skipped: None,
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

/// The syntax errors of a model or patch text (none for a name problem).
pub(crate) fn syntax_problems(text: &str, patch: bool) -> Vec<Error> {
    match lexer::tokenize_in(text, patch) {
        Ok(t) if patch => syntax::parse_patch_recovering(&t).1,
        Ok(t) => syntax::parse_recovering(&t).1,
        Err(e) => vec![e],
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

/// Parse `.tuml` text with every problem at once, in source order: every
/// syntax error, and every name that does not resolve in the declarations
/// that parse (a name that a declaration with a syntax error may declare is
/// not reported: that error is the root cause).
pub fn parse_all(text: &str) -> Result<(Model, SourceMap), Vec<Error>> {
    let tokens = lexer::tokenize(text).map_err(|e| vec![e])?;
    match syntax::parse_recovering(&tokens) {
        (Some(doc), errors) if errors.is_empty() => {
            let model = resolve::resolve_all(&doc)?;
            Ok((model, locate::positions(&doc)))
        }
        (Some(doc), errors) => Err(with_names(errors, &doc, text, None)),
        (None, errors) => Err(errors),
    }
}

/// Syntax errors, and the name problems of the declarations that parse,
/// except names written in a declaration (or patch operation) that did not
/// parse.
fn with_names(
    mut errors: Vec<Error>,
    doc: &syntax::Document,
    model_text: &str,
    patch_text: Option<&str>,
) -> Vec<Error> {
    let skipped: Vec<String> = errors
        .iter()
        .map(|e| {
            let text = if e.pos.patch {
                patch_text.unwrap_or("")
            } else {
                model_text
            };
            match e.skipped {
                Some((from, to)) => text
                    .lines()
                    .enumerate()
                    .filter(|(i, _)| (from..to).contains(&(*i as u32 + 1)))
                    .map(|(_, l)| l)
                    .collect::<Vec<_>>()
                    .join("\n"),
                None => span(text, e.pos.line),
            }
        })
        .collect();
    if let Err(names) = resolve::resolve_all(doc) {
        errors.extend(names.into_iter().filter(|n| {
            n.unknown
                .as_deref()
                .is_some_and(|u| !skipped.iter().any(|s| has_word(s, u)))
        }));
    }
    errors.sort_by_key(|e| e.pos);
    errors
}

/// The text of the declaration (or patch operation) around a line: from the
/// last line at or before it that starts at column 1 to the next one.
fn span(text: &str, line: u32) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let starts = |l: &str| l.starts_with(|c: char| c.is_alphabetic());
    let at = (line.max(1) as usize - 1).min(lines.len().saturating_sub(1));
    let from = (0..=at).rev().find(|&i| starts(lines[i])).unwrap_or(0);
    let to = (at + 1..lines.len())
        .find(|&i| starts(lines[i]))
        .unwrap_or(lines.len());
    lines.get(from..to).unwrap_or(&[]).join("\n")
}

/// `word` (one or more words) occurs in `text` on word boundaries.
fn has_word(text: &str, word: &str) -> bool {
    let b = text.as_bytes();
    text.match_indices(word).any(|(i, _)| {
        let e = i + word.len();
        (i == 0 || !b[i - 1].is_ascii_alphanumeric())
            && (e == b.len() || !b[e].is_ascii_alphanumeric())
    })
}

/// Apply a patch with every problem at once: the syntax errors of the model
/// and the patch; the operations that do not apply (each skipped); and every
/// name of the result that does not resolve (except names written where a
/// syntax error is). Problems in the patch have `pos.patch` set.
pub fn apply_all(model_text: &str, patch_text: &str) -> Result<(Model, SourceMap), Vec<Error>> {
    let doc = match syntax::parse_recovering(&lexer::tokenize(model_text).map_err(|e| vec![e])?) {
        (Some(doc), errors) if errors.is_empty() => doc,
        (_, errors) => return Err(errors),
    };
    let (patch, syntax_errors) =
        syntax::parse_patch_recovering(&lexer::tokenize_in(patch_text, true).map_err(|e| vec![e])?);
    let Some(patch) = patch else {
        return Err(syntax_errors);
    };
    let (doc, op_errors) = patch::apply_all(doc, &patch);
    if !syntax_errors.is_empty() {
        let mut all = with_names(syntax_errors, &doc, model_text, Some(patch_text));
        all.extend(op_errors);
        all.sort_by_key(|e| e.pos);
        return Err(all);
    }
    if !op_errors.is_empty() {
        return Err(op_errors);
    }
    let model = resolve::resolve_all(&doc)?;
    Ok((model, locate::positions(&doc)))
}

/// Print an IR model in canonical `.tuml` form.
pub fn print(model: &Model) -> Result<String, print::PrintError> {
    print::print(model)
}

pub use print::{
    Detail, Element, ElementKind, PrintError, attribute_type, condition_text, elements, end_line,
    guard_condition, query_text, requirement_head, requirement_text, rule_condition, summary,
    trace_item, transition_label, value_text,
};

/// Print an IR model with descriptions in full, as a summary, or not at all.
pub fn print_with(model: &Model, detail: Detail) -> Result<String, PrintError> {
    print::print_with(model, detail)
}
