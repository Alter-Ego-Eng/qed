//! Java: a syntax scan of types, their members and the names bodies use.
//!
//! A package is a module that its files share (`package org.acme.util;`
//! gives `org.acme.util`, the directory when there is none): its classes
//! are `org.acme.util.Strings`, nested types and members below them.
//! Classes, interfaces, enumerations, records and annotation types;
//! methods and constructors, fields; `extends` and `implements` as bases;
//! imports as bindings (`import a.b.C;`, `import a.b.*;`, `import static
//! a.b.C.f;`). `public` members are public; the members of an interface
//! are too. Methods annotated `@Test` (and JUnit's other test annotations)
//! are tests. Javadoc (`/** … */`) describes what follows.

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

const TYPE_WORDS: [&str; 5] = ["class", "interface", "enum", "record", "@interface"];

const MODIFIERS: [&str; 14] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "native",
    "synchronized",
    "transient",
    "volatile",
    "strictfp",
    "default",
    "sealed",
    "non",
];

const KEYWORDS: [&str; 32] = [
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
    "throws",
    "try",
    "catch",
    "finally",
    "this",
    "super",
    "null",
    "true",
    "false",
    "instanceof",
    "var",
    "yield",
    "assert",
    "void",
    "int",
    "long",
    "boolean",
    "double",
    "float",
    "char",
];

/// JUnit and TestNG annotations that make a method a test.
const TEST_ANNOTATIONS: [&str; 5] = [
    "Test",
    "ParameterizedTest",
    "RepeatedTest",
    "TestFactory",
    "TestTemplate",
];

/// The module of a Java file: its `package`, or its directory.
pub fn module_name(rel: &str, src: &str) -> String {
    let toks = tokens(src, false);
    if let Some(k) = toks.iter().position(|t| name(t) == Some("package")) {
        let mut parts = Vec::new();
        let mut j = k + 1;
        while let Some(n) = toks.get(j).and_then(name) {
            parts.push(n.to_string());
            if is_op(toks.get(j + 1), '.') {
                j += 2;
            } else {
                break;
            }
        }
        if !parts.is_empty() {
            return parts.join(".");
        }
    }
    let dir = rel.rsplit_once('/').map_or("", |(d, _)| d);
    let d: Vec<String> = dir
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.replace(['-', '.'], "_"))
        .collect();
    if d.is_empty() {
        "default".into()
    } else {
        d.join(".")
    }
}

struct Scan<'a> {
    toks: &'a [Tok],
    file: String,
    imports: Vec<(String, String)>,
    out: Vec<Concept>,
}

/// The concepts of one Java file.
pub fn scan(src: &str, module: &str, file: &str) -> Vec<Concept> {
    let toks = tokens(src, false);
    let mut m = Concept::new(
        module,
        Kind::Module,
        file,
        1,
        toks.last().map_or(1, |t| t.line),
    );
    let mut s = Scan {
        toks: &toks,
        file: file.to_string(),
        imports: Vec::new(),
        out: Vec::new(),
    };
    s.read_imports();
    m.imports = s.imports.clone();
    s.out.push(m);
    s.body(0, toks.len(), 0, true);
    s.out
}

impl<'a> Scan<'a> {
    fn name_at(&self, k: usize) -> Option<&'a str> {
        self.toks.get(k).and_then(name)
    }

    fn op(&self, k: usize, c: char) -> bool {
        is_op(self.toks.get(k), c)
    }

    fn line(&self, k: usize) -> u32 {
        self.toks.get(k).map_or(0, |t| t.line)
    }

    /// A dotted name from `k`: its text and the index after it.
    fn dotted(&self, k: usize) -> (String, usize) {
        let mut parts = Vec::new();
        let mut j = k;
        while let Some(n) = self.name_at(j) {
            parts.push(n);
            if self.op(j + 1, '.') && (self.name_at(j + 2).is_some() || self.op(j + 2, '*')) {
                if self.op(j + 2, '*') {
                    parts.push("*");
                    j += 3;
                    break;
                }
                j += 2;
            } else {
                j += 1;
                break;
            }
        }
        (parts.join("."), j)
    }

    fn read_imports(&mut self) {
        let mut k = 0;
        while k < self.toks.len() {
            if self.name_at(k) == Some("import") {
                let stat = self.name_at(k + 1) == Some("static");
                let (path, _) = self.dotted(k + 1 + usize::from(stat));
                if let Some(base) = path.strip_suffix(".*") {
                    self.imports.push(("*".into(), base.to_string()));
                } else if let Some(last) = path.rsplit('.').next() {
                    self.imports.push((last.to_string(), path.clone()));
                }
            }
            // Imports come before the first type.
            if self
                .name_at(k)
                .is_some_and(|n| TYPE_WORDS.contains(&n) && n != "record")
            {
                break;
            }
            k += 1;
        }
    }

    /// The `>` closing the `<` at `k` (or `k` itself if it is not one).
    fn angles(&self, k: usize, to: usize) -> usize {
        if !self.op(k, '<') {
            return k;
        }
        let mut depth = 0;
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op('<') => depth += 1,
                T::Op('>') => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                T::Op(';' | '{' | '}') => return j,
                _ => {}
            }
            j += 1;
        }
        to
    }

    /// The members of a body (`from..to`) of the concept `owner`.
    fn body(&mut self, from: usize, to: usize, owner: usize, interface: bool) {
        let mut k = from;
        let mut doc = String::new();
        let mut annotations: Vec<&str> = Vec::new();
        let mut public = false;
        let mut start = None;
        while k < to {
            match &self.toks[k].t {
                T::Doc(d) => {
                    doc = first_paragraph(d);
                    k += 1;
                    continue;
                }
                T::Op(';') => {
                    (annotations, public, start) = (Vec::new(), false, None);
                    k += 1;
                    continue;
                }
                T::Op('{') => {
                    // An initializer block, or an enum constant's body.
                    k = close(self.toks, k) + 1;
                    (annotations, public, start) = (Vec::new(), false, None);
                    continue;
                }
                T::Op('@') if self.name_at(k + 1) != Some("interface") => {
                    // The annotation's last name: `@org.junit.Test` is `Test`.
                    let (_, j) = self.dotted(k + 1);
                    annotations.push(self.name_at(j - 1).unwrap_or(""));
                    start.get_or_insert(k);
                    k = if self.op(j, '(') {
                        close(self.toks, j) + 1
                    } else {
                        j
                    };
                    continue;
                }
                _ => {}
            }
            let Some(w) = self.name_at(k) else {
                k += 1;
                continue;
            };
            if matches!(w, "package" | "import") {
                k = (k..to).find(|&j| self.op(j, ';')).unwrap_or(to) + 1;
                continue;
            }
            if MODIFIERS.contains(&w) || (w == "non" && self.op(k + 1, '-')) {
                public |= w == "public";
                start.get_or_insert(k);
                k += 1;
                continue;
            }
            let s = start.unwrap_or(k);
            let at_interface = self.op(k.wrapping_sub(1), '@') && w == "interface";
            if TYPE_WORDS.contains(&w) || at_interface {
                k = self.type_decl(k, s, to, owner, public || interface, &doc);
            } else {
                k = self.member(k, s, to, owner, public || interface, &doc, &annotations);
            }
            (annotations, public, start) = (Vec::new(), false, None);
            doc.clear();
        }
    }

    /// `class Name<T> extends A implements B, C { … }` from the keyword at `k`.
    #[allow(clippy::too_many_arguments)]
    fn type_decl(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        public: bool,
        doc: &str,
    ) -> usize {
        let kw = self.name_at(k).unwrap_or("class");
        let Some(n) = self.name_at(k + 1) else {
            return k + 1;
        };
        let open = (k + 2..to).find(|&j| self.op(j, '{'));
        let Some(open) = open else {
            return to;
        };
        let end = close(self.toks, open);
        let id = format!("{}.{n}", self.out[owner].id);
        let mut c = Concept::new(&id, Kind::Class, &self.file, self.line(s), self.line(end));
        c.parent = Some(self.out[owner].id.clone());
        c.public = public;
        c.doc = doc.to_string();
        c.signature = format!("{kw} {n}");
        c.self_name = Some("this".into());
        // A package's module is shared by its files: each concept keeps its
        // file's imports.
        c.imports = self.imports.clone();
        // Bases: the names after `extends` and `implements`, outside `<…>`.
        let mut j = k + 2;
        let mut collecting = false;
        while j < open {
            if self.op(j, '<') {
                j = self.angles(j, open) + 1;
                continue;
            }
            match self.name_at(j) {
                Some("extends" | "implements") => collecting = true,
                Some("permits") => collecting = false,
                Some(_) if collecting => {
                    let (b, next) = self.dotted(j);
                    c.bases.push(b);
                    j = next;
                    continue;
                }
                _ => {}
            }
            j += 1;
        }
        // A record's components are its fields.
        if kw == "record" && self.op(k + 2, '(') {
            c.uses = self.names(k + 2, close(self.toks, k + 2));
        }
        self.out.push(c);
        let i = self.out.len() - 1;
        let interface = matches!(kw, "interface") || self.op(k.wrapping_sub(1), '@');
        let mut from = open + 1;
        if kw == "enum" {
            // The constants come first, up to `;` at depth 0.
            let mut j = open + 1;
            while j < end {
                match self.toks[j].t {
                    T::Op('(' | '{') => j = close(self.toks, j),
                    T::Op(';') => break,
                    _ => {
                        if let Some(cn) = self.name_at(j) {
                            if !self.op(j.wrapping_sub(1), '.') && !self.op(j.wrapping_sub(1), '@')
                            {
                                let cid = format!("{id}.{cn}");
                                let mut ec = Concept::new(
                                    &cid,
                                    Kind::Attribute,
                                    &self.file,
                                    self.line(j),
                                    self.line(j),
                                );
                                ec.parent = Some(id.clone());
                                ec.public = true;
                                self.out.push(ec);
                            }
                        }
                    }
                }
                j += 1;
            }
            from = j;
        }
        self.body(from, end, i, interface);
        end + 1
    }

    /// A method, a constructor or a field, from its first word at `k`.
    #[allow(clippy::too_many_arguments)]
    fn member(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        public: bool,
        doc: &str,
        annotations: &[&str],
    ) -> usize {
        // Up to `(` (a method), `=` or `;` (a field), past type arguments.
        let mut j = k;
        let mut last_name = None;
        while j < to {
            match self.toks[j].t {
                T::Op('<') => j = self.angles(j, to),
                T::Op('(') | T::Op('=') | T::Op(';') | T::Op('{') | T::Op('}') => break,
                T::Name(_) => last_name = Some(j),
                _ => {}
            }
            j += 1;
        }
        let Some(nk) = last_name else {
            return j + 1;
        };
        let n = self.name_at(nk).unwrap_or("").to_string();
        if KEYWORDS.contains(&n.as_str()) && n != "this" {
            return self.statement_end(j, to) + 1;
        }
        let owner_id = self.out[owner].id.clone();
        let owner_class = self.out[owner].kind == Kind::Class;
        if self.op(j, '(') {
            let params_end = close(self.toks, j);
            // `throws …`, then a body or `;` (abstract, interface).
            let mut b = params_end + 1;
            while b < to && !self.op(b, '{') && !self.op(b, ';') {
                b += 1;
            }
            let end = if self.op(b, '{') {
                close(self.toks, b)
            } else {
                b
            };
            let id = format!("{owner_id}.{n}");
            let kind = if owner_class {
                Kind::Method
            } else {
                Kind::Function
            };
            let mut c = Concept::new(&id, kind, &self.file, self.line(s), self.line(end));
            c.parent = Some(owner_id);
            c.public = public;
            c.doc = doc.to_string();
            c.signature = format!("{n}(…)");
            c.self_name = Some("this".into());
            c.imports = self.imports.clone();
            c.test = annotations.iter().any(|a| TEST_ANNOTATIONS.contains(a));
            c.uses = self.names(k, end + 1);
            self.push(c);
            return end + 1;
        }
        // A field (or several: `int a, b = 2;`).
        let end = self.statement_end(j, to);
        let id = format!("{owner_id}.{n}");
        let mut c = Concept::new(
            &id,
            Kind::Attribute,
            &self.file,
            self.line(s),
            self.line(end),
        );
        c.parent = Some(owner_id);
        c.public = public;
        c.doc = doc.to_string();
        c.uses = self.names(k, end);
        self.push(c);
        end + 1
    }

    /// Overloads share one concept, with further spans.
    fn push(&mut self, c: Concept) {
        if let Some(old) = self.out.iter_mut().find(|o| o.id == c.id) {
            old.also.push((c.start, c.end));
            old.uses.extend(c.uses);
            old.test |= c.test;
        } else {
            self.out.push(c);
        }
    }

    /// The `;` ending a statement from `k`, past brackets.
    fn statement_end(&self, k: usize, to: usize) -> usize {
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op('(' | '[' | '{') => j = close(self.toks, j),
                T::Op(';') => return j,
                T::Op('}') => return j.saturating_sub(1),
                _ => {}
            }
            j += 1;
        }
        to.saturating_sub(1)
    }

    /// Dotted names used: `Strings.join`, `this.cache.get`, `List`; not a
    /// member after a call (`f().x`), keywords or annotations.
    fn names(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut j = from;
        while j < to.min(self.toks.len()) {
            let Some(n) = self.name_at(j) else {
                j += 1;
                continue;
            };
            if self.op(j.wrapping_sub(1), '.')
                || (KEYWORDS.contains(&n) && n != "this")
                || MODIFIERS.contains(&n)
            {
                j += 1;
                continue;
            }
            let (path, next) = self.dotted(j);
            if !path.ends_with('*') {
                out.push(path);
            }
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
    fn packages_types_members_and_tests() {
        let src = "package org.acme.util;\n\nimport java.util.List;\nimport org.acme.core.*;\nimport static org.junit.Assert.assertEquals;\n\n/** Joins strings. */\npublic final class Strings extends Base implements Joiner<String>, Cloneable {\n    private static final int LIMIT = 8;\n\n    public Strings(int n) { this.n = n; }\n\n    /** Joins with a separator. */\n    public static String join(List<String> parts, String sep) {\n        return Core.concat(parts, sep, LIMIT);\n    }\n\n    enum Mode { FAST, SAFE; int weight() { return 1; } }\n\n    @Test\n    void joinsTwo() { assertEquals(\"a,b\", join(List.of(\"a\", \"b\"), \",\")); }\n}\n";
        assert_eq!(
            module_name("src/main/java/org/acme/util/Strings.java", src),
            "org.acme.util"
        );
        let cs = scan(src, "org.acme.util", "Strings.java");
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "org.acme.util",
                "org.acme.util.Strings",
                "org.acme.util.Strings.LIMIT",
                "org.acme.util.Strings.Strings",
                "org.acme.util.Strings.join",
                "org.acme.util.Strings.Mode",
                "org.acme.util.Strings.Mode.FAST",
                "org.acme.util.Strings.Mode.SAFE",
                "org.acme.util.Strings.Mode.weight",
                "org.acme.util.Strings.joinsTwo",
            ]
        );
        let class = &cs[1];
        assert_eq!(class.bases, ["Base", "Joiner", "Cloneable"]);
        assert_eq!(class.doc, "Joins strings.");
        assert!(class.public && !cs[2].public);
        let join = &cs[4];
        assert_eq!(join.doc, "Joins with a separator.");
        assert!(
            join.uses.contains(&"Core.concat".to_string()),
            "{:?}",
            join.uses
        );
        assert!(cs[9].test && !join.test);
        assert_eq!(
            cs[0].imports,
            [
                ("List".to_string(), "java.util.List".to_string()),
                ("*".to_string(), "org.acme.core".to_string()),
                (
                    "assertEquals".to_string(),
                    "org.junit.Assert.assertEquals".to_string()
                ),
            ]
        );
    }
}
