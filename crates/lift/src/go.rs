//! Go: a syntax scan of a package's declarations and the names their bodies
//! use.
//!
//! A package is a directory: its files share one module (`pkg/x` of module
//! `example.com/m` is `m.pkg.x`), and an external test package
//! (`package x_test`) is a module of its own (`m.pkg.x_test`). Functions,
//! methods (under their receiver's type), types (structs and interfaces,
//! with their methods and embedded types as bases), constants and
//! variables; imports as bindings (an import of the module's own packages
//! resolves to them, others are libraries named by their last segment).
//! Exported names (a capital first letter) are public. `TestX`, `BenchmarkX`,
//! `ExampleX` and `FuzzX` functions of `_test.go` files are tests.

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

const KEYWORDS: [&str; 25] = [
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// A Go module: its directory and its path (`go.mod`'s `module` line).
#[derive(Debug, Clone)]
pub struct GoModule {
    pub dir: String,
    pub path: String,
}

/// Every `go.mod`, the deepest directory first.
pub fn modules(sources: &[(String, String)]) -> Vec<GoModule> {
    let mut out: Vec<GoModule> = sources
        .iter()
        .filter_map(|(rel, text)| {
            let dir = rel
                .strip_suffix("go.mod")?
                .trim_end_matches('/')
                .to_string();
            let path = text
                .lines()
                .find_map(|l| l.trim().strip_prefix("module "))?
                .trim()
                .trim_matches('"')
                .to_string();
            Some(GoModule { dir, path })
        })
        .collect();
    out.sort_by_key(|m| std::cmp::Reverse(m.dir.len()));
    out
}

/// A dotted name from path segments: `-` and `.` in a segment become `_`.
fn dotted<'a>(segs: impl Iterator<Item = &'a str>) -> String {
    segs.filter(|s| !s.is_empty())
        .map(|s| s.replace(['-', '.'], "_"))
        .collect::<Vec<_>>()
        .join(".")
}

/// The last segment of an import path that names a package (`/v2` is a
/// version, not a name).
fn package_segment(path: &str) -> &str {
    let mut segs = path.rsplit('/');
    let last = segs.next().unwrap_or(path);
    let version =
        last.len() > 1 && last.starts_with('v') && last[1..].chars().all(|c| c.is_ascii_digit());
    if version {
        segs.next().unwrap_or(last)
    } else {
        last
    }
}

/// The module id of a Go file's package: the short name of its module
/// (`example.com/tool/v2` gives `tool`) and its directory within it.
pub fn module_name(rel: &str, mods: &[GoModule]) -> String {
    let dir = rel.rsplit_once('/').map_or("", |(d, _)| d);
    let m = mods
        .iter()
        .find(|m| m.dir.is_empty() || dir == m.dir || dir.starts_with(&format!("{}/", m.dir)));
    match m {
        Some(m) => {
            let inner = dir.strip_prefix(m.dir.as_str()).unwrap_or(dir);
            dotted(std::iter::once(package_segment(&m.path)).chain(inner.split('/')))
        }
        None => {
            let d = dotted(dir.split('/'));
            if d.is_empty() { "main".to_string() } else { d }
        }
    }
}

/// What an import path stands for: a package of one of the codebase's
/// modules (its module id), or a library (its package name).
pub fn import_target(path: &str, mods: &[GoModule]) -> String {
    for m in mods {
        if path == m.path || path.starts_with(&format!("{}/", m.path)) {
            let inner = &path[m.path.len()..];
            return dotted(std::iter::once(package_segment(&m.path)).chain(inner.split('/')));
        }
    }
    package_segment(path).replace(['-', '.'], "_")
}

/// The imports of a file, read from its text: (local name, path).
fn imports(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut group = false;
    for l in src.lines() {
        let l = l.split("//").next().unwrap_or("").trim();
        let spec = if group {
            if l.starts_with(')') {
                group = false;
                continue;
            }
            l
        } else if let Some(r) = l.strip_prefix("import") {
            let r = r.trim();
            if let Some(r) = r.strip_prefix('(') {
                group = true;
                r.trim()
            } else {
                r
            }
        } else {
            continue;
        };
        let Some(q) = spec.find('"') else { continue };
        let Some(path) = spec[q + 1..].split('"').next() else {
            continue;
        };
        let alias = spec[..q].trim();
        out.push((alias.to_string(), path.to_string()));
    }
    out
}

struct Scan<'a> {
    toks: &'a [Tok],
    lines: Vec<&'a str>,
    module: String,
    file: String,
    test_file: bool,
    imports: Vec<(String, String)>,
    out: Vec<Concept>,
}

/// The concepts of one Go file.
pub fn scan(src: &str, module: &str, file: &str, mods: &[GoModule]) -> Vec<Concept> {
    let toks = tokens(src, false);
    // `package x_test`: an external test package, a module of its own.
    let package = toks
        .iter()
        .position(|t| name(t) == Some("package"))
        .and_then(|k| toks.get(k + 1))
        .and_then(name)
        .unwrap_or("");
    let module = if package.ends_with("_test") {
        format!("{module}_test")
    } else {
        module.to_string()
    };
    let imports = imports(src)
        .into_iter()
        .filter(|(alias, _)| alias != "_")
        .map(|(alias, path)| {
            let target = import_target(&path, mods);
            let local = if alias.is_empty() {
                package_segment(&path).replace(['-', '.'], "_")
            } else {
                alias
            };
            (local, target)
        })
        .collect::<Vec<_>>();
    let mut m = Concept::new(
        &module,
        Kind::Module,
        file,
        1,
        toks.last().map_or(1, |t| t.line),
    );
    m.imports = imports
        .iter()
        .map(|(l, p)| {
            if l == "." {
                ("*".to_string(), p.clone())
            } else {
                (l.clone(), p.clone())
            }
        })
        .collect();
    let mut s = Scan {
        toks: &toks,
        lines: src.lines().collect(),
        module: module.clone(),
        file: file.to_string(),
        test_file: file.ends_with("_test.go"),
        imports: m.imports.clone(),
        out: vec![m],
    };
    s.top();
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

    /// The `//` comment lines just above the declaration at `k`.
    fn doc_before(&self, k: usize) -> String {
        let mut text = Vec::new();
        let mut l = self.line(k) as usize;
        while l >= 2 {
            match self.lines.get(l - 2).map(|s| s.trim()) {
                Some(c) if c.starts_with("//") => {
                    text.push(c.trim_start_matches('/').trim());
                    l -= 1;
                }
                _ => break,
            }
        }
        text.reverse();
        first_paragraph(&text.join("\n"))
    }

    fn push(&mut self, id: String, kind: Kind, s: usize, e: usize, parent: String) -> usize {
        let n = id.rsplit('.').next().unwrap_or("").to_string();
        let mut c = Concept::new(&id, kind, &self.file, self.line(s), self.line(e));
        c.parent = Some(parent);
        c.public = n.starts_with(|ch: char| ch.is_uppercase());
        c.doc = self.doc_before(s);
        c.imports = self.imports.clone();
        self.out.push(c);
        self.out.len() - 1
    }

    fn top(&mut self) {
        let mut k = 0;
        while k < self.toks.len() {
            k = match self.name_at(k) {
                Some("func") => self.func(k),
                Some("type") => self.group(k, Self::type_spec),
                Some("const" | "var") => self.group(k, Self::value_spec),
                Some("import") => {
                    if self.op(k + 1, '(') {
                        close(self.toks, k + 1) + 1
                    } else {
                        k + 2
                    }
                }
                _ => k + 1,
            };
        }
    }

    /// `type X …`, `const X = …`, or a group of them in `( … )`.
    fn group(&mut self, k: usize, spec: fn(&mut Self, usize, usize) -> usize) -> usize {
        if self.op(k + 1, '(') {
            let end = close(self.toks, k + 1);
            let mut j = k + 2;
            while j < end {
                j = spec(self, j, end);
            }
            end + 1
        } else {
            spec(self, k + 1, self.toks.len())
        }
    }

    /// The end of a spec: the last token on its line, past brackets.
    fn spec_end(&self, k: usize, to: usize) -> usize {
        let mut j = k;
        while j < to {
            if matches!(self.toks[j].t, T::Op('(' | '[' | '{')) {
                j = close(self.toks, j);
            }
            if j + 1 >= to || self.line(j + 1) != self.line(j) {
                return j;
            }
            j += 1;
        }
        to.saturating_sub(1)
    }

    fn type_spec(&mut self, k: usize, to: usize) -> usize {
        let Some(n) = self.name_at(k).map(String::from) else {
            return k + 1;
        };
        let end = self.spec_end(k, to);
        let id = format!("{}.{n}", self.module);
        let i = self.push(id.clone(), Kind::Class, k, end, self.module.clone());
        self.out[i].signature = format!("type {n}");
        // The body of a struct or an interface: embedded types are bases,
        // an interface's methods are members.
        let body = (k..=end).find(|&j| {
            self.op(j, '{')
                && matches!(
                    self.name_at(j.wrapping_sub(1)),
                    Some("struct" | "interface")
                )
        });
        let mut uses = self.names(k + 1, end + 1);
        if let Some(b) = body {
            let interface = self.name_at(b - 1) == Some("interface");
            let close_b = close(self.toks, b);
            let mut j = b + 1;
            while j < close_b {
                let line_end = (j..close_b)
                    .find(|&x| x + 1 >= close_b || self.line(x + 1) != self.line(x))
                    .unwrap_or(close_b - 1);
                let first = self.name_at(j);
                let only_type = (j..=line_end)
                    .filter(|&x| self.name_at(x).is_some())
                    .count()
                    <= 2
                    && !self.op(j + 1, '(');
                if interface && self.op(j + 1, '(') {
                    if let Some(m) = first {
                        let mid = format!("{id}.{m}");
                        let x = self.push(mid, Kind::Method, j, line_end, id.clone());
                        self.out[x].signature = format!("{m}(…)");
                    }
                } else if only_type && !self.op(j + 1, ',') {
                    // An embedded type: `Base`, `*Base`, `pkg.Base`.
                    let path: Vec<&str> = (j..=line_end).filter_map(|x| self.name_at(x)).collect();
                    let single = (j..=line_end)
                        .all(|x| self.name_at(x).is_some() || self.op(x, '*') || self.op(x, '.'));
                    if single && !path.is_empty() && (path.len() == 1 || self.op(j + 1, '.')) {
                        self.out[i].bases.push(path.join("."));
                    }
                }
                j = line_end + 1;
            }
            uses.retain(|u| !u.is_empty());
        }
        self.out[i].uses = uses;
        end + 1
    }

    fn value_spec(&mut self, k: usize, to: usize) -> usize {
        let end = self.spec_end(k, to);
        // The names before the type or `=`: `A, B = 1, 2`, `C int`.
        let mut j = k;
        let mut names = Vec::new();
        while let Some(n) = self.name_at(j) {
            names.push(n.to_string());
            if self.op(j + 1, ',') {
                j += 2;
            } else {
                break;
            }
        }
        let uses = self.names(j + 1, end + 1);
        for n in names {
            if n == "_" {
                continue;
            }
            let id = format!("{}.{n}", self.module);
            let i = self.push(id, Kind::Attribute, k, end, self.module.clone());
            self.out[i].uses = uses.clone();
        }
        end + 1
    }

    /// `func Name(…) … { … }` or `func (r *T) Name(…) … { … }`.
    fn func(&mut self, k: usize) -> usize {
        let mut j = k + 1;
        let mut receiver = None;
        if self.op(j, '(') {
            let end = close(self.toks, j);
            let names: Vec<&str> = (j + 1..end)
                .take_while(|&x| !self.op(x, '['))
                .filter_map(|x| self.name_at(x))
                .collect();
            let (var, ty) = match names.as_slice() {
                [ty] => (None, *ty),
                [var, .., ty] => (Some(var.to_string()), *ty),
                [] => (None, ""),
            };
            receiver = Some((var, ty.to_string()));
            j = end + 1;
        }
        let Some(n) = self.name_at(j).map(String::from) else {
            return j + 1;
        };
        j += 1;
        if self.op(j, '[') {
            j = close(self.toks, j) + 1; // type parameters
        }
        let params = j;
        // The body: the first `{` after the parameters that does not open a
        // `struct{}` or `interface{}` type; none for a declaration only.
        let mut x = params;
        let mut body = None;
        while x < self.toks.len() {
            match self.toks[x].t {
                T::Op('(' | '[') => x = close(self.toks, x),
                T::Op('{') => {
                    if matches!(
                        self.name_at(x.wrapping_sub(1)),
                        Some("struct" | "interface")
                    ) {
                        x = close(self.toks, x);
                    } else {
                        body = Some(x);
                        break;
                    }
                }
                _ if x > params && self.line(x) != self.line(x - 1) && self.op(x - 1, ')') => break,
                _ => {}
            }
            x += 1;
        }
        let end = body.map_or(x.saturating_sub(1), |b| close(self.toks, b));
        let (id, parent, kind) = match &receiver {
            Some((_, ty)) if !ty.is_empty() => {
                let t = format!("{}.{ty}", self.module);
                (format!("{t}.{n}"), t, Kind::Method)
            }
            _ => (
                format!("{}.{n}", self.module),
                self.module.clone(),
                Kind::Function,
            ),
        };
        let i = self.push(id, kind, k, end, parent);
        let c = &mut self.out[i];
        c.signature = format!("func {n}(…)");
        if let Some((Some(var), _)) = &receiver {
            c.self_name = Some(var.clone());
        }
        c.test = self.test_file
            && kind == Kind::Function
            && ["Test", "Benchmark", "Example", "Fuzz"].iter().any(|p| {
                n.strip_prefix(p)
                    .is_some_and(|r| r.is_empty() || !r.starts_with(|ch: char| ch.is_lowercase()))
            });
        let uses = self.names(params, end + 1);
        self.out[i].uses = uses;
        end + 1
    }

    /// Dotted names used in `from..to`: `a`, `pkg.F`, `r.field.M`; not a
    /// member after a call or an index (`f().x`), not keywords.
    fn names(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut j = from;
        while j < to.min(self.toks.len()) {
            let Some(n) = self.name_at(j) else {
                j += 1;
                continue;
            };
            if self.op(j.wrapping_sub(1), '.') || KEYWORDS.contains(&n) {
                j += 1;
                continue;
            }
            let mut path = n.to_string();
            let mut x = j + 1;
            while self.op(x, '.') {
                match self.name_at(x + 1) {
                    Some(m) => {
                        path.push('.');
                        path.push_str(m);
                        x += 2;
                    }
                    None => break,
                }
            }
            out.push(path);
            j = x;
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
    fn packages_functions_methods_types_and_tests() {
        let mods = vec![GoModule {
            dir: String::new(),
            path: "example.com/tool/v2".into(),
        }];
        assert_eq!(
            module_name("internal/walk/walk.go", &mods),
            "tool.internal.walk"
        );
        assert_eq!(
            import_target("example.com/tool/v2/internal/walk", &mods),
            "tool.internal.walk"
        );
        assert_eq!(import_target("github.com/spf13/cobra", &mods), "cobra");
        let src = "package walk\n\nimport (\n\t\"fmt\"\n\tw \"example.com/tool/v2/internal/walk\"\n)\n\n// Walker walks.\ntype Walker struct {\n\tBase\n\tdepth int\n}\n\ntype Visitor interface {\n\tVisit(p string) error\n}\n\nconst (\n\tMax = 8\n\tmin = 1\n)\n\nfunc (w *Walker) Run(root string) error {\n\tfmt.Println(`raw\n{`)\n\treturn w.step(Max)\n}\n\nfunc New() *Walker { return &Walker{} }\n";
        let cs = scan(src, "tool.internal.walk", "internal/walk/walk.go", &mods);
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "tool.internal.walk",
                "tool.internal.walk.Walker",
                "tool.internal.walk.Visitor",
                "tool.internal.walk.Visitor.Visit",
                "tool.internal.walk.Max",
                "tool.internal.walk.min",
                "tool.internal.walk.Walker.Run",
                "tool.internal.walk.New",
            ]
        );
        let walker = &cs[1];
        assert_eq!(walker.bases, ["Base"]);
        assert_eq!(walker.doc, "Walker walks.");
        let run = &cs[6];
        assert_eq!(run.self_name.as_deref(), Some("w"));
        assert!(
            run.uses.contains(&"fmt.Println".to_string()),
            "{:?}",
            run.uses
        );
        assert!(run.uses.contains(&"w.step".to_string()));
        assert!(run.public && !cs[5].public);
        assert_eq!((run.start, run.end), (23, 27));
        let t = scan(
            "package walk_test\n\nimport \"testing\"\n\nfunc TestRun(t *testing.T) {}\nfunc helper() {}\n",
            "tool.internal.walk",
            "internal/walk/walk_test.go",
            &mods,
        );
        assert_eq!(t[0].id, "tool.internal.walk_test");
        assert!(t[1].test && !t[2].test);
    }
}
