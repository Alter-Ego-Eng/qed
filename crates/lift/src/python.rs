//! Python: a syntax scan of declarations and references, no semantic analysis.
//!
//! The scan splits a file into logical lines (brackets, continuations and
//! strings joined), follows indentation, and records modules, classes,
//! functions, module and class attributes, imports, base classes and the
//! dotted names each function uses. Everything else is left alone: the result
//! is the structure level of the model, not its behaviour.

use crate::{Concept, Kind};

/// One token of a logical line.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Op(char),
    Other,
}

/// A logical line: its first and last physical line (1-based), indentation
/// and tokens.
struct Line {
    first: u32,
    last: u32,
    indent: usize,
    toks: Vec<Tok>,
}

fn logical_lines(src: &str) -> Vec<Line> {
    let chars: Vec<char> = src.chars().collect();
    let mut lines = Vec::new();
    let (mut i, mut line) = (0usize, 1u32);
    while i < chars.len() {
        // Start of a physical line: measure indentation.
        let mut indent = 0;
        while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
            indent += if chars[i] == '\t' { 8 - indent % 8 } else { 1 };
            i += 1;
        }
        let first = line;
        let mut toks = Vec::new();
        let mut depth = 0i32;
        let mut last = line;
        loop {
            if i >= chars.len() {
                break;
            }
            let c = chars[i];
            if !c.is_whitespace() && c != '\\' && c != '#' {
                last = line;
            }
            match c {
                '\n' => {
                    line += 1;
                    i += 1;
                    if depth > 0 {
                        continue;
                    }
                    break;
                }
                '\\' if chars.get(i + 1) == Some(&'\n') => {
                    line += 1;
                    i += 2;
                }
                '\\' if chars.get(i + 1) == Some(&'\r') => {
                    i += 1;
                }
                '#' => {
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                }
                '"' | '\'' => {
                    let (text, next, nl) = string(&chars, i);
                    line += nl;
                    last = line;
                    toks.push(Tok::Str(text));
                    i = next;
                }
                c if c.is_alphabetic() || c == '_' => {
                    let start = i;
                    while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                        i += 1;
                    }
                    let word: String = chars[start..i].iter().collect();
                    // String prefixes: r"", b'', f"", rb"" ...
                    if i < chars.len()
                        && (chars[i] == '"' || chars[i] == '\'')
                        && word.len() <= 2
                        && word.chars().all(|c| "rRbBuUfF".contains(c))
                    {
                        let (text, next, nl) = string(&chars, i);
                        line += nl;
                        last = line;
                        toks.push(Tok::Str(text));
                        i = next;
                    } else {
                        toks.push(Tok::Name(word));
                    }
                }
                c if c.is_ascii_digit() => {
                    while i < chars.len()
                        && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                    {
                        i += 1;
                    }
                    toks.push(Tok::Other);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    toks.push(Tok::Op(c));
                    i += 1;
                }
                ')' | ']' | '}' => {
                    depth = (depth - 1).max(0);
                    toks.push(Tok::Op(c));
                    i += 1;
                }
                c if c.is_whitespace() => i += 1,
                c => {
                    toks.push(Tok::Op(c));
                    i += 1;
                }
            }
        }
        if !toks.is_empty() {
            lines.push(Line {
                first,
                last: last.max(first),
                indent,
                toks,
            });
        }
    }
    lines
}

/// A string literal starting at `i` (a quote): its text, the index after it
/// and the newlines it spans. A backslash always escapes the next character,
/// which is right for tokenising raw strings too.
fn string(chars: &[char], i: usize) -> (String, usize, u32) {
    let q = chars[i];
    let triple = chars.get(i + 1) == Some(&q) && chars.get(i + 2) == Some(&q);
    let mut j = if triple { i + 3 } else { i + 1 };
    let mut text = String::new();
    let mut nl = 0;
    while j < chars.len() {
        let c = chars[j];
        if c == '\\' {
            if chars.get(j + 1) == Some(&'\n') {
                nl += 1;
            }
            if let Some(&n) = chars.get(j + 1) {
                text.push(n);
            }
            j += 2;
            continue;
        }
        if c == '\n' {
            nl += 1;
            if !triple {
                return (text, j, nl - 1); // unterminated: stop at the line end
            }
        }
        if c == q && (!triple || (chars.get(j + 1) == Some(&q) && chars.get(j + 2) == Some(&q))) {
            return (text, if triple { j + 3 } else { j + 1 }, nl);
        }
        text.push(c);
        j += 1;
    }
    (text, j, nl)
}

/// An open `def` or `class` block: its indentation, its concept and which
/// of the concept's spans it is (0: the first definition; `k`: the `k`th
/// re-definition, under another condition).
struct Block {
    indent: usize,
    concept: usize,
    span: usize,
}

/// Scans one module. `module` is its dotted name, `package` the package
/// that relative imports start from, `file` its path for spans.
pub fn scan(src: &str, module: &str, package: &str, file: &str) -> Vec<Concept> {
    let lines = logical_lines(src);
    let total = src.lines().count().max(1) as u32;
    let mut out = vec![Concept::new(module, Kind::Module, file, 1, total)];
    let mut stack: Vec<Block> = Vec::new();
    let mut decorators: Vec<String> = Vec::new();
    let mut decorator_line: Option<u32> = None;
    let mut want_doc: Option<usize> = Some(0);
    let mut index: std::collections::HashMap<String, usize> = [(module.to_string(), 0)].into();
    // The indentation of each scope's own statements (the module's is 0).
    let mut body: std::collections::HashMap<usize, usize> = [(0, 0)].into();
    for l in &lines {
        while stack.last().is_some_and(|b| b.indent >= l.indent) {
            stack.pop();
        }
        for b in &stack {
            let c = &mut out[b.concept];
            match b.span {
                0 => c.end = c.end.max(l.last),
                k => c.also[k - 1].1 = c.also[k - 1].1.max(l.last),
            }
        }
        let owner = stack.last().map_or(0, |b| b.concept);
        let direct = *body.entry(owner).or_insert(l.indent) == l.indent;
        let toks = &l.toks;
        binds(toks, out[owner].kind == Kind::Module, &mut out[0]);
        // A docstring is the first statement of a module, class or function.
        if let Some(c) = want_doc.take() {
            if let [Tok::Str(s)] = toks.as_slice() {
                out[c].doc = first_paragraph(s);
                continue;
            }
        }
        let mut k = 0;
        if matches!(toks.first(), Some(Tok::Op('@'))) {
            decorators.extend(dotted_names(&toks[1..]));
            decorator_line.get_or_insert(l.first);
            continue;
        }
        if toks.first() == Some(&Tok::Name("async".into())) {
            k = 1;
        }
        let head = match toks.get(k) {
            Some(Tok::Name(n)) => n.as_str(),
            _ => "",
        };
        match (head, toks.get(k + 1)) {
            ("def" | "class", Some(Tok::Name(name))) => {
                let kind = if head == "class" {
                    Kind::Class
                } else if out[owner].kind == Kind::Class {
                    Kind::Method
                } else {
                    Kind::Function
                };
                let id = format!("{}.{}", out[owner].id, name);
                let start = decorator_line.take().unwrap_or(l.first);
                let mut c = Concept::new(&id, kind, file, start, l.last);
                c.parent = Some(out[owner].id.clone());
                c.uses.append(&mut decorators);
                let rest = &toks[k + 2..];
                if head == "class" {
                    if matches!(rest.first(), Some(Tok::Op('('))) {
                        let close = matching(rest, 0);
                        for b in split_top(&rest[1..close]) {
                            if b.contains(&Tok::Op('=')) {
                                c.uses.extend(dotted_names(b)); // metaclass=...
                            } else if let Some(n) = dotted_names(b).into_iter().next() {
                                c.bases.push(n);
                            }
                        }
                    }
                    c.signature = format!("class {}{}", name, render(&rest[..colon_at(rest)]));
                } else {
                    let end = colon_at(rest);
                    c.signature = format!(
                        "{}def {}{}",
                        if k == 1 { "async " } else { "" },
                        name,
                        render(&rest[..end])
                    );
                    c.uses.extend(dotted_names(&rest[..end.min(rest.len())]));
                    if end < rest.len() {
                        c.uses.extend(dotted_names(&rest[end + 1..])); // one-line body
                    }
                    if kind == Kind::Method {
                        c.self_name = first_param(rest);
                    }
                }
                let (idx, span) = match index.get(&id) {
                    // `X = None` first, then `class X`: the definition wins.
                    Some(&i) if out[i].kind == Kind::Attribute => {
                        out[i] = c;
                        (i, 0)
                    }
                    // A re-definition (under another condition): one concept, two spans.
                    Some(&i) => {
                        let old = &mut out[i];
                        old.also.push((c.start, c.end));
                        old.uses.extend(c.uses);
                        old.bases.extend(c.bases);
                        (i, old.also.len())
                    }
                    None => {
                        index.insert(id, out.len());
                        out.push(c);
                        (out.len() - 1, 0)
                    }
                };
                stack.push(Block {
                    indent: l.indent,
                    concept: idx,
                    span,
                });
                if out[idx].doc.is_empty() {
                    want_doc = Some(idx);
                }
                continue;
            }
            ("import", _) if k == 0 => {
                for part in split_top(&toks[1..]) {
                    let names = dotted_names(part);
                    let Some(path) = names.first() else { continue };
                    let alias = as_alias(part);
                    let local = alias
                        .clone()
                        .unwrap_or_else(|| path.split('.').next().unwrap_or(path).to_string());
                    let target = if alias.is_some() {
                        path.clone()
                    } else {
                        local.clone()
                    };
                    out[owner].imports.push((local, target));
                }
                decorators.clear();
                continue;
            }
            ("from", _) if k == 0 => {
                let Some(imp) = toks.iter().position(|t| *t == Tok::Name("import".into())) else {
                    continue;
                };
                let base = relative(&toks[1..imp], package);
                let names: Vec<Tok> = toks[imp + 1..]
                    .iter()
                    .filter(|t| !matches!(t, Tok::Op('(') | Tok::Op(')')))
                    .cloned()
                    .collect();
                for part in split_top(&names) {
                    if part.first() == Some(&Tok::Op('*')) {
                        out[owner].imports.push(("*".into(), base.clone()));
                        continue;
                    }
                    let Some(Tok::Name(n)) = part.first() else {
                        continue;
                    };
                    let local = as_alias(part).unwrap_or_else(|| n.clone());
                    let target = if base.is_empty() {
                        n.clone()
                    } else {
                        format!("{base}.{n}")
                    };
                    out[owner].imports.push((local, target));
                }
                decorators.clear();
                continue;
            }
            _ => {}
        }
        decorators.clear();
        decorator_line = None;
        // Module and class attributes: NAME = ..., NAME: T = ..., A = B = ...
        let in_scope = matches!(out[owner].kind, Kind::Module | Kind::Class);
        if in_scope && direct {
            if let Some(name) = assigned(toks) {
                let id = format!("{}.{}", out[owner].id, name);
                if !index.contains_key(&id) {
                    index.insert(id.clone(), out.len());
                    let mut c = Concept::new(&id, Kind::Attribute, file, l.first, l.last);
                    c.parent = Some(out[owner].id.clone());
                    c.uses = dotted_names(toks)
                        .into_iter()
                        .filter(|n| n != &name)
                        .collect();
                    c.signature = render(&toks[..toks.len().min(12)]);
                    out.push(c);
                    continue;
                }
            }
        }
        out[owner].uses.extend(dotted_names(toks));
    }
    for c in &mut out {
        c.uses.sort();
        c.uses.dedup();
    }
    out
}

pub(crate) fn first_paragraph(s: &str) -> String {
    s.trim()
        .split("\n\n")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The index of the bracket closing the one at `open`.
fn matching(toks: &[Tok], open: usize) -> usize {
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate().skip(open) {
        match t {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    toks.len()
}

/// The index of the block's colon (outside brackets), or the length.
fn colon_at(toks: &[Tok]) -> usize {
    let mut depth = 0;
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') => depth -= 1,
            Tok::Op(':') if depth == 0 => return i,
            _ => {}
        }
    }
    toks.len()
}

/// Splits at top-level commas.
fn split_top(toks: &[Tok]) -> Vec<&[Tok]> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') => depth -= 1,
            Tok::Op(',') if depth == 0 => {
                parts.push(&toks[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < toks.len() {
        parts.push(&toks[start..]);
    }
    parts
}

fn as_alias(part: &[Tok]) -> Option<String> {
    let i = part.iter().position(|t| *t == Tok::Name("as".into()))?;
    match part.get(i + 1) {
        Some(Tok::Name(n)) => Some(n.clone()),
        _ => None,
    }
}

/// `from ..a.b import` relative to `package`.
fn relative(toks: &[Tok], package: &str) -> String {
    let dots = toks.iter().take_while(|t| **t == Tok::Op('.')).count();
    let path: Vec<String> = toks[dots..]
        .iter()
        .filter_map(|t| {
            if let Tok::Name(n) = t {
                Some(n.clone())
            } else {
                None
            }
        })
        .collect();
    if dots == 0 {
        return path.join(".");
    }
    let mut base: Vec<&str> = package.split('.').filter(|s| !s.is_empty()).collect();
    for _ in 1..dots {
        base.pop();
    }
    let mut v: Vec<String> = base.into_iter().map(String::from).collect();
    v.extend(path);
    v.join(".")
}

fn first_param(rest: &[Tok]) -> Option<String> {
    match (rest.first(), rest.get(1)) {
        (Some(Tok::Op('(')), Some(Tok::Name(n))) => Some(n.clone()),
        _ => None,
    }
}

/// The name an assignment statement binds at its own level, if any.
/// Names a line binds in its module: at module level (also in blocks) the
/// targets of `=`, `for … in` and `as`; anywhere, names declared `global`.
/// A use of `globals`, `exec` or `vars` marks the module dynamic.
fn binds(toks: &[Tok], at_module: bool, module: &mut Concept) {
    fn name(t: &Tok) -> Option<&str> {
        match t {
            Tok::Name(n) => Some(n.as_str()),
            _ => None,
        }
    }
    let Some(first) = toks.first() else {
        return;
    };
    if toks
        .iter()
        .any(|t| matches!(name(t), Some("globals" | "exec" | "vars" | "global_enum")))
    {
        module.dynamic = true;
    }
    if name(first) == Some("global") {
        module
            .binds
            .extend(toks[1..].iter().filter_map(name).map(String::from));
        return;
    }
    if !at_module {
        return;
    }
    // The targets before the first `=` at bracket depth 0 (not `==`, `<=`, …).
    let mut depth = 0i32;
    let mut end = None;
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Op('(' | '[' | '{') => depth += 1,
            Tok::Op(')' | ']' | '}') => depth -= 1,
            Tok::Op('=') if depth == 0 => {
                let prev = i.checked_sub(1).map(|j| &toks[j]);
                let after = toks.get(i + 1);
                let compound = matches!(prev, Some(Tok::Op('=' | '<' | '>' | '!' | ':')))
                    || matches!(after, Some(Tok::Op('=')));
                if !compound {
                    end = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let mut targets: Vec<&[Tok]> = Vec::new();
    if let Some(e) = end {
        targets.push(&toks[..e]);
    }
    if name(first) == Some("for") {
        if let Some(e) = toks.iter().position(|t| name(t) == Some("in")) {
            targets.push(&toks[1..e]);
        }
    }
    for (i, t) in toks.iter().enumerate() {
        if name(t) == Some("as") {
            if let Some(n) = toks.get(i + 1).and_then(name) {
                module.binds.insert(n.to_string());
            }
        }
    }
    for part in targets {
        for (i, t) in part.iter().enumerate() {
            let Some(n) = name(t) else { continue };
            let member = matches!(i.checked_sub(1).map(|j| &part[j]), Some(Tok::Op('.')))
                || matches!(part.get(i + 1), Some(Tok::Op('.' | '[' | '(')));
            if !member {
                module.binds.insert(n.to_string());
            }
        }
    }
}

fn assigned(toks: &[Tok]) -> Option<String> {
    const KEYWORDS: [&str; 18] = [
        "if", "elif", "else", "for", "while", "with", "try", "except", "finally", "return", "del",
        "assert", "raise", "global", "nonlocal", "pass", "print", "case",
    ];
    let Some(Tok::Name(n)) = toks.first() else {
        return None;
    };
    if KEYWORDS.contains(&n.as_str()) {
        return None;
    }
    match (toks.get(1), toks.get(2)) {
        (Some(Tok::Op('=')), Some(t)) if *t != Tok::Op('=') => Some(n.clone()),
        (Some(Tok::Op(':')), Some(_)) => Some(n.clone()), // an annotation, not `else:`
        _ => None,
    }
}

/// Dotted names used in tokens (`a.b.c`), skipping keywords, attribute
/// chains that start after a call or a subscript, and keyword arguments.
fn dotted_names(toks: &[Tok]) -> Vec<String> {
    const KEYWORDS: [&str; 35] = [
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
        "try", "while", "with", "yield",
    ];
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if let Tok::Name(n) = &toks[i] {
            let after_dot = i > 0 && toks[i - 1] == Tok::Op('.');
            let kwarg = toks.get(i + 1) == Some(&Tok::Op('='))
                && toks.get(i + 2) != Some(&Tok::Op('='))
                && i > 0
                && matches!(toks[i - 1], Tok::Op('(') | Tok::Op(','));
            if after_dot || kwarg || KEYWORDS.contains(&n.as_str()) {
                i += 1;
                continue;
            }
            let mut name = n.clone();
            let mut j = i + 1;
            while toks.get(j) == Some(&Tok::Op('.')) {
                if let Some(Tok::Name(m)) = toks.get(j + 1) {
                    name.push('.');
                    name.push_str(m);
                    j += 2;
                } else {
                    break;
                }
            }
            out.push(name);
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// A compact rendering of tokens for signatures.
fn render(toks: &[Tok]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < toks.len() {
        let word = |s: &String| {
            s.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '"' || c == '…')
        };
        match &toks[i] {
            Tok::Name(n) => {
                if word(&s) {
                    s.push(' ');
                }
                s.push_str(n);
            }
            Tok::Str(_) => s.push_str("\"…\""),
            Tok::Other => {
                if word(&s) {
                    s.push(' ');
                }
                s.push('0');
            }
            Tok::Op('-') if toks.get(i + 1) == Some(&Tok::Op('>')) => {
                s.push_str(" -> ");
                i += 1;
            }
            Tok::Op(c @ (',' | ':')) => {
                s.push(*c);
                s.push(' ');
            }
            Tok::Op(c) => s.push(*c),
        }
        i += 1;
    }
    s.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#""""Pumps.

More text."""
import os, numpy as np
from .units import Litre as L, convert
from ..core import (
    base,
)

LIMIT = 10


@register
class Pump(base.Machine, metaclass=Meta):
    """A pump."""
    rate: int = 0

    def start(self, level: int = 3) -> bool:
        s = "a # not a comment"
        return self.check(level) and convert(L, LIMIT)

    async def stop(self): return os.getpid()


def helper(x):
    return Pump(x).start()
"#;

    #[test]
    fn declarations_spans_and_references() {
        let cs = scan(SRC, "plant.pumps", "plant", "plant/pumps.py");
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "plant.pumps",
                "plant.pumps.LIMIT",
                "plant.pumps.Pump",
                "plant.pumps.Pump.rate",
                "plant.pumps.Pump.start",
                "plant.pumps.Pump.stop",
                "plant.pumps.helper"
            ]
        );
        let m = &cs[0];
        assert_eq!(m.doc, "Pumps.");
        assert_eq!(
            m.imports,
            [
                ("os".to_string(), "os".to_string()),
                ("np".into(), "numpy".into()),
                ("L".into(), "plant.units.Litre".into()),
                ("convert".into(), "plant.units.convert".into()),
                ("base".into(), "core.base".into()),
            ]
        );
        let pump = &cs[2];
        assert_eq!((pump.start, pump.end), (13, 22));
        assert_eq!(pump.bases, ["base.Machine"]);
        assert_eq!(pump.doc, "A pump.");
        assert!(
            pump.uses.contains(&"register".to_string()) && pump.uses.contains(&"Meta".to_string())
        );
        let start = &cs[4];
        assert_eq!(start.kind, Kind::Method);
        assert_eq!(start.signature, "def start(self, level: int=0) -> bool");
        assert_eq!(start.self_name.as_deref(), Some("self"));
        assert_eq!(
            start.uses,
            [
                "L",
                "LIMIT",
                "bool",
                "convert",
                "int",
                "level",
                "s",
                "self",
                "self.check"
            ]
        );
        assert_eq!((start.start, start.end), (18, 20));
        assert_eq!(cs[5].uses, ["os.getpid", "self"]);
        assert_eq!(cs[6].uses, ["Pump", "x"]);
    }

    #[test]
    fn placeholders_and_conditional_redefinitions() {
        let src = "Enum = None\n\nclass Enum:\n    pass\n\nif X:\n    def f():\n        a()\nelse:\n    def f():\n        b()\n";
        let cs = scan(src, "m", "", "m.py");
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["m", "m.Enum", "m.f"]);
        assert_eq!((cs[1].kind, cs[1].start, cs[1].end), (Kind::Class, 3, 4));
        assert_eq!(
            (cs[2].start, cs[2].end, cs[2].also.clone()),
            (7, 8, vec![(10, 11)])
        );
        assert_eq!(cs[2].uses, ["a", "b"]);
    }
}
