//! The structure lift: the concept graph of an existing codebase.
//!
//! A deterministic, non-intrusive reading of declarations only (a syntax
//! scan, no semantic analysis): modules, classes, functions and attributes,
//! each with its span, signature and first docstring paragraph, and the
//! dependencies between them (imports, base classes, names used). This is the
//! *structure* level of a qed model; libraries the code imports stay there as
//! external concepts. The same files and the same lifter version always give
//! the same graph, byte for byte.
//!
//! On top of the graph: the concept at a source line ([`Graph::at`]), the
//! impact of a change as the concepts that depend on it ([`Graph::impact`]),
//! and deterministic retrieval of the files an issue text is about
//! ([`Graph::rank_files`]).

pub mod c;
mod check;
pub use check::Problem;
mod clike;
pub mod cpp;
pub mod go;
pub mod java;
pub mod python;
mod retrieve;
pub mod rust;
pub mod ts;

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A language the lift reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Python,
    Rust,
    C,
    Cpp,
    Go,
    Java,
    /// TypeScript and JavaScript.
    TypeScript,
}

impl Language {
    pub fn parse(s: &str) -> Option<Language> {
        match s {
            "python" | "py" => Some(Language::Python),
            "rust" | "rs" => Some(Language::Rust),
            "c" => Some(Language::C),
            "cpp" | "c++" => Some(Language::Cpp),
            "go" => Some(Language::Go),
            "java" => Some(Language::Java),
            "ts" | "typescript" | "js" | "javascript" => Some(Language::TypeScript),
            _ => None,
        }
    }

    /// Whether a file of this name is read for this language.
    fn reads(self, name: &str) -> bool {
        match self {
            Language::Python => name.ends_with(".py"),
            Language::Rust => name.ends_with(".rs") || name == "Cargo.toml",
            Language::C => name.ends_with(".c") || name.ends_with(".h"),
            Language::Cpp => cpp::is_cpp(name) || name.ends_with(".h"),
            Language::Go => name.ends_with(".go") || name == "go.mod",
            Language::Java => name.ends_with(".java"),
            Language::TypeScript => ts::is_source(name) || name == "package.json",
        }
    }

    /// Whether a source file is of a language the lift reads.
    pub fn source(file: &str) -> bool {
        [".py", ".rs", ".c", ".h", ".go", ".java"]
            .iter()
            .any(|e| file.ends_with(e))
            || cpp::is_cpp(file)
            || ts::is_source(file)
    }
}

/// What a concept is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Module,
    Class,
    Function,
    Method,
    Attribute,
    /// A module outside the codebase (a library): it stays abstract.
    External,
}

/// One concept of the structure level.
#[derive(Debug, Clone, Serialize)]
pub struct Concept {
    /// Qualified name: `package.module.Class.method`.
    pub id: String,
    pub kind: Kind,
    pub file: String,
    pub start: u32,
    pub end: u32,
    /// Further spans: re-definitions of the same name (under another condition).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<(u32, u32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub signature: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// Base classes, as written.
    #[serde(skip)]
    pub bases: Vec<String>,
    /// Dotted names used, as written.
    #[serde(skip)]
    pub uses: Vec<String>,
    /// Import bindings of this scope: local name, imported path.
    #[serde(skip)]
    pub imports: Vec<(String, String)>,
    /// A method's first parameter (`self`, `cls`).
    #[serde(skip)]
    pub self_name: Option<String>,
    /// Python module: every name its code binds outside functions and
    /// classes (in blocks, tuple targets, loops), and names functions declare
    /// `global`; with `dynamic`, names it may also make at run time.
    #[serde(skip)]
    pub binds: BTreeSet<String>,
    /// Python module: it makes names at run time (`globals()`, `exec`).
    #[serde(skip)]
    pub dynamic: bool,
    /// Resolved dependencies: concept ids this one uses.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub depends: BTreeSet<String>,
    /// Visible outside its module (Python: no leading `_`; Rust: `pub`;
    /// C: not `static`).
    #[serde(skip)]
    pub public: bool,
    /// Marked as a test by an attribute (`#[test]`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
}

impl Concept {
    pub fn new(id: &str, kind: Kind, file: &str, start: u32, end: u32) -> Self {
        Concept {
            id: id.into(),
            kind,
            file: file.into(),
            start,
            end,
            also: Vec::new(),
            parent: None,
            signature: String::new(),
            doc: String::new(),
            bases: Vec::new(),
            uses: Vec::new(),
            imports: Vec::new(),
            binds: BTreeSet::new(),
            dynamic: false,
            self_name: None,
            depends: BTreeSet::new(),
            public: !id.rsplit('.').next().unwrap_or(id).starts_with('_'),
            test: false,
        }
    }
}

/// The concept graph of a codebase.
#[derive(Debug, Default, Serialize)]
pub struct Graph {
    pub concepts: BTreeMap<String, Concept>,
    /// Concepts by file, in source order.
    #[serde(skip)]
    by_file: BTreeMap<String, Vec<String>>,
    /// Module id of each file.
    #[serde(skip)]
    pub modules: BTreeMap<String, String>,
    /// Reverse dependencies.
    #[serde(skip)]
    users: BTreeMap<String, BTreeSet<String>>,
    /// First segments of the codebase's own modules.
    #[serde(skip)]
    tops: BTreeSet<String>,
    /// C: the one global namespace, a name to its definition.
    #[serde(skip)]
    globals: BTreeMap<String, String>,
    /// C++: concepts by qualified name (`fmt.v11.buffer.grow`, the module
    /// left out), a definition before a declaration in a header.
    #[serde(skip)]
    cpp_keys: BTreeMap<String, Vec<String>>,
    /// C++: qualified names by their last segment.
    #[serde(skip)]
    cpp_tails: BTreeMap<String, Vec<String>>,
    /// Files read as C++.
    #[serde(skip)]
    cpp_files: BTreeSet<String>,
    /// Nesting of C++ lookups (a class's bases are looked up from the
    /// class, which may lead back to it): bounded.
    #[serde(skip)]
    cpp_depth: std::cell::Cell<u32>,
}

/// Directories never read: version control, environments, caches, builds.
const SKIP: [&str; 10] = [
    ".git",
    ".hg",
    ".tox",
    ".nox",
    ".venv",
    "venv",
    "node_modules",
    "__pycache__",
    ".eggs",
    "site-packages",
];

/// Build outputs, skipped at the root only: deeper, such a directory is
/// source (Rust's `src/build/` module, a Python package named `build`).
const SKIP_AT_ROOT: [&str; 3] = ["build", "dist", "target"];

impl Graph {
    /// Lifts every `.py` file under `root` (sorted, so the result does not
    /// depend on the file system's order).
    pub fn lift_python(root: &Path) -> std::io::Result<Graph> {
        let mut files = Vec::new();
        collect(root, root, &mut files)?;
        files.sort();
        let mut sources = Vec::new();
        for rel in &files {
            let bytes = std::fs::read(root.join(rel))?;
            sources.push((rel.clone(), String::from_utf8_lossy(&bytes).into_owned()));
        }
        Ok(Graph::from_python_sources(root, &sources))
    }

    /// Lifts every Python, Rust and C file under `root`.
    pub fn lift(root: &Path) -> std::io::Result<Graph> {
        Graph::lift_languages(
            root,
            &[
                Language::Python,
                Language::Rust,
                Language::C,
                Language::Cpp,
                Language::Go,
                Language::Java,
                Language::TypeScript,
            ],
        )
    }

    /// Lifts the files of the given languages under `root`.
    pub fn lift_languages(root: &Path, languages: &[Language]) -> std::io::Result<Graph> {
        let mut files = Vec::new();
        collect_with(root, root, &mut files, &|n| {
            languages.iter().any(|l| l.reads(n))
        })?;
        files.sort();
        let mut sources = Vec::new();
        for rel in &files {
            let bytes = std::fs::read(root.join(rel))?;
            sources.push((rel.clone(), String::from_utf8_lossy(&bytes).into_owned()));
        }
        Ok(Graph::from_sources(root, &sources))
    }

    /// Lifts the given files of any supported language; `Cargo.toml` files
    /// name Rust crates.
    pub fn from_sources(root: &Path, sources: &[(String, String)]) -> Graph {
        let py: Vec<(String, String)> = sources
            .iter()
            .filter(|(p, _)| p.ends_with(".py"))
            .cloned()
            .collect();
        let mut g = Graph::from_python_sources_unresolved(root, &py);
        let crates = rust::crates(sources);
        let go_mods = go::modules(sources);
        let ts_resolve = ts_resolver(sources);
        // `.h` is C in a codebase with C sources, C++ otherwise.
        let c_headers = sources.iter().any(|(p, _)| p.ends_with(".c"));
        for (rel, src) in sources {
            if cpp::is_header(rel) && fortran(src) {
                continue; // a Fortran include file (`interface … end interface`)
            }
            if ts::is_source(rel) {
                let module = ts::module_name(rel);
                let resolve = |spec: &str| ts_resolve(rel, spec);
                g.add_file(rel, &module, ts::scan(src, &module, rel, &resolve));
            } else if rel.ends_with(".java") {
                let module = java::module_name(rel, src);
                g.add_file(rel, &module, java::scan(src, &module, rel));
            } else if rel.ends_with(".go") {
                let module = go::module_name(rel, &go_mods);
                let concepts = go::scan(src, &module, rel, &go_mods);
                let module = concepts[0].id.clone();
                g.add_file(rel, &module, concepts);
            } else if rel.ends_with(".rs") {
                let (module, root_module) = rust::module_name(rel, &crates);
                let module = if g.concepts.contains_key(&module) {
                    rel.trim_end_matches(".rs").replace('/', ".")
                } else {
                    module
                };
                g.add_file(rel, &module, rust::scan(src, &module, &root_module, rel));
            } else if rel.ends_with(".c")
                || (rel.ends_with(".h") && c_headers && !cpp::looks_cpp(src))
            {
                let module = c::module_name(rel);
                g.add_file(rel, &module, c::scan(src, &module, rel));
            } else if cpp::is_cpp(rel) || rel.ends_with(".h") {
                let module = cpp::module_name(rel);
                g.cpp_files.insert(rel.clone());
                g.add_file(rel, &module, cpp::scan(src, &module, rel));
            }
        }
        // Rust: an integration test runs the crate's binary when the crate has
        // no library (it can reach nothing else), or when it asks Cargo for
        // the binary (`cargo_bin`, assert_cmd): it then depends on `main`.
        for krate in &crates {
            let mains: Vec<String> = krate
                .bins
                .iter()
                .map(|(_, p)| format!("{}.main", rust::module_name(p, &crates).0))
                .filter(|m| g.concepts.contains_key(m))
                .collect();
            if mains.is_empty() {
                continue;
            }
            let tests = if krate.dir.is_empty() {
                "tests/".to_string()
            } else {
                format!("{}/tests/", krate.dir)
            };
            for c in g.concepts.values_mut() {
                let runs_binary =
                    krate.lib.is_none() || c.uses.iter().any(|u| u.ends_with("cargo_bin"));
                if c.file.starts_with(&tests) && c.kind == Kind::Function && runs_binary {
                    c.uses.extend(mains.iter().cloned());
                }
            }
        }
        // C: one global namespace; a definition in a `.c` file wins over a
        // declaration in a header.
        for c in g.concepts.values() {
            if (c.file.ends_with(".c") || c.file.ends_with(".h"))
                && c.parent
                    .as_deref()
                    .is_some_and(|p| g.concepts.get(p).is_some_and(|m| m.kind == Kind::Module))
            {
                {
                    let name = c.id.rsplit('.').next().unwrap_or("").to_string();
                    let better = match g.globals.get(&name) {
                        None => true,
                        Some(old) => g.concepts[old].file.ends_with(".h") && c.file.ends_with(".c"),
                    };
                    if better && c.kind != Kind::Module {
                        g.globals.insert(name, c.id.clone());
                    }
                }
            }
        }
        g.index_cpp();
        g.resolve();
        g.link_cpp();
        g
    }

    /// The C++ index: qualified names of the concepts of C++ files.
    fn index_cpp(&mut self) {
        for c in self.concepts.values() {
            if !self.cpp_files.contains(&c.file) || c.kind == Kind::Module && c.parent.is_none() {
                continue;
            }
            let Some(m) = self.modules.get(&c.file) else {
                continue;
            };
            let Some(key) =
                c.id.strip_prefix(m.as_str())
                    .and_then(|k| k.strip_prefix('.'))
            else {
                continue;
            };
            self.cpp_keys
                .entry(key.to_string())
                .or_default()
                .push(c.id.clone());
        }
        for (key, ids) in self.cpp_keys.iter_mut() {
            // Definitions (outside headers) first, then by id.
            ids.sort_by_key(|id| (cpp::is_header(&self.concepts[id].file), id.clone()));
            let last = key.rsplit('.').next().unwrap_or(key).to_string();
            self.cpp_tails.entry(last).or_default().push(key.clone());
        }
    }

    /// A C++ declaration and its definition (a header and a source file,
    /// one qualified name) reach each other.
    fn link_cpp(&mut self) {
        let groups: Vec<Vec<String>> = self
            .cpp_keys
            .values()
            .filter(|v| v.len() > 1)
            .cloned()
            .collect();
        for ids in groups {
            for a in &ids {
                for b in &ids {
                    if a != b
                        && self
                            .concepts
                            .get_mut(a)
                            .is_some_and(|c| c.depends.insert(b.clone()))
                    {
                        self.users.entry(b.clone()).or_default().insert(a.clone());
                    }
                }
            }
        }
    }

    /// A name used in C++: members of the enclosing classes (and their
    /// bases) and namespaces, `using` declarations, then qualified names,
    /// innermost namespace first, then a unique qualified name ending so.
    fn lookup_cpp(&self, from: &str, name: &str) -> Option<Target> {
        if self.cpp_depth.get() > 8 {
            return None;
        }
        self.cpp_depth.set(self.cpp_depth.get() + 1);
        let found = self.lookup_cpp_inner(from, name);
        self.cpp_depth.set(self.cpp_depth.get() - 1);
        found
    }

    fn lookup_cpp_inner(&self, from: &str, name: &str) -> Option<Target> {
        let segs: Vec<&str> = name.split('.').collect();
        let (head, rest) = (segs[0], &segs[1..]);
        let me = &self.concepts[from];
        let module = self.modules.get(&me.file)?;
        let mut cur = Some(me);
        while let Some(c) = cur {
            if c.id != from || c.kind != Kind::Function {
                let child = format!("{}.{}", c.id, head);
                if self.concepts.contains_key(&child) {
                    return Some(Target::Concept(self.walk(child, rest, 0)));
                }
                if c.kind == Kind::Class && c.id != from {
                    if let Some(m) = self.member(&c.id, head, 0) {
                        return Some(Target::Concept(self.walk(m, rest, 0)));
                    }
                }
                for (local, path) in c.imports.iter().rev() {
                    if local == head {
                        let full = std::iter::once(path.as_str())
                            .chain(rest.iter().copied())
                            .collect::<Vec<_>>()
                            .join(".");
                        return self.cpp_key(&full, "");
                    }
                }
            }
            cur = c.parent.as_ref().and_then(|p| self.concepts.get(p));
        }
        // The namespaces around `from`, innermost first.
        let key = from
            .strip_prefix(module.as_str())
            .and_then(|k| k.strip_prefix('.'))
            .unwrap_or("");
        self.cpp_key(name, key)
    }

    fn cpp_key(&self, name: &str, around: &str) -> Option<Target> {
        let mut prefix: Vec<&str> = if around.is_empty() {
            vec![]
        } else {
            around.split('.').collect()
        };
        loop {
            let key = if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{}.{name}", prefix.join("."))
            };
            if let Some(ids) = self.cpp_keys.get(&key) {
                return Some(Target::Concept(ids[0].clone()));
            }
            if prefix.pop().is_none() {
                break;
            }
        }
        let last = name.rsplit('.').next().unwrap_or(name);
        let suffix = format!(".{name}");
        let found: Vec<&String> = self
            .cpp_tails
            .get(last)?
            .iter()
            .filter(|k| k.as_str() == name || k.ends_with(&suffix))
            .collect();
        match found.as_slice() {
            [one] => Some(Target::Concept(self.cpp_keys[*one][0].clone())),
            _ => None,
        }
    }

    fn add_file(&mut self, rel: &str, module: &str, concepts: Vec<Concept>) {
        self.modules.insert(rel.to_string(), module.to_string());
        for c in concepts {
            self.by_file
                .entry(rel.to_string())
                .or_default()
                .push(c.id.clone());
            self.concepts.entry(c.id.clone()).or_insert(c);
        }
    }

    /// Lifts the given files (relative paths with `/`, and their text).
    /// `root`, when it exists, is used to find packages (`__init__.py`).
    pub fn from_python_sources(root: &Path, sources: &[(String, String)]) -> Graph {
        let mut g = Graph::from_python_sources_unresolved(root, sources);
        g.resolve();
        g
    }

    fn from_python_sources_unresolved(root: &Path, sources: &[(String, String)]) -> Graph {
        let paths: BTreeSet<&str> = sources.iter().map(|(p, _)| p.as_str()).collect();
        let mut g = Graph::default();
        for (rel, src) in sources {
            let (mut module, package) = module_name(rel, &paths, root);
            if g.concepts.contains_key(&module) {
                module = rel.trim_end_matches(".py").replace('/', ".");
            }
            g.modules.insert(rel.clone(), module.clone());
            for c in python::scan(src, &module, &package, rel) {
                g.by_file.entry(rel.clone()).or_default().push(c.id.clone());
                g.concepts.entry(c.id.clone()).or_insert(c);
            }
        }
        g
    }

    fn resolve(&mut self) {
        self.tops = self
            .modules
            .values()
            .filter_map(|m| m.split('.').next())
            .map(String::from)
            .collect();
        let ids: Vec<String> = self.concepts.keys().cloned().collect();
        let fixtures = self.fixtures();
        let mut externals = BTreeSet::new();
        let mut resolved: Vec<(String, BTreeSet<String>)> = Vec::new();
        for id in &ids {
            let c = &self.concepts[id];
            let mut deps = BTreeSet::new();
            let names = c.uses.iter().chain(c.bases.iter());
            for name in names {
                match self.lookup(id, name) {
                    Some(Target::Concept(t)) if &t != id => {
                        deps.insert(t);
                    }
                    Some(Target::External(top)) => {
                        let e = format!("<{top}>");
                        externals.insert(top);
                        deps.insert(e);
                    }
                    // A pytest fixture, requested by naming it as a parameter.
                    None if !name.contains('.') => {
                        if let Some(f) = self.fixture(c, name, &fixtures) {
                            if &f != id {
                                deps.insert(f);
                            }
                        }
                    }
                    _ => {}
                }
            }
            resolved.push((id.clone(), deps));
        }
        for (id, deps) in resolved {
            for d in &deps {
                self.users.entry(d.clone()).or_default().insert(id.clone());
            }
            self.concepts.get_mut(&id).unwrap().depends = deps;
        }
        for top in externals {
            let id = format!("<{top}>");
            self.concepts
                .insert(id.clone(), Concept::new(&id, Kind::External, "", 0, 0));
        }
    }

    /// pytest fixtures (functions decorated `pytest.fixture` or `fixture`) by name.
    fn fixtures(&self) -> BTreeMap<String, Vec<String>> {
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for c in self.concepts.values() {
            if c.kind == Kind::Function
                && c.uses
                    .iter()
                    .any(|u| u == "pytest.fixture" || u == "fixture")
            {
                out.entry(c.id.rsplit('.').next().unwrap_or("").to_string())
                    .or_default()
                    .push(c.id.clone());
            }
        }
        out
    }

    /// The fixture a test function's parameter `name` requests, as pytest
    /// finds it: in the test's own module, then in `conftest.py` files from
    /// the test's directory up, then the only fixture of that name anywhere
    /// (a plugin).
    fn fixture(
        &self,
        c: &Concept,
        name: &str,
        fixtures: &BTreeMap<String, Vec<String>>,
    ) -> Option<String> {
        if !matches!(c.kind, Kind::Function | Kind::Method) || !Graph::is_test_file(&c.file) {
            return None;
        }
        let found = fixtures.get(name)?;
        let module = self.modules.get(&c.file)?;
        if let Some(f) = found.iter().find(|f| {
            f.strip_prefix(module.as_str())
                .is_some_and(|r| r.starts_with('.'))
        }) {
            return Some(f.clone());
        }
        let mut dir = c.file.rsplit_once('/').map_or("", |(d, _)| d).to_string();
        loop {
            let conftest = if dir.is_empty() {
                "conftest.py".to_string()
            } else {
                format!("{dir}/conftest.py")
            };
            if let Some(m) = self.modules.get(&conftest) {
                if let Some(f) = found.iter().find(|f| {
                    f.strip_prefix(m.as_str())
                        .is_some_and(|r| r.starts_with('.'))
                }) {
                    return Some(f.clone());
                }
            }
            if dir.is_empty() {
                break;
            }
            dir = dir.rsplit_once('/').map_or("", |(d, _)| d).to_string();
        }
        (found.len() == 1).then(|| found[0].clone())
    }

    /// The scopes a name is looked up in, innermost first: the functions and
    /// the module that enclose `id` (class bodies are not scopes for their
    /// methods, as in Python).
    fn scopes(&self, id: &str) -> Vec<&Concept> {
        let mut out = Vec::new();
        let mut cur = self.concepts.get(id);
        while let Some(c) = cur {
            if matches!(c.kind, Kind::Function | Kind::Method | Kind::Module) || c.id == id {
                out.push(c);
            }
            cur = c.parent.as_ref().and_then(|p| self.concepts.get(p));
        }
        out
    }

    fn lookup(&self, from: &str, name: &str) -> Option<Target> {
        if self.cpp_files.contains(&self.concepts[from].file) {
            if let Some(t) = self.lookup_cpp(from, name) {
                return Some(t);
            }
            // C functions called from C++.
            let head = name.split('.').next().unwrap_or(name);
            return self.globals.get(head).map(|g| Target::Concept(g.clone()));
        }
        let mut parts = name.split('.');
        let head = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        let me = &self.concepts[from];
        // self.x / cls.x in a method: a member of the class or its bases.
        if me.self_name.as_deref() == Some(head) {
            let class = me.parent.clone()?;
            let first = rest.first()?;
            let t = self.member(&class, first, 0)?;
            return Some(Target::Concept(self.walk(t, &rest[1..], 0)));
        }
        // Java: a member of an enclosing class (or of its bases), unqualified.
        // Not from a class itself: its bases resolve through the scopes
        // (`member` looks them up from the class).
        if me.file.ends_with(".java") && me.kind != Kind::Class {
            let mut cur = Some(me);
            while let Some(c) = cur {
                if c.kind == Kind::Class {
                    if let Some(m) = self.member(&c.id, head, 0) {
                        if m != from {
                            return Some(Target::Concept(self.walk(m, &rest, 0)));
                        }
                    }
                }
                cur = c.parent.as_ref().and_then(|p| self.concepts.get(p));
            }
        }
        for scope in self.scopes(from) {
            if let Some(t) = self.binding(scope, head, 0) {
                return Some(match t {
                    Target::Concept(c) => Target::Concept(self.walk(c, &rest, 0)),
                    e => e,
                });
            }
        }
        // An absolute path into the codebase (Rust's `crate::a::b`, made `krate.a.b`).
        if self.tops.contains(head) && !rest.is_empty() && me.file.ends_with(".rs") {
            return self.path(name, 0);
        }
        if let Some(g) = self.globals.get(head) {
            if me.file.ends_with(".c") || me.file.ends_with(".h") {
                return Some(Target::Concept(self.walk(g.clone(), &rest, 0)));
            }
        }
        None
    }

    /// What `name` means in `scope`: a child concept or an import.
    fn binding(&self, scope: &Concept, name: &str, depth: u32) -> Option<Target> {
        let child = format!("{}.{}", scope.id, name);
        // A JavaScript test is named by its title, which is not a name in
        // the code (`describe('run', …)` does not define `run`).
        let titled = |c: &Concept| c.test && ts::is_source(&c.file);
        if matches!(scope.kind, Kind::Module | Kind::Function | Kind::Method)
            && self.concepts.get(&child).is_some_and(|c| !titled(c))
        {
            return Some(Target::Concept(child));
        }
        for (local, path) in scope.imports.iter().rev() {
            if local == name {
                return self.path(path, depth + 1);
            }
        }
        // `from x import *`
        for (local, path) in &scope.imports {
            if local == "*" {
                if let Some(Target::Concept(m)) = self.path(path, depth + 1) {
                    let mc = &self.concepts[&m];
                    if self.concepts.contains_key(&format!("{m}.{name}"))
                        || mc.imports.iter().any(|(l, _)| l == name)
                    {
                        return self.binding(mc, name, depth + 1);
                    }
                }
            }
        }
        None
    }

    /// A dotted path: the longest module prefix, then members.
    fn path(&self, path: &str, depth: u32) -> Option<Target> {
        if depth > 8 {
            return None;
        }
        let segs: Vec<&str> = path.split('.').collect();
        for n in (1..=segs.len()).rev() {
            let prefix = segs[..n].join(".");
            if let Some(c) = self.concepts.get(&prefix) {
                if n == segs.len() {
                    return Some(Target::Concept(prefix));
                }
                if c.kind == Kind::Module {
                    let mut cur = prefix;
                    for (k, s) in segs[n..].iter().enumerate() {
                        let next = format!("{cur}.{s}");
                        if self.concepts.contains_key(&next) {
                            cur = next;
                            continue;
                        }
                        let cc = &self.concepts[&cur];
                        if cc.kind == Kind::Module {
                            if let Some(t) = self.binding(cc, s, depth + 1) {
                                return match t {
                                    Target::Concept(t) => Some(Target::Concept(self.walk(
                                        t,
                                        &segs[n + k + 1..],
                                        depth,
                                    ))),
                                    e => Some(e),
                                };
                            }
                        }
                        return Some(Target::Concept(cur));
                    }
                    return Some(Target::Concept(cur));
                }
                return Some(Target::Concept(prefix));
            }
        }
        let top = segs[0];
        if self.tops.contains(top) {
            None // inside the codebase but not found: unresolved, not a library
        } else {
            Some(Target::External(top.to_string()))
        }
    }

    /// Follows `rest` through members as far as they resolve.
    fn walk(&self, mut cur: String, rest: &[&str], depth: u32) -> String {
        for s in rest {
            match self.concepts.get(&cur).map(|c| c.kind) {
                Some(Kind::Class) => match self.member(&cur, s, depth) {
                    Some(m) => cur = m,
                    None => break,
                },
                Some(Kind::Module) => match self.binding(&self.concepts[&cur], s, depth + 1) {
                    Some(Target::Concept(m)) => cur = m,
                    _ => break,
                },
                _ => break,
            }
        }
        cur
    }

    /// A member of a class, or of its bases (depth-first, as written).
    fn member(&self, class: &str, name: &str, depth: u32) -> Option<String> {
        if depth > 8 {
            return None;
        }
        let id = format!("{class}.{name}");
        if self.concepts.contains_key(&id) {
            return Some(id);
        }
        let c = self.concepts.get(class)?;
        for b in &c.bases {
            if let Some(Target::Concept(base)) = self.lookup(class, b) {
                if base != class {
                    if let Some(m) = self.member(&base, name, depth + 1) {
                        return Some(m);
                    }
                }
            }
        }
        None
    }

    /// The innermost concept containing `line` of `file`.
    pub fn at(&self, file: &str, line: u32) -> Option<&Concept> {
        self.by_file
            .get(file)?
            .iter()
            .filter_map(|id| self.concepts.get(id))
            .filter_map(|c| {
                std::iter::once((c.start, c.end))
                    .chain(c.also.iter().copied())
                    .find(|&(s, e)| s <= line && line <= e)
                    .map(|(s, e)| (c, s, e))
            })
            .max_by_key(|&(_, s, e)| (s, std::cmp::Reverse(e)))
            .map(|(c, _, _)| c)
    }

    /// Concepts of a file, in source order.
    pub fn in_file(&self, file: &str) -> impl Iterator<Item = &Concept> {
        self.by_file
            .get(file)
            .into_iter()
            .flatten()
            .filter_map(|id| self.concepts.get(id))
    }

    /// The concepts that use `changed`, directly or through others, up to
    /// `depth` steps (`None`: no limit). A change to a member reaches the
    /// users of its class and module too, because a static scan cannot tell
    /// which methods a caller reaches through an object; subclasses use their
    /// bases, so they are reached as users.
    pub fn impact(&self, changed: &BTreeSet<String>, depth: Option<u32>) -> BTreeSet<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut frontier: Vec<String> = Vec::new();
        for id in changed {
            let mut cur = Some(id.clone());
            while let Some(c) = cur {
                if seen.insert(c.clone()) {
                    frontier.push(c.clone());
                }
                cur = self.concepts.get(&c).and_then(|x| x.parent.clone());
            }
        }
        let mut step = 0;
        while !frontier.is_empty() && depth.is_none_or(|d| step < d) {
            let mut next = Vec::new();
            for id in &frontier {
                for u in self.users.get(id).into_iter().flatten() {
                    // A reached method makes its class reached too.
                    let mut cur = Some(u.clone());
                    while let Some(c) = cur {
                        if seen.insert(c.clone()) {
                            next.push(c.clone());
                        }
                        cur = self
                            .concepts
                            .get(&c)
                            .and_then(|x| x.parent.clone())
                            .filter(|p| {
                                self.concepts
                                    .get(p)
                                    .is_some_and(|pc| pc.kind == Kind::Class)
                            });
                    }
                }
            }
            frontier = next;
            step += 1;
        }
        seen
    }

    /// Files ranked against a text (an issue): BM25 over the words of each
    /// file's concept names, signatures, docstrings and path, plus a bonus
    /// for identifiers the text names exactly. Test files are left out.
    pub fn rank_files(&self, text: &str) -> Vec<(String, f64)> {
        retrieve::rank(self, text)
    }

    /// A structure-level rendering of one file: signatures and first
    /// docstring paragraphs, no bodies.
    pub fn outline(&self, file: &str) -> String {
        let mut s = String::new();
        for c in self.in_file(file) {
            let depth =
                c.id.matches('.')
                    .count()
                    .saturating_sub(self.modules.get(file).map_or(0, |m| m.matches('.').count()));
            let pad = "    ".repeat(depth.saturating_sub(1));
            let head = match c.kind {
                Kind::Module => format!("module {}", c.id),
                _ if c.signature.is_empty() => c.id.rsplit('.').next().unwrap_or("").to_string(),
                _ => c.signature.clone(),
            };
            s.push_str(&pad);
            s.push_str(&head);
            if !c.doc.is_empty() {
                s.push_str("  # ");
                s.push_str(&c.doc);
            }
            s.push('\n');
        }
        s
    }

    /// Whether a file holds tests (by the conventions of pytest and unittest).
    pub fn is_test_file(file: &str) -> bool {
        let name = file.rsplit('/').next().unwrap_or(file);
        name.starts_with("test_")
            || name.ends_with("_test.py")
            || name.ends_with("_test.go")
            || [".test.", ".spec.", ".tests."]
                .iter()
                .any(|t| name.contains(t))
            || name == "tests.py"
            || name == "conftest.py"
            || file
                .split('/')
                .any(|d| d == "tests" || d == "test" || d == "testing" || d == "__tests__")
    }

    /// The `main` functions of C and C++ programs: a test that runs a
    /// program (a script, a test executable named by its build) reaches
    /// what they reach.
    pub fn mains(&self) -> Vec<String> {
        self.concepts
            .values()
            .filter(|c| {
                c.kind == Kind::Function
                    && c.id.rsplit('.').next() == Some("main")
                    && (c.file.ends_with(".c") || self.cpp_files.contains(&c.file))
            })
            .map(|c| c.id.clone())
            .collect()
    }

    /// Whether a concept is a test: a `test…` function or method in a test file.
    pub fn is_test(&self, id: &str) -> bool {
        self.concepts.get(id).is_some_and(|c| {
            c.test
                || matches!(c.kind, Kind::Function | Kind::Method)
                    && c.id
                        .rsplit('.')
                        .next()
                        .is_some_and(|n| n.starts_with("test"))
                    && Graph::is_test_file(&c.file)
        })
    }

    /// The graph as canonical JSON (sorted keys, one concept per line).
    pub fn to_json(&self) -> String {
        let mut s = String::from("{\"concepts\": [\n");
        let n = self.concepts.len();
        for (i, c) in self.concepts.values().enumerate() {
            s.push_str(&serde_json::to_string(c).unwrap_or_default());
            s.push_str(if i + 1 < n { ",\n" } else { "\n" });
        }
        s.push_str("]}\n");
        s
    }
}

enum Target {
    Concept(String),
    External(String),
}

/// Fortran text in a file named like a C header: its first line that is not
/// blank or a preprocessor line is a `!` comment, or it has an `interface`
/// line. C and C++ never start a line with `!`.
fn fortran(src: &str) -> bool {
    let mut lines = src
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines.next().is_some_and(|l| l.starts_with('!'))
        || src
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case("interface"))
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    collect_with(root, dir, out, &|n| n.ends_with(".py"))
}

/// Resolves TypeScript and JavaScript import specifiers to module ids, as
/// Node and bundlers do: a relative path (`./util`, `../x.js` for `x.ts`),
/// a file or a directory's `index`; a workspace package by the name in its
/// `package.json` (`@scope/pkg/sub`), under the package or its `src/`.
fn ts_resolver(sources: &[(String, String)]) -> impl Fn(&str, &str) -> Option<String> {
    let stems: BTreeMap<String, String> = sources
        .iter()
        .filter(|(p, _)| ts::is_source(p))
        .map(|(p, _)| (ts::stem(p).to_string(), ts::module_name(p)))
        .collect();
    let mut packages: Vec<(String, String)> = sources
        .iter()
        .filter(|(p, _)| p == "package.json" || p.ends_with("/package.json"))
        .filter_map(|(p, s)| {
            let v: serde_json::Value = serde_json::from_str(s).ok()?;
            let name = v.get("name")?.as_str()?.to_string();
            let dir = p
                .strip_suffix("package.json")
                .unwrap_or("")
                .trim_end_matches('/');
            Some((name, dir.to_string()))
        })
        .collect();
    packages.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    move |from: &str, spec: &str| {
        let find = |base: &str| -> Option<String> {
            let base = ts::stem(base);
            [base.to_string(), format!("{base}/index")]
                .iter()
                .find_map(|c| stems.get(c.trim_start_matches('/')).cloned())
        };
        if spec.starts_with('.') {
            let mut parts: Vec<&str> = from.split('/').collect();
            parts.pop();
            for seg in spec.split('/') {
                match seg {
                    "." | "" => {}
                    ".." => {
                        parts.pop();
                    }
                    s => parts.push(s),
                }
            }
            return find(&parts.join("/"));
        }
        // A path from the root (`baseUrl: "."` in `tsconfig.json`).
        if let Some(m) = find(spec) {
            return Some(m);
        }
        let (name, dir) = packages
            .iter()
            .find(|(n, _)| spec == n || spec.starts_with(&format!("{n}/")))?;
        let rest = spec[name.len()..].trim_start_matches('/');
        let join = |a: &str, b: &str| {
            [a, b]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join("/")
        };
        find(&join(dir, rest)).or_else(|| find(&join(&join(dir, "src"), rest)))
    }
}

fn collect_with(
    root: &Path,
    dir: &Path,
    out: &mut Vec<String>,
    keep: &dyn Fn(&str) -> bool,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ft = entry.file_type()?;
        if ft.is_dir() {
            let at_root = dir == root;
            if !SKIP.contains(&name.as_str())
                && !(at_root && SKIP_AT_ROOT.contains(&name.as_str()))
                && !name.starts_with('.')
                // A CMake build tree (sources it fetched, generated files).
                && !path.join("CMakeCache.txt").exists()
            {
                collect_with(root, &path, out, keep)?;
            }
        } else if ft.is_file() && keep(&name) {
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    Ok(())
}

/// The dotted module name of a file and the package its relative imports
/// start from: directories count while they hold an `__init__.py`; a file
/// outside any package is named by its path below the first directory
/// without one.
fn module_name(rel: &str, paths: &BTreeSet<&str>, root: &Path) -> (String, String) {
    let parts: Vec<&str> = rel.trim_end_matches(".py").split('/').collect();
    let dirs = &parts[..parts.len() - 1];
    let has_init = |n: usize| {
        let p = format!("{}/__init__.py", dirs[..n].join("/"));
        paths.contains(p.as_str()) || root.join(&p).is_file()
    };
    let mut first = dirs.len();
    while first > 0 && has_init(first) {
        first -= 1;
    }
    let mut segs: Vec<&str> = parts[first..].to_vec();
    let is_init = segs.last() == Some(&"__init__");
    if is_init {
        segs.pop();
    }
    let module = segs.join(".");
    let package = if is_init {
        module.clone()
    } else {
        segs[..segs.len().saturating_sub(1)].join(".")
    };
    (module, package)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> Graph {
        let files = [
            ("pkg/__init__.py", "from .core import Engine\n"),
            (
                "pkg/core.py",
                "import numpy as np\n\nclass Base:\n    def run(self):\n        return self.step()\n    def step(self):\n        return np.zeros(3)\n\nclass Engine(Base):\n    def step(self):\n        return helper()\n\ndef helper():\n    return 1\n",
            ),
            (
                "pkg/api.py",
                "from pkg import Engine\n\ndef go():\n    return Engine().run()\n",
            ),
            (
                "tests/test_api.py",
                "from pkg.api import go\n\ndef test_go():\n    assert go() == 1\n\ndef test_other():\n    assert True\n",
            ),
        ];
        let sources: Vec<(String, String)> = files
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        Graph::from_python_sources(Path::new("/nonexistent"), &sources)
    }

    #[test]
    fn names_resolve_through_packages_reexports_and_bases() {
        let g = graph();
        assert_eq!(g.modules["tests/test_api.py"], "test_api");
        assert_eq!(g.modules["pkg/__init__.py"], "pkg");
        let deps = |id: &str| g.concepts[id].depends.iter().cloned().collect::<Vec<_>>();
        assert_eq!(deps("pkg.api.go"), ["pkg.core.Engine"]);
        assert_eq!(deps("pkg.core.Base.run"), ["pkg.core.Base.step"]);
        assert_eq!(deps("pkg.core.Base.step"), ["<numpy>"]);
        assert_eq!(deps("pkg.core.Engine"), ["pkg.core.Base"]);
        assert_eq!(deps("pkg.core.Engine.step"), ["pkg.core.helper"]);
        assert_eq!(deps("test_api.test_go"), ["pkg.api.go"]);
        assert_eq!(g.concepts["<numpy>"].kind, Kind::External);
    }

    #[test]
    fn impact_reaches_the_tests_that_use_a_change() {
        let g = graph();
        assert_eq!(
            g.at("pkg/core.py", 14).map(|c| c.id.as_str()),
            Some("pkg.core.helper")
        );
        let changed: BTreeSet<String> = ["pkg.core.helper".to_string()].into();
        let all = g.impact(&changed, None);
        let tests: Vec<&String> = all.iter().filter(|id| g.is_test(id)).collect();
        assert_eq!(tests, ["test_api.test_go"]);
        let near = g.impact(&changed, Some(1));
        assert!(near.contains("pkg.core.Engine.step") && !near.contains("test_api.test_go"));
    }

    #[test]
    fn tests_depend_on_the_fixtures_they_request() {
        let files = [
            ("app.py", "def make():\n    return 1\n"),
            (
                "tests/conftest.py",
                "import pytest\nfrom app import make\n\n@pytest.fixture\ndef thing():\n    return make()\n",
            ),
            (
                "tests/test_x.py",
                "def test_uses(thing):\n    assert thing\n",
            ),
        ];
        let sources: Vec<(String, String)> = files
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let g = Graph::from_python_sources(Path::new("/nonexistent"), &sources);
        assert!(
            g.concepts["test_x.test_uses"]
                .depends
                .contains("conftest.thing")
        );
        let all = g.impact(&["app.make".to_string()].into(), None);
        assert!(all.contains("test_x.test_uses"));
    }

    #[test]
    fn the_lift_is_deterministic() {
        assert_eq!(graph().to_json(), graph().to_json());
        assert!(
            graph()
                .outline("pkg/core.py")
                .starts_with("module pkg.core\nclass Base\n    def run(self)\n")
        );
    }

    #[test]
    fn rust_crates_paths_and_binary_tests() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src("Cargo.toml", "[package]\nname = \"fd-find\"\n"),
                src(
                    "src/main.rs",
                    "mod walk;\nfn main() { run(); }\nfn run() { crate::walk::scan(); }\n",
                ),
                src(
                    "src/walk/mod.rs",
                    "pub fn scan() { helper() }\nfn helper() {}\n",
                ),
                src(
                    "tests/cli.rs",
                    "mod utils;\n#[test]\nfn finds() { utils::check(); }\n",
                ),
                src("tests/utils.rs", "pub fn check() {}\n"),
            ],
        );
        assert_eq!(g.modules["src/walk/mod.rs"], "fd_find.walk");
        assert_eq!(g.modules["tests/cli.rs"], "fd_find_tests.cli");
        assert!(
            g.concepts["fd_find.run"]
                .depends
                .contains("fd_find.walk.scan")
        );
        // A crate with no library: its integration tests run the binary.
        let hit = g.impact(&BTreeSet::from(["fd_find.walk.helper".to_string()]), None);
        assert!(hit.contains("fd_find_tests.cli.finds"), "{hit:?}");
        assert!(g.is_test("fd_find_tests.cli.finds"));
        assert!(
            g.concepts["fd_find_tests.cli.finds"]
                .depends
                .contains("fd_find_tests.utils.check")
        );
    }

    #[test]
    fn c_names_resolve_globally_to_definitions() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src("src/jv.h", "int jv_equal(int a, int b);\n"),
                src(
                    "src/jv.c",
                    "#include \"jv.h\"\nint jv_equal(int a, int b) { return a == b; }\n",
                ),
                src("src/main.c", "int main(void) { return jv_equal(1, 2); }\n"),
            ],
        );
        assert!(
            g.concepts["src.main.main"]
                .depends
                .contains("src.jv.jv_equal")
        );
    }

    #[test]
    fn rust_binary_targets_and_macro_tests() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src(
                    "Cargo.toml",
                    "[package]\nname = \"ripgrep\"\n\n[[bin]]\nname = \"rg\"\npath = \"crates/core/main.rs\"\n",
                ),
                src(
                    "crates/core/main.rs",
                    "mod flags;\nfn main() { crate::flags::parse(); }\n",
                ),
                src("crates/core/flags/mod.rs", "pub fn parse() {}\n"),
                src(
                    "tests/regression.rs",
                    "rgtest!(r1159, |dir, cmd| { cmd.arg(\"x\"); });\n",
                ),
            ],
        );
        assert_eq!(g.modules["crates/core/flags/mod.rs"], "ripgrep.flags");
        assert!(g.is_test("ripgrep_tests.regression.r1159"));
        let hit = g.impact(&BTreeSet::from(["ripgrep.flags.parse".to_string()]), None);
        assert!(hit.contains("ripgrep_tests.regression.r1159"), "{hit:?}");
    }

    #[test]
    fn cpp_declarations_meet_definitions() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src(
                    "include/p.h",
                    "namespace p {\nclass Parser {\n public:\n  int parse();\n private:\n  int next();\n};\n}\n",
                ),
                src(
                    "src/p.cc",
                    "#include \"p.h\"\nnamespace p {\nint Parser::next() { return 1; }\nint Parser::parse() { return next(); }\n}\n",
                ),
                src(
                    "test/p_test.cc",
                    "TEST(ParserTest, Parses) {\n  p::Parser x;\n  EXPECT_EQ(x.parse(), 1);\n}\n",
                ),
            ],
        );
        assert_eq!(g.modules["include/p.h"], "include.p_h");
        assert!(
            g.concepts["src.p.p.Parser.parse"]
                .depends
                .contains("src.p.p.Parser.next")
        );
        let hit = g.impact(&BTreeSet::from(["src.p.p.Parser.next".to_string()]), None);
        assert!(hit.contains("include.p_h.p.Parser.parse"), "{hit:?}");
        assert!(hit.contains("test.p_test.ParserTest.Parses"), "{hit:?}");
        assert!(g.is_test("test.p_test.ParserTest.Parses"));
    }

    #[test]
    fn the_check_reports_missing_imports_and_undefined_declarations() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src("pkg/__init__.py", ""),
                src(
                    "pkg/a.py",
                    "FILES, ATTRS = 0, 1\ntry:\n    import fast\n    SPEED = 2\nexcept ImportError:\n    SPEED = 1\ndef f():\n    global LATE\n    LATE = 3\n",
                ),
                src(
                    "pkg/b.py",
                    "from pkg.a import FILES, ATTRS, SPEED, LATE, f, gone\nfrom pkg.dyn import anything\n",
                ),
                src("pkg/dyn.py", "globals().update({'anything': 1})\n"),
                src(
                    "lib/m.h",
                    "#define DECL(U, l) l\nint used(int x);\nint dead(void);\nvoid DECL(F, f);\nint here(int);\n",
                ),
                src(
                    "lib/m.c",
                    "#include \"m.h\"\nint here(int x) { return used(x); }\n",
                ),
                src(
                    "cc/n.hpp",
                    "#define NS_BEGIN(n) namespace n {\nNS_BEGIN(app)\nstruct Grid {\n  void set(int v);\n  void drop();\n  template <class T> static std::true_type probe(decltype(T::x) *);\n};\nNS_END(app)\n",
                ),
                src(
                    "cc/n.cpp",
                    "#include \"n.hpp\"\nvoid Grid::Grid::set(int v) {}\n",
                ),
            ],
        );
        let problems = g.problems(None);
        let found: Vec<(&str, &str)> = problems
            .iter()
            .map(|p| (p.rule, p.id.rsplit('.').next().unwrap_or("")))
            .collect();
        let messages: Vec<&str> = problems.iter().map(|p| p.message.as_str()).collect();
        assert_eq!(
            found,
            vec![
                ("C.Undefined", "drop"),
                ("C.Undefined", "used"),
                ("C.Undefined", "dead"),
                ("C.Import", "b"),
            ],
            "{messages:#?}"
        );
        assert!(messages[3].contains("has no gone"), "{messages:#?}");
        assert!(messages[1].contains("1 concept uses it"), "{messages:#?}");
    }

    #[test]
    fn java_go_and_typescript_names_resolve_across_files() {
        let src = |p: &str, s: &str| (p.to_string(), s.to_string());
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[
                src(
                    "src/main/java/org/acme/Strings.java",
                    "package org.acme;\nimport org.acme.core.Core;\npublic class Strings {\n  public static String join(String a) { return Core.concat(a); }\n  String twice(String a) { return join(a) + this.join(a); }\n}\n",
                ),
                src(
                    "src/main/java/org/acme/core/Core.java",
                    "package org.acme.core;\npublic class Core {\n  public static String concat(String a) { return a; }\n}\n",
                ),
                src(
                    "src/test/java/org/acme/StringsTest.java",
                    "package org.acme;\nclass StringsTest {\n  @Test\n  void joins() { Strings.join(\"a\"); }\n}\n",
                ),
                src("packages/core/package.json", "{\"name\": \"@acme/core\"}"),
                src(
                    "packages/core/src/sum.ts",
                    "export function sum(a: number[]) { return 0; }\n",
                ),
                src(
                    "packages/core/src/index.ts",
                    "import { sum } from './sum.js';\nexport const total = (a: number[]) => sum(a);\n",
                ),
                src(
                    "packages/app/main.ts",
                    "import { total } from '@acme/core';\nexport function run() { return total([1]); }\n",
                ),
                src(
                    "packages/app/main.test.ts",
                    "import { run } from './main';\ndescribe('run', () => {\n  it('adds', () => { run(); });\n});\n",
                ),
                src("go.mod", "module example.com/tool\n\ngo 1.22\n"),
                src(
                    "walk/walk.go",
                    "package walk\n\nfunc Walk() int { return depth() }\n",
                ),
                src(
                    "walk/depth.go",
                    "package walk\n\nfunc depth() int { return 1 }\n",
                ),
                src(
                    "cmd/main.go",
                    "package main\n\nimport \"example.com/tool/walk\"\n\nfunc main() { walk.Walk() }\n",
                ),
                src(
                    "walk/walk_test.go",
                    "package walk\n\nimport \"testing\"\n\nfunc TestWalk(t *testing.T) { Walk() }\n",
                ),
            ],
        );
        let deps = |id: &str| g.concepts[id].depends.clone();
        assert!(deps("packages.core.src.index.total").contains("packages.core.src.sum.sum"));
        assert!(deps("packages.app.main.run").contains("packages.core.src.index.total"));
        let hit = g.impact(
            &BTreeSet::from(["packages.core.src.sum.sum".to_string()]),
            None,
        );
        assert!(hit.contains("packages.app.main_test.run.adds"), "{hit:?}");
        assert!(g.is_test("packages.app.main_test.run.adds"));
        assert!(deps("org.acme.Strings.join").contains("org.acme.core.Core.concat"));
        assert!(deps("org.acme.Strings.twice").contains("org.acme.Strings.join"));
        assert!(deps("tool.walk.Walk").contains("tool.walk.depth"));
        assert!(deps("tool.cmd.main").contains("tool.walk.Walk"));
        let hit = g.impact(&BTreeSet::from(["tool.walk.depth".to_string()]), None);
        assert!(hit.contains("tool.walk.TestWalk"), "{hit:?}");
        assert!(g.is_test("tool.walk.TestWalk"));
        let hit = g.impact(
            &BTreeSet::from(["org.acme.core.Core.concat".to_string()]),
            None,
        );
        assert!(hit.contains("org.acme.StringsTest.joins"), "{hit:?}");
    }

    #[test]
    fn java_bases_in_a_cycle_terminate() {
        let g = Graph::from_sources(
            Path::new("/nonexistent"),
            &[(
                "A.java".to_string(),
                "package p;\nclass A extends B { void f() { g(); } }\nclass B extends A { }\n"
                    .to_string(),
            )],
        );
        assert!(g.concepts.contains_key("p.A.f"));
    }
}
