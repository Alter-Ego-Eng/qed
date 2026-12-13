//! TypeScript and JavaScript: a syntax scan of declarations, imports and
//! tests.
//!
//! A file is a module named by its path (`src/util/parse.ts` is
//! `src.util.parse`). Functions, classes (with their methods and
//! properties), interfaces, type aliases, enumerations and namespaces;
//! `const f = (…) => …` is a function, other top-level `const`/`let`/`var`
//! are attributes; CommonJS `exports.f = …` and `module.exports.f = …`
//! too. `import … from '…'`, `export … from '…'` and `require('…')` are
//! imports, resolved by the caller (relative paths, workspace packages);
//! `export default` binds `default`. Tests are calls of `describe`, `it`
//! and `test` with a title: each is a concept whose signature is the title,
//! nested as written. `/** … */` describes what follows.

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

mod declarations;

/// Extensions read, in the order a bare import tries them.
pub const EXTENSIONS: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// Whether a file is TypeScript or JavaScript source (not minified, not a
/// bundle).
pub fn is_source(file: &str) -> bool {
    EXTENSIONS.iter().any(|e| file.ends_with(e))
        && !file.ends_with(".min.js")
        && !file.ends_with(".bundle.js")
}

/// The path without its extension: `src/a/index.ts` gives `src/a/index`.
pub fn stem(file: &str) -> &str {
    let file = file.strip_suffix(".d.ts").unwrap_or(file);
    EXTENSIONS
        .iter()
        .find_map(|e| file.strip_suffix(e))
        .unwrap_or(file)
}

/// The module id of a file: its path without extension, dotted, each part
/// made an identifier (`parse.tests.ts` gives `parse_tests`).
pub fn module_name(file: &str) -> String {
    stem(file)
        .split('/')
        .filter(|s| !s.is_empty())
        .map(ident)
        .collect::<Vec<_>>()
        .join(".")
}

/// A name part made of identifier characters only.
fn ident(s: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '$' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

const KEYWORDS: [&str; 36] = [
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "return",
    "break",
    "continue",
    "new",
    "throw",
    "try",
    "catch",
    "finally",
    "this",
    "super",
    "null",
    "undefined",
    "true",
    "false",
    "typeof",
    "instanceof",
    "in",
    "of",
    "void",
    "delete",
    "await",
    "yield",
    "async",
    "function",
    "const",
    "let",
    "var",
    "as",
    "default",
];

const MODIFIERS: [&str; 12] = [
    "export",
    "declare",
    "abstract",
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "async",
    "override",
    "accessor",
    "default",
];

const TEST_CALLS: [&str; 6] = ["describe", "it", "test", "suite", "context", "specify"];

struct Scan<'a> {
    toks: &'a [Tok],
    file: String,
    module: String,
    resolve: &'a dyn Fn(&str) -> Option<String>,
    imports: Vec<(String, String)>,
    out: Vec<Concept>,
}

/// The concepts of one file. `resolve` turns an import specifier
/// (`./util`, `@scope/pkg/x`) into a module id when it is in the codebase.
pub fn scan(
    src: &str,
    module: &str,
    file: &str,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Vec<Concept> {
    let toks = tokens(src, false);
    let m = Concept::new(
        module,
        Kind::Module,
        file,
        1,
        toks.last().map_or(1, |t| t.line),
    );
    let mut s = Scan {
        toks: &toks,
        file: file.to_string(),
        module: module.to_string(),
        resolve,
        imports: Vec::new(),
        out: vec![m],
    };
    s.read_imports();
    s.body(0, toks.len(), 0);
    // A test file without test calls is a test script: the module is the test.
    if crate::Graph::is_test_file(file) && !s.out.iter().any(|c| c.test) {
        s.out[0].test = true;
    }
    s.out[0].uses.sort();
    s.out[0].uses.dedup();
    // Imports belong to the module: lookups from inside it reach them there.
    s.out[0].imports = std::mem::take(&mut s.imports);
    for c in &mut s.out {
        c.self_name.get_or_insert_with(|| "this".into());
    }
    s.out
}

impl<'a> Scan<'a> {
    fn name_at(&self, k: usize) -> Option<&'a str> {
        self.toks.get(k).and_then(name)
    }

    fn op(&self, k: usize, c: char) -> bool {
        is_op(self.toks.get(k), c)
    }

    fn lit(&self, k: usize) -> Option<&'a str> {
        match self.toks.get(k).map(|t| &t.t) {
            Some(T::Lit(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn line(&self, k: usize) -> u32 {
        self.toks.get(k).map_or(0, |t| t.line)
    }

    /// The import target of a specifier: a module of the codebase, or the
    /// package's name (a library); none for a relative path to something
    /// not read (`../package.json`).
    fn target(&self, spec: &str) -> Option<String> {
        if let Some(m) = (self.resolve)(spec) {
            return Some(m);
        }
        if spec.starts_with('.') || spec.starts_with('/') {
            return None;
        }
        Some({
            let mut parts = spec.split('/');
            let first = parts.next().unwrap_or(spec);
            let pkg = if first.starts_with('@') {
                format!("{first}/{}", parts.next().unwrap_or(""))
            } else {
                first.to_string()
            };
            ident(pkg.trim_start_matches("node:"))
        })
    }

    /// `import`, `export … from` and `require('…')`, anywhere in the file.
    fn read_imports(&mut self) {
        let mut k = 0;
        while k < self.toks.len() {
            let w = self.name_at(k);
            // `require('x')`: bound to the name it is assigned to.
            if w == Some("require") && self.op(k + 1, '(') && !self.op(k.wrapping_sub(1), '.') {
                if let Some(target) = self.lit(k + 2).and_then(|s| self.target(s)) {
                    // `x = require(…)`, or wrapped on the same line:
                    // `var _x = interop(require(…))`. Alone, it is run for
                    // its effects and binds nothing.
                    let line = self.line(k);
                    let mut b = k;
                    while b > 1 && self.line(b - 1) == line && !self.op(b - 1, ';') {
                        b -= 1;
                        if self.op(b, '=') && !self.op(b + 1, '=') {
                            break;
                        }
                    }
                    if self.op(b, '=') {
                        if let Some(l) = self.name_at(b.wrapping_sub(1)) {
                            self.imports.push((l.to_string(), target));
                        }
                    }
                }
            }
            let starts = matches!(w, Some("import") | Some("export"))
                && !self.op(k.wrapping_sub(1), '.')
                && !self.op(k + 1, '(');
            if !starts {
                k += 1;
                continue;
            }
            // The clause up to `from 'spec'` or `;`, without crossing a
            // declaration.
            let mut j = k + 1;
            let mut spec = None;
            let mut bare = self.lit(k + 1); // `import 'side-effect'`
            while j < self.toks.len() && j < k + 400 {
                if let Some(s) = self.lit(j) {
                    if self.name_at(j - 1) == Some("from") {
                        spec = Some(s);
                    }
                    break;
                }
                if self.op(j, ';')
                    || self.op(j, '(')
                    || self.op(j, '=')
                    || self.name_at(j).is_some_and(|n| {
                        matches!(
                            n,
                            "function" | "class" | "const" | "let" | "var" | "interface" | "enum"
                        )
                    })
                {
                    break;
                }
                j += 1;
            }
            if bare.is_some() && w == Some("import") {
                spec = bare.take();
            }
            let Some(target) = spec.and_then(|s| self.target(s)) else {
                k = j + 1;
                continue;
            };
            let export = w == Some("export");
            let mut i = k + 1;
            while i < j {
                if self.name_at(i) == Some("type") && !self.op(i + 1, ',') {
                    i += 1;
                    continue;
                }
                if self.op(i, '*') {
                    // `* as ns` or `export *`
                    if self.name_at(i + 1) == Some("as") {
                        if let Some(ns) = self.name_at(i + 2) {
                            self.imports.push((ns.to_string(), target.clone()));
                        }
                        i += 3;
                    } else {
                        self.imports.push(("*".into(), target.clone()));
                        i += 1;
                    }
                    continue;
                }
                if self.op(i, '{') {
                    let end = close(self.toks, i).min(j);
                    let mut e = i + 1;
                    while e < end {
                        let Some(orig) = self.name_at(e) else {
                            e += 1;
                            continue;
                        };
                        if orig == "type" && self.name_at(e + 1).is_some() {
                            e += 1;
                            continue;
                        }
                        let local = if self.name_at(e + 1) == Some("as") {
                            self.name_at(e + 2).unwrap_or(orig)
                        } else {
                            orig
                        };
                        self.imports
                            .push((local.to_string(), format!("{target}.{orig}")));
                        e += if local == orig { 1 } else { 3 };
                    }
                    i = end + 1;
                    continue;
                }
                if !export {
                    if let Some(d) = self.name_at(i).filter(|n| *n != "from") {
                        self.imports
                            .push((d.to_string(), format!("{target}.default")));
                    }
                }
                i += 1;
            }
            k = j + 1;
        }
    }

    /// The statements of a body (`from..to`) of the concept `owner`.
    fn body(&mut self, from: usize, to: usize, owner: usize) {
        // Inside a function or a test, variables are locals: what they use
        // is already in the enclosing concept's uses.
        let local = matches!(self.out[owner].kind, Kind::Function | Kind::Method);
        let mut k = from;
        let mut doc = String::new();
        let mut start = None;
        let mut default = false;
        while k < to {
            if let T::Doc(d) = &self.toks[k].t {
                doc = first_paragraph(d);
                k += 1;
                continue;
            }
            if self.op(k, '@') {
                // A decorator: `@Name(…)`.
                start.get_or_insert(k);
                k += 1;
                while self.name_at(k).is_some() && self.op(k + 1, '.') {
                    k += 2;
                }
                k += 1;
                if self.op(k, '(') {
                    k = close(self.toks, k) + 1;
                }
                continue;
            }
            let Some(w) = self.name_at(k) else {
                k += 1;
                continue;
            };
            if self.op(k.wrapping_sub(1), '.') {
                k += 1;
                continue;
            }
            if matches!(w, "export" | "declare" | "default" | "abstract" | "async")
                && !self.op(k + 1, '.')
                && !self.op(k + 1, '(')
            {
                default |= w == "default";
                start.get_or_insert(k);
                k += 1;
                continue;
            }
            let s = start.take().unwrap_or(k);
            let before = self.out.len();
            let next = match w {
                "function" => self.function(k, s, to, owner, &doc, default),
                "class" => self.class(k, s, to, owner, &doc, default),
                "interface" | "enum" | "namespace" | "module"
                    if self.name_at(k + 1).is_some() || self.lit(k + 1).is_some() =>
                {
                    self.type_decl(k, s, to, owner, &doc)
                }
                "type" if self.name_at(k + 1).is_some() && self.is_type_alias(k) => {
                    self.alias(k, s, to, owner, &doc)
                }
                "const" | "let" | "var" if self.name_at(k + 1).is_some() && !local => {
                    self.variable(k, s, to, owner, &doc)
                }
                "exports" | "module" if self.op(k + 1, '.') => self.commonjs(k, s, to, owner, &doc),
                _ if TEST_CALLS.contains(&w) => self.test_call(k, owner),
                _ => None,
            };
            if let (Some(_), true, Some(decl)) = (next, default, self.out.get(before)) {
                let id = decl.id.clone();
                self.imports.push(("default".into(), id));
            }
            default = false;
            doc.clear();
            k = match next {
                Some(n) => n,
                None => {
                    // Any other statement: at module level, what it names
                    // is used by the module (a script runs it).
                    let end = self.statement_end(k, to);
                    if !local {
                        let used = self.names(k, end + 1);
                        self.out[owner].uses.extend(used);
                    }
                    end + 1
                }
            };
        }
    }

    fn is_type_alias(&self, k: usize) -> bool {
        let mut j = k + 2;
        if self.op(j, '<') {
            j = self.angles(j, self.toks.len()) + 1;
        }
        self.op(j, '=')
    }

    fn child(&self, owner: usize, n: &str) -> String {
        format!("{}.{n}", self.out[owner].id)
    }

    fn concept(
        &self,
        id: String,
        kind: Kind,
        s: usize,
        end: usize,
        owner: usize,
        doc: &str,
    ) -> Concept {
        let mut c = Concept::new(&id, kind, &self.file, self.line(s), self.line(end));
        c.parent = Some(self.out[owner].id.clone());
        c.doc = doc.to_string();
        c.public = true;
        c
    }

    /// `function name<T>(…): R { … }` from `function` at `k`.
    fn function(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
        default: bool,
    ) -> Option<usize> {
        let mut j = k + 1;
        if self.op(j, '*') {
            j += 1;
        }
        let n = match self.name_at(j) {
            Some(n) => {
                j += 1;
                n.to_string()
            }
            None if default => "default".to_string(),
            None => return None,
        };
        let open = (j..to).find(|&i| self.op(i, '{') || self.op(i, ';'))?;
        let open = self.after_params(j, to).unwrap_or(open);
        let end = if self.op(open, '{') {
            close(self.toks, open)
        } else {
            open
        };
        let mut c = self.concept(self.child(owner, &n), Kind::Function, s, end, owner, doc);
        c.signature = format!("function {n}(…)");
        c.uses = self.names(j, end + 1);
        self.push(c);
        let i = self.out.len() - 1;
        if self.op(open, '{') {
            self.body(open + 1, end, i);
        }
        Some(end + 1)
    }

    /// The body `{` or `;` after a parameter list starting at or after `j`.
    fn after_params(&self, j: usize, to: usize) -> Option<usize> {
        let mut i = j;
        if self.op(i, '<') {
            i = self.angles(i, to) + 1;
        }
        if !self.op(i, '(') {
            return None;
        }
        i = close(self.toks, i) + 1;
        // A return type: up to `{` at depth 0 (object types are bracketed
        // inside `<…>` or after `:` — a `{` right after `:` is a type).
        while i < to {
            match self.toks[i].t {
                T::Op('{')
                    if !self.op(i - 1, ':') && !self.op(i - 1, '|') && !self.op(i - 1, '&') =>
                {
                    return Some(i);
                }
                T::Op('{') | T::Op('(') | T::Op('[') => i = close(self.toks, i),
                T::Op('<') => i = self.angles(i, to),
                T::Op(';') | T::Op('}') => return Some(i),
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// `describe('title', () => { … })`, `it.each(…)('title', …)`: a test
    /// concept named by its title, the calls inside nested.
    fn test_call(&mut self, k: usize, owner: usize) -> Option<usize> {
        let mut j = k + 1;
        // `.only`, `.skip`, `.each(table)`.
        while self.op(j, '.') && self.name_at(j + 1).is_some() {
            j += 2;
            if self.op(j, '(') && self.op(close(self.toks, j) + 1, '(') {
                j = close(self.toks, j) + 1; // `each(table)(…)`
            }
        }
        if !self.op(j, '(') {
            return None;
        }
        let title = self.lit(j + 1)?.to_string();
        let end = close(self.toks, j);
        let mut n = ident(&title.split_whitespace().collect::<Vec<_>>().join("_"));
        n.truncate(80);
        let id = self.child(owner, &n);
        let mut c = self.concept(id, Kind::Function, k, end, owner, "");
        c.signature = title;
        c.test = true;
        c.uses = self.names(j + 2, end);
        self.push(c);
        let i = self.out.len() - 1;
        // The callback's body.
        if let Some(open) = (j + 2..end).find(|&b| self.op(b, '{')) {
            let close_b = close(self.toks, open);
            self.body(open + 1, close_b, i);
        }
        Some(end + 1)
    }

    /// Repeated declarations (overloads, a test title written twice) share
    /// one concept, with further spans.
    fn push(&mut self, c: Concept) {
        if let Some(old) = self.out.iter_mut().find(|o| o.id == c.id) {
            old.also.push((c.start, c.end));
            old.uses.extend(c.uses);
            old.uses.sort();
            old.uses.dedup();
            old.test |= c.test;
            if old.doc.is_empty() {
                old.doc = c.doc;
            }
        } else {
            self.out.push(c);
        }
    }

    /// The `>` closing the `<` at `k`, or the bound when it is a comparison.
    fn angles(&self, k: usize, to: usize) -> usize {
        let mut depth = 0;
        let mut j = k;
        while j < to.min(self.toks.len()) {
            match self.toks[j].t {
                T::Op('<') => depth += 1,
                T::Op('>') if !self.op(j - 1, '=') => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                T::Op('(' | '[' | '{') => j = close(self.toks, j),
                T::Op(';' | ')' | '}') => return k,
                _ => {}
            }
            j += 1;
        }
        k
    }

    /// A dotted name from `k` and the index after it.
    fn dotted(&self, k: usize) -> (String, usize) {
        let mut parts = Vec::new();
        let mut j = k;
        while let Some(n) = self.name_at(j) {
            parts.push(n);
            if (self.op(j + 1, '.') || (self.op(j + 1, '?') && self.op(j + 2, '.')))
                && self
                    .name_at(j + 2 + usize::from(self.op(j + 1, '?')))
                    .is_some()
            {
                j += 2 + usize::from(self.op(j + 1, '?'));
            } else {
                j += 1;
                break;
            }
        }
        (parts.join("."), j)
    }

    /// The end of a statement from `k`: `;` at depth 0, or the end of a
    /// line that does not continue.
    fn statement_end(&self, k: usize, to: usize) -> usize {
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op('(' | '[' | '{') => {
                    j = close(self.toks, j);
                    if j + 1 < to && self.line(j + 1) > self.line(j) && !self.continues(j + 1) {
                        return j;
                    }
                }
                T::Op(';') => return j,
                T::Op('}') => return j.saturating_sub(1),
                _ => {
                    if j + 1 < to
                        && self.line(j + 1) > self.line(j)
                        && !self.continues(j)
                        && !self.continues(j + 1)
                        && !matches!(self.toks[j + 1].t, T::Op('{'))
                    {
                        return j;
                    }
                }
            }
            j += 1;
        }
        to.saturating_sub(1)
    }

    /// Dotted names used, keywords excepted; not members after a call.
    fn names(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut j = from;
        while j < to.min(self.toks.len()) {
            let Some(n) = self.name_at(j) else {
                j += 1;
                continue;
            };
            if self.op(j.wrapping_sub(1), '.') || (KEYWORDS.contains(&n) && n != "this") {
                j += 1;
                continue;
            }
            let (path, next) = self.dotted(j);
            out.push(path);
            j = next.max(j + 1);
        }
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_declarations_imports_and_tests() {
        let src = "import { join, split as cut } from './strings';\nimport * as path from 'node:path';\nimport React from 'react';\nconst fs = require('fs');\nvar _strings = interop(require('./strings'));\nrequire('./polyfill');\n\n/** Parses a list. */\nexport function parse(text: string): string[] {\n  return cut(text, ',');\n}\n\nexport const twice = (s: string) => join([s, s]);\nexport const LIMIT = 8\n\nexport default class Parser extends Base<string> implements Reader {\n  private cache = new Map();\n  constructor(readonly sep: string) { super(); }\n  /** Reads one item. */\n  read(s: string): string {\n    return this.cache.get(parse(s));\n  }\n  get size() { return this.cache.size }\n}\n\ninterface Reader extends Closeable { read(s: string): string }\ntype Item = { name: string };\nenum Mode { Fast, Safe }\nexports.helper = function () { return 1; };\n";
        let resolve = |spec: &str| (spec == "./strings").then(|| "src.strings".to_string());
        let cs = scan(src, "src.parse", "src/parse.ts", &resolve);
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "src.parse",
                "src.parse.parse",
                "src.parse.twice",
                "src.parse.LIMIT",
                "src.parse.Parser",
                "src.parse.Parser.cache",
                "src.parse.Parser.constructor",
                "src.parse.Parser.read",
                "src.parse.Parser.size",
                "src.parse.Reader",
                "src.parse.Item",
                "src.parse.Mode",
                "src.parse.Mode.Fast",
                "src.parse.Mode.Safe",
                "src.parse.helper",
            ]
        );
        let get = |id: &str| cs.iter().find(|c| c.id == id).unwrap();
        assert_eq!(get("src.parse.parse").doc, "Parses a list.");
        assert_eq!(get("src.parse.parse").kind, Kind::Function);
        assert!(get("src.parse.parse").uses.contains(&"cut".to_string()));
        assert_eq!(get("src.parse.twice").kind, Kind::Function);
        assert_eq!(get("src.parse.LIMIT").kind, Kind::Attribute);
        assert_eq!(get("src.parse.Parser").bases, ["Base", "Reader"]);
        assert_eq!(get("src.parse.Parser.read").doc, "Reads one item.");
        assert!(
            get("src.parse.Parser.read")
                .uses
                .contains(&"this.cache.get".to_string())
        );
        assert_eq!(get("src.parse.Reader").bases, ["Closeable"]);
        assert_eq!(get("src.parse.helper").kind, Kind::Function);
        let imports = &cs[0].imports;
        for (l, t) in [
            ("join", "src.strings.join"),
            ("cut", "src.strings.split"),
            ("path", "path"),
            ("React", "react.default"),
            ("fs", "fs"),
            ("_strings", "src.strings"),
            ("default", "src.parse.Parser"),
        ] {
            assert!(
                imports.contains(&(l.into(), t.into())),
                "{l} -> {t} in {imports:?}"
            );
        }
    }

    #[test]
    fn test_calls_are_concepts_named_by_their_titles() {
        let src = "import { parse } from '../src/parse';\n\ndescribe('parse', () => {\n  beforeEach(() => reset());\n  it('splits on commas', () => {\n    expect(parse('a,b')).toEqual(['a', 'b']);\n  });\n  test.each([[1], [2]])('handles %i', (n) => { parse(String(n)); });\n});\n\ntest('Base64 in CSS', async () => { await parse(''); });\n";
        let resolve = |spec: &str| (spec == "../src/parse").then(|| "src.parse".to_string());
        let cs = scan(src, "tests.parse_test", "tests/parse.test.ts", &resolve);
        let tests: Vec<(&str, &str)> = cs
            .iter()
            .filter(|c| c.test)
            .map(|c| (c.id.as_str(), c.signature.as_str()))
            .collect();
        assert_eq!(
            tests,
            [
                ("tests.parse_test.parse", "parse"),
                (
                    "tests.parse_test.parse.splits_on_commas",
                    "splits on commas"
                ),
                ("tests.parse_test.parse.handles__i", "handles %i"),
                ("tests.parse_test.Base64_in_CSS", "Base64 in CSS"),
            ]
        );
        assert!(
            cs[2].uses.contains(&"parse".to_string()),
            "{:?}",
            cs[2].uses
        );
        assert_eq!(
            module_name("packages/a-b/src/x.spec.tsx"),
            "packages.a_b.src.x_spec"
        );
    }
}
