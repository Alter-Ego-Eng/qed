//! Resolving names: scopes, bindings, paths, members and test fixtures.

use super::*;

impl Graph {
    pub(super) fn resolve(&mut self) {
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
    pub(super) fn fixtures(&self) -> BTreeMap<String, Vec<String>> {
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
    pub(super) fn fixture(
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
    pub(super) fn scopes(&self, id: &str) -> Vec<&Concept> {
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

    pub(super) fn lookup(&self, from: &str, name: &str) -> Option<Target> {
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
    pub(super) fn binding(&self, scope: &Concept, name: &str, depth: u32) -> Option<Target> {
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
    pub(super) fn path(&self, path: &str, depth: u32) -> Option<Target> {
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
    pub(super) fn walk(&self, mut cur: String, rest: &[&str], depth: u32) -> String {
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
    pub(super) fn member(&self, class: &str, name: &str, depth: u32) -> Option<String> {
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
}
