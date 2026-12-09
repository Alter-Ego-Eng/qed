//! Problems the structure level shows in a codebase, each a fact about the
//! code as read (`qed lift DIR --check`):
//!
//! - `C.Import`: an import of one of the codebase's own modules names
//!   nothing there (a module, class, function or value): the import fails,
//!   or the name is made at build or run time.
//! - `C.Undefined`: a function declared in a header (C, C++) is defined
//!   nowhere in the codebase: a call links only if a library or a generated
//!   file provides it.
//!
//! Only what the reading establishes is reported: an import into a class or
//! a function, a module that binds names dynamically (`__getattr__`), a
//! declaration that may be defined elsewhere (`= 0`, `= default`, a macro)
//! are left alone.

use crate::{Concept, Graph, Kind, cpp};

/// One problem, at the place it is written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub file: String,
    pub line: u32,
    pub rule: &'static str,
    /// The concept it concerns.
    pub id: String,
    pub message: String,
    pub hint: String,
    /// Words on the line itself, to find it from `line` on (an import inside
    /// a scope that starts at `line`).
    pub find: Option<String>,
}

impl Graph {
    /// Every problem, by file and line. `root`, when given, is where the
    /// files are: a name that is a file or directory there was not read,
    /// not missing.
    pub fn problems(&self, root: Option<&std::path::Path>) -> Vec<Problem> {
        let mut out = Vec::new();
        let macros: std::collections::BTreeSet<&str> = self
            .concepts
            .values()
            .filter(|c| c.signature.starts_with("#define "))
            .filter_map(|c| c.id.rsplit('.').next())
            .collect();
        // Names passed to macro calls in C and C++ files.
        let made: std::collections::BTreeSet<&str> = self
            .concepts
            .values()
            .filter(|c| c.kind == Kind::Module && !c.file.ends_with(".py"))
            .flat_map(|c| c.binds.iter().map(String::as_str))
            .collect();
        for c in self.concepts.values() {
            if c.file.ends_with(".py") {
                self.imports(c, root, &mut out);
            }
            if c.kind == Kind::Function || c.kind == Kind::Method {
                self.undefined(c, &macros, &made, &mut out);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// `C.Import`: `from pkg.mod import name` or `import pkg.mod`, where
    /// `pkg` is the codebase's own and the path stops resolving at a module.
    fn imports(&self, c: &Concept, root: Option<&std::path::Path>, out: &mut Vec<Problem>) {
        if !matches!(c.kind, Kind::Module | Kind::Function | Kind::Method) {
            return;
        }
        for (local, path) in &c.imports {
            if local == "*" || !self.tops.contains(path.split('.').next().unwrap_or("")) {
                continue;
            }
            let Some((module, missing)) = self.missing(path, root) else {
                continue;
            };
            out.push(Problem {
                file: c.file.clone(),
                line: c.start,
                find: Some(missing.clone()),
                rule: "C.Import",
                id: c.id.clone(),
                message: format!(
                    "{} imports {path}, but the module {module} has no {missing} in the codebase",
                    c.id
                ),
                hint: format!(
                    "fix the name, add {missing} to {module}, or, if it is generated at build time, keep it and note where it comes from"
                ),
            });
        }
    }

    /// The module where a path stops resolving, and the name missing there.
    fn missing(&self, path: &str, root: Option<&std::path::Path>) -> Option<(String, String)> {
        let segs: Vec<&str> = path.split('.').collect();
        let n = (1..=segs.len())
            .rev()
            .find(|n| self.concepts.contains_key(&segs[..*n].join(".")))?;
        if n == segs.len() {
            return None;
        }
        let prefix = segs[..n].join(".");
        let m = &self.concepts[&prefix];
        // Only a module's names are known: a class's members may come from
        // its bases or be made at run time.
        if m.kind != Kind::Module || !m.file.ends_with(".py") {
            return None;
        }
        let name = segs[n];
        // A module attribute every module has, a name made at run time, or a
        // module or package on disk that was not read (skipped directories).
        let dir = m
            .file
            .trim_end_matches("__init__.py")
            .trim_end_matches(".py");
        let on_disk = root.is_some_and(|r| {
            r.join(format!("{dir}/{name}")).exists() || r.join(format!("{dir}/{name}.py")).exists()
        });
        let dynamic = name.starts_with("__")
            || m.dynamic
            || m.binds.contains(name)
            || self.concepts.contains_key(&format!("{prefix}.__getattr__"))
            || m.imports.iter().any(|(l, _)| l == "*" || l == name);
        if dynamic || on_disk || self.binding(m, name, 0).is_some() {
            return None;
        }
        Some((prefix, name.to_string()))
    }

    /// `C.Undefined`: a declaration (`…;`) in a header with no definition of
    /// the same name in the codebase.
    fn undefined(
        &self,
        c: &Concept,
        macros: &std::collections::BTreeSet<&str>,
        made: &std::collections::BTreeSet<&str>,
        out: &mut Vec<Problem>,
    ) {
        let sig = c.signature.trim_end();
        if !sig.ends_with(';') || !cpp::is_header(&c.file) {
            return;
        }
        let squeezed: String = sig.chars().filter(|ch| !ch.is_whitespace()).collect();
        if ["=0;", "=default;", "=delete;"]
            .iter()
            .any(|e| squeezed.ends_with(e))
        {
            return;
        }
        let name = c.id.rsplit('.').next().unwrap_or("");
        // A prototype names a type before the function (`int f(void);`); a
        // line that starts with the name is a macro call (`DECLARE(f, …);`),
        // unless it is a member (a constructor).
        let head = sig.split('(').next().unwrap_or("").trim();
        if c.kind == Kind::Function && !head.contains([' ', '*', '&', ':']) {
            return;
        }
        // A name made by a macro (`void DECLARE_F(F, f, …);`, or passed to
        // a macro call that defines it), or a probe used only inside
        // `decltype` or `sizeof` (SFINAE), which is never defined.
        let probe = sig.contains("(...)")
            || sig.contains("true_type")
            || sig.contains("false_type")
            || sig.contains("decltype(");
        if macros.contains(name) || made.contains(name) || probe {
            return;
        }
        let defined = |id: &String| {
            self.concepts
                .get(id)
                .is_some_and(|d| d.id != c.id && !d.signature.trim_end().ends_with(';'))
        };
        let is_defined = if self.cpp_files.contains(&c.file) {
            let module = self.modules.get(&c.file).map_or("", String::as_str);
            let key =
                c.id.strip_prefix(module)
                    .and_then(|k| k.strip_prefix('.'))
                    .unwrap_or("");
            self.cpp_keys.get(key).is_some_and(|ids| ids.iter().any(defined))
                // `extern "C"`: a C definition, or one at the top of a C++ file.
                || self.globals.get(name).is_some_and(defined)
                || self.cpp_tails.get(name).is_some_and(|keys| {
                    keys.iter()
                        .filter(|k| k.as_str() == name)
                        .any(|k| self.cpp_keys[k].iter().any(defined))
                })
        } else {
            // A C header in a codebase that also has C++: its definition
            // may be in a C++ file.
            self.globals.get(name).is_some_and(defined)
                || self
                    .cpp_keys
                    .get(name)
                    .is_some_and(|ids| ids.iter().any(defined))
        };
        if is_defined {
            return;
        }
        let users = self.users.get(&c.id).map_or(0, |u| {
            u.iter()
                .filter(|u| {
                    self.concepts
                        .get(*u)
                        .is_some_and(|x| x.file != c.file || x.id != c.id)
                })
                .count()
        });
        let used = match users {
            0 => "nothing in the codebase uses it".to_string(),
            1 => "1 concept uses it".to_string(),
            n => format!("{n} concepts use it"),
        };
        out.push(Problem {
            file: c.file.clone(),
            line: c.start,
            find: None,
            rule: "C.Undefined",
            id: c.id.clone(),
            message: format!(
                "{name} is declared here but defined nowhere in the C and C++ code read; {used}"
            ),
            hint: if users == 0 {
                "remove the declaration, or define it".to_string()
            } else {
                "define it, or name the library or generated file that does".to_string()
            },
        });
    }
}
