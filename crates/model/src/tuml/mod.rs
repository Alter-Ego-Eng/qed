//! The `.tuml` controlled natural language: deterministic parser and canonical
//! printer. Grammar: `model/grammar/tuml.ebnf`.
//!
//! `parse` = tokenize, parse to a syntax tree, resolve names to IR ids.
//! `print` = the one canonical spelling of an IR model, so that
//! `parse(print(m)) == m` for every model `parse` can produce.

pub mod fix;
mod lexer;
mod locate;
pub mod moving;
pub mod names;
mod patch;
mod print;
mod resolve;
pub mod syntax;
pub mod target;
pub mod transformation;
pub mod workspace;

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
    parse_with(text, &[])
}

/// Parse `.tuml` text with the models it uses in scope (step 32a; see
/// [`workspace`]).
pub fn parse_with(text: &str, used: &[Model]) -> Result<Model, Error> {
    let tokens = lexer::tokenize(text)?;
    let doc = syntax::parse(&tokens)?;
    resolve::resolve_all_with(&doc, used).map_err(|mut errors| errors.remove(0))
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
    parse_located_with(text, &[])
}

/// [`parse_located`] with the models the text uses in scope.
pub fn parse_located_with(text: &str, used: &[Model]) -> Result<(Model, SourceMap), Error> {
    let doc = syntax::parse(&lexer::tokenize(text)?)?;
    let model = resolve::resolve_all_with(&doc, used).map_err(|mut e| e.remove(0))?;
    Ok((model, locate::positions(&doc)))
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
    parse_all_with(text, &[])
}

/// [`parse_all`] with the models the text uses in scope.
pub fn parse_all_with(text: &str, used: &[Model]) -> Result<(Model, SourceMap), Vec<Error>> {
    let tokens = lexer::tokenize(text).map_err(|e| vec![e])?;
    match syntax::parse_recovering(&tokens) {
        (Some(doc), errors) if errors.is_empty() => {
            let model = resolve::resolve_all_with(&doc, used)?;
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
    apply_all_with(model_text, patch_text, &[])
}

/// [`apply_all`] with the models the model uses in scope (step 32a).
pub fn apply_all_with(
    model_text: &str,
    patch_text: &str,
    used: &[Model],
) -> Result<(Model, SourceMap), Vec<Error>> {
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
    let model = resolve::resolve_all_with(&doc, used)?;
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

/// The text of a patched model that keeps what people wrote (step 29a).
///
/// A declaration of `original` whose meaning a patch did not change keeps
/// its text; a declaration the patch wrote keeps the patch's text. "Same
/// meaning" is decided on canonical prints: a block of `original` stands for
/// the canonical block at its place, and a block of the patch replaces a
/// canonical block when the whole model then reads as `patched`. The result
/// is checked by reading it back; whenever that fails, or the original is
/// not laid out in blocks qed recognises, the canonical print is returned,
/// so the text always means `patched`.
pub fn splice(original: &str, patch: Option<&str>, patched: &Model) -> Result<String, PrintError> {
    splice_with(original, patch, patched, &[])
}

/// [`splice`] for a model that uses others (step 32a).
pub fn splice_with(
    original: &str,
    patch: Option<&str>,
    patched: &Model,
    used: &[Model],
) -> Result<String, PrintError> {
    let parse = |text: &str| parse_with(text, used);
    let canonical = print(patched)?;
    let means = |text: &str| {
        parse(text).ok().and_then(|m| print(&m).ok()).as_deref() == Some(canonical.as_str())
    };
    let Some(before) = parse(original).ok().and_then(|m| print(&m).ok()) else {
        return Ok(canonical);
    };
    let written = blocks(original);
    let printed = blocks(&before);
    let mut kept: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    if written.len() == printed.len() {
        for (p, w) in printed.iter().zip(&written) {
            kept.entry(p).or_insert(w);
        }
    }
    let mut out: Vec<String> = blocks(&canonical)
        .into_iter()
        .map(|b| {
            kept.get(b)
                .map_or_else(|| b.to_string(), |w| (*w).to_string())
        })
        .collect();
    if let Some(patch) = patch {
        let ours: Vec<usize> = blocks(&canonical)
            .iter()
            .enumerate()
            .filter(|(_, b)| !kept.contains_key(*b))
            .map(|(i, _)| i)
            .collect();
        let theirs = patch_blocks(patch);
        for i in ours {
            for w in &theirs {
                if *w == out[i] {
                    break;
                }
                let mut trial = out.clone();
                trial[i].clone_from(w);
                if means(&join(&trial)) {
                    out = trial;
                    break;
                }
            }
        }
    }
    let text = join(&out);
    Ok(if means(&text) { text } else { canonical })
}

/// The blank-line separated blocks of a model text, without trailing newlines.
fn blocks(text: &str) -> Vec<&str> {
    text.trim_end_matches('\n')
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .collect()
}

fn join(blocks: &[String]) -> String {
    let mut s = blocks.join("\n\n");
    s.push('\n');
    s
}

/// The declarations written under `Add:` and `Replace:` in a patch, as they
/// would stand in a model (two spaces of indentation less).
fn patch_blocks(patch: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    let mut cur: Vec<&str> = Vec::new();
    let flush = |cur: &mut Vec<&str>, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(cur.join("\n"));
            cur.clear();
        }
    };
    for line in patch.lines() {
        if !line.starts_with(' ') && !line.is_empty() {
            flush(&mut cur, &mut out);
            inside = matches!(line.trim_end(), "Add:" | "Replace:");
        } else if line.trim().is_empty() {
            flush(&mut cur, &mut out);
        } else if inside {
            cur.push(line.strip_prefix("  ").unwrap_or(line));
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// The declarations worded differently in `new_text` than in `old_text`
/// while meaning the same (step 29b), by the first line of their canonical
/// form (`A Pump has:`). Empty when either text does not read, or is not
/// laid out in blocks qed recognises.
pub fn reworded(old_text: &str, new_text: &str) -> Vec<String> {
    reworded_with(old_text, new_text, &[])
}

/// [`reworded`] for a model that uses others (step 32a).
pub fn reworded_with(old_text: &str, new_text: &str, used: &[Model]) -> Vec<String> {
    let meanings = |text: &str| -> Option<Vec<(String, String)>> {
        let printed = print(&parse_with(text, used).ok()?).ok()?;
        let (w, p) = (blocks(text), blocks(&printed));
        (w.len() == p.len()).then(|| {
            p.iter()
                .zip(&w)
                .map(|(p, w)| ((*p).to_string(), (*w).to_string()))
                .collect()
        })
    };
    let (Some(old), Some(new)) = (meanings(old_text), meanings(new_text)) else {
        return Vec::new();
    };
    new.iter()
        .filter(|(p, w)| old.iter().any(|(q, v)| q == p && v != w))
        .map(|(p, _)| p.lines().next().unwrap_or_default().to_string())
        .collect()
}

/// A hint: an accepted phrase whose canonical phrase is shorter (step 29c).
/// Never an error; editors offer the canonical phrase as a quick fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub pos: lexer::Pos,
    /// Characters from `pos` to the end of the phrase, when it is on one line.
    pub len: Option<u32>,
    pub written: &'static str,
    pub canonical: &'static str,
}

impl Hint {
    pub fn message(&self) -> String {
        format!(
            "\"{}\" can be written \"{}\", which is shorter",
            self.written, self.canonical
        )
    }
}

/// The hints of a model or patch text.
pub fn hints(text: &str, patch: bool) -> Vec<Hint> {
    phrases(text, patch)
        .into_iter()
        .filter(|h| h.canonical.len() < h.written.len())
        .collect()
}

/// `text` with every accepted phrase written on one line replaced by its
/// canonical phrase (`qed fmt --canonical`, step 29d).
pub fn with_canonical_phrases(text: &str, patch: bool) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    for h in phrases(text, patch).iter().rev() {
        let Some(len) = h.len else { continue };
        let line = &mut lines[(h.pos.line - 1) as usize];
        let chars: Vec<char> = line.chars().collect();
        let (a, b) = (
            (h.pos.column - 1) as usize,
            (h.pos.column - 1 + len) as usize,
        );
        *line = chars[..a]
            .iter()
            .chain(h.canonical.chars().collect::<Vec<_>>().iter())
            .chain(chars[b..].iter())
            .collect();
    }
    lines.join("\n")
}

/// Every accepted phrase of a text, as hints.
fn phrases(text: &str, patch: bool) -> Vec<Hint> {
    let Ok(tokens) = lexer::tokenize_written(text, patch) else {
        return Vec::new();
    };
    lexer::variants(&tokens)
        .into_iter()
        .map(|(start, n, v)| {
            let last = &tokens[start + n - 1];
            let len = match &last.tok {
                lexer::Tok::Word(w) if last.pos.line == v.pos.line => {
                    Some(last.pos.column + w.chars().count() as u32 - v.pos.column)
                }
                _ => None,
            };
            Hint {
                pos: v.pos,
                len,
                written: v.written,
                canonical: v.canonical,
            }
        })
        .collect()
}

/// `qed fmt`: the canonical layout, keeping what people wrote (step 29d).
/// A declaration whose tokens are those of its canonical print, once its
/// accepted phrases are read, is printed canonically with those phrases put
/// back; a declaration written with shortcuts (`is between 1 and 10`, step
/// 29e) is kept as written, its spacing normalised. The result is read back
/// and must mean the same model; otherwise the canonical print is returned
/// (as `qed fmt --canonical` does).
pub fn format(text: &str) -> Result<String, String> {
    format_with(text, &[])
}

/// [`format`] for a model that uses others (step 32a).
pub fn format_with(text: &str, used: &[Model]) -> Result<String, String> {
    let parse = |t: &str| parse_with(t, used);
    let model = parse(text).map_err(|e| e.to_string())?;
    let printed = print(&model).map_err(|e| e.to_string())?;
    let (written, canonical) = (blocks(text), blocks(&printed));
    if written.len() != canonical.len() {
        return Ok(printed);
    }
    let out: Vec<String> = written
        .iter()
        .zip(&canonical)
        .map(|(w, p)| restore_phrases(w, p).unwrap_or_else(|| spaced(w)))
        .collect();
    let text = join(&out);
    let same = parse(&text).ok().and_then(|m| print(&m).ok()).as_deref() == Some(printed.as_str());
    Ok(if same { text } else { printed })
}

/// The canonical block `printed` with the accepted phrases of the written
/// block put back, or `None` when their tokens differ otherwise.
fn restore_phrases(written: &str, printed: &str) -> Option<String> {
    let raw = lexer::tokenize_written(written, false).ok()?;
    let found = lexer::variants(&raw);
    let read = lexer::accept_variants(raw);
    let ours = lexer::tokenize_written(printed, false).ok()?;
    if read.len() != ours.len() || read.iter().zip(&ours).any(|(a, b)| a.tok != b.tok) {
        return None;
    }
    let mut lines: Vec<String> = printed.split('\n').map(str::to_string).collect();
    let mut shift: isize = 0;
    let mut edits = Vec::new();
    for (start, n, v) in found {
        let words = v.canonical.split(' ').count();
        let at = (start as isize + shift) as usize;
        shift += words as isize - n as isize;
        let (first, last) = (&ours[at], &ours[at + words - 1]);
        let lexer::Tok::Word(w) = &last.tok else {
            return None;
        };
        if first.pos.line != last.pos.line {
            return None;
        }
        let end = last.pos.column + w.chars().count() as u32;
        edits.push((first.pos.line, first.pos.column, end, v.written));
    }
    for (line, from, to, phrase) in edits.into_iter().rev() {
        let l = &mut lines[(line - 1) as usize];
        let chars: Vec<char> = l.chars().collect();
        *l = chars[..(from - 1) as usize]
            .iter()
            .copied()
            .chain(phrase.chars())
            .chain(chars[(to - 1) as usize..].iter().copied())
            .collect();
    }
    Some(lines.join("\n"))
}

/// A written block with its spacing normalised: one space between words,
/// none at line ends; indentation, quoted text and descriptions untouched.
fn spaced(block: &str) -> String {
    block
        .split('\n')
        .map(|line| {
            let body = line.trim_start();
            let indent = &line[..line.len() - body.len()];
            if body.starts_with('>') {
                return line.trim_end().to_string();
            }
            let mut out = String::from(indent);
            let (mut quoted, mut space) = (false, false);
            for c in body.trim_end().chars() {
                if c == '"' {
                    quoted = !quoted;
                }
                if c == ' ' && !quoted {
                    space = true;
                    continue;
                }
                if space {
                    out.push(' ');
                    space = false;
                }
                out.push(c);
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}
