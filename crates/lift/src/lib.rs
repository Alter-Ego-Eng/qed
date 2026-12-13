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

mod sources;
use sources::*;

mod cpp_links;

mod lookup;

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
