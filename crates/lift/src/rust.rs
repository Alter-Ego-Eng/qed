//! Rust: a syntax scan of items and the paths their bodies use.
//!
//! Modules (files and inline `mod`), functions, structs, enums, unions,
//! traits, type aliases, constants, statics and `macro_rules!`; methods of
//! `impl` and trait blocks under their type; `use` declarations as imports
//! (`crate::`, `self::`, `super::` made absolute); `#[test]` functions
//! marked as tests. Paths in bodies (`a::b::c`, `Self::x`, `self.f`) become
//! dotted names that the graph resolves like Python's.

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

const ITEM_KEYWORDS: [&str; 30] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "static", "struct", "true", "while",
];

/// A Rust package: its directory, its name (dashes made underscores), and
/// its targets.
#[derive(Debug, Clone)]
pub struct Crate {
    pub dir: String,
    pub name: String,
    /// The library's root file (repository-relative), if there is one.
    pub lib: Option<String>,
    /// Each binary's name and root file (repository-relative).
    pub bins: Vec<(String, String)>,
}

/// Rust packages: one per `Cargo.toml` with a `[package]`. Targets are read
/// from `[lib]` and `[[bin]]` (`path`), and found where Cargo looks:
/// `src/lib.rs`, `src/main.rs`, `src/bin/x.rs`, `src/bin/x/main.rs`.
pub fn crates(sources: &[(String, String)]) -> Vec<Crate> {
    let files: std::collections::BTreeSet<&str> = sources.iter().map(|(p, _)| p.as_str()).collect();
    let mut out = Vec::new();
    for (rel, text) in sources {
        let Some(dir) = rel.strip_suffix("Cargo.toml") else {
            continue;
        };
        let dir = dir.trim_end_matches('/').to_string();
        let at = |f: &str| {
            if dir.is_empty() {
                f.to_string()
            } else {
                format!("{dir}/{f}")
            }
        };
        let mut section = String::new();
        let (mut name, mut lib_path) = (None, None);
        let mut bins: Vec<(Option<String>, Option<String>)> = Vec::new();
        for l in text.lines() {
            let l = l.trim();
            if l.starts_with('[') {
                section = l.to_string();
                if section == "[[bin]]" {
                    bins.push((None, None));
                }
                continue;
            }
            let Some((k, v)) = l.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim().trim_matches('"').to_string());
            match (section.as_str(), k) {
                ("[package]", "name") if name.is_none() => name = Some(v.replace('-', "_")),
                ("[lib]", "path") => lib_path = Some(at(&v)),
                ("[[bin]]", "name") => {
                    if let Some(b) = bins.last_mut() {
                        b.0 = Some(v);
                    }
                }
                ("[[bin]]", "path") => {
                    if let Some(b) = bins.last_mut() {
                        b.1 = Some(at(&v));
                    }
                }
                _ => {}
            }
        }
        let Some(name) = name else { continue };
        let lib = lib_path.or_else(|| {
            files
                .contains(at("src/lib.rs").as_str())
                .then(|| at("src/lib.rs"))
        });
        let mut found: Vec<(String, String)> = Vec::new();
        for (n, p) in bins {
            let p = p.or_else(|| n.as_ref().map(|n| at(&format!("src/bin/{n}.rs"))));
            if let Some(p) = p.filter(|p| files.contains(p.as_str())) {
                found.push((n.unwrap_or_else(|| name.clone()), p));
            }
        }
        if files.contains(at("src/main.rs").as_str())
            && !found.iter().any(|(_, p)| *p == at("src/main.rs"))
        {
            found.push((name.clone(), at("src/main.rs")));
        }
        let bin_dir = at("src/bin/");
        for f in files.range(bin_dir.as_str()..) {
            let Some(rest) = f.strip_prefix(bin_dir.as_str()) else {
                break;
            };
            let bin = match rest.split_once('/') {
                None => rest.strip_suffix(".rs"),
                Some((b, "main.rs")) => Some(b),
                _ => None,
            };
            if let Some(b) = bin {
                if !found.iter().any(|(_, p)| p == f) {
                    found.push((b.to_string(), f.to_string()));
                }
            }
        }
        found.sort();
        out.push(Crate {
            dir,
            name,
            lib,
            bins: found,
        });
    }
    // The deepest package directory first, so a file belongs to its own.
    out.sort_by_key(|c| std::cmp::Reverse(c.dir.len()));
    out
}

/// The module id of a Rust file and the module `crate::` refers to in it:
/// `src/lib.rs` and `src/main.rs` are the crate; `src/a/b.rs` and
/// `src/a/b/mod.rs` are `crate.a.b`; `src/bin/x.rs`, `tests/x.rs`,
/// `benches/x.rs` and `examples/x.rs` are crates of their own
/// (`crate_tests.x`). A target with its root elsewhere (`[[bin]] path =
/// "crates/core/main.rs"`) names the files of its directory.
pub fn module_name(rel: &str, crates: &[Crate]) -> (String, String) {
    let Some(krate) = crates
        .iter()
        .find(|c| c.dir.is_empty() || rel.starts_with(&format!("{}/", c.dir)))
    else {
        return path_module(
            "crate",
            &rel.trim_end_matches(".rs").split('/').collect::<Vec<_>>(),
        );
    };
    let name = &krate.name;
    // Targets whose root is outside `src/`: the deepest directory first.
    let mut roots: Vec<(String, String)> = Vec::new();
    let std_dir = |p: &str| {
        let inner = if krate.dir.is_empty() {
            p
        } else {
            &p[krate.dir.len() + 1..]
        };
        inner.starts_with("src/")
    };
    if let Some(l) = krate.lib.as_ref().filter(|l| !std_dir(l)) {
        roots.push((l.clone(), name.clone()));
    }
    for (b, p) in &krate.bins {
        if !std_dir(p) {
            let m = if krate.lib.is_some() {
                format!("{name}_bin.{b}")
            } else {
                name.clone()
            };
            roots.push((p.clone(), m));
        }
    }
    roots.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    for (p, m) in &roots {
        let d = p.rsplit_once('/').map_or("", |(d, _)| d);
        if let Some(inner) =
            rel.strip_prefix(&format!("{d}/"))
                .or(if d.is_empty() { Some(rel) } else { None })
        {
            let segs: Vec<&str> = inner.trim_end_matches(".rs").split('/').collect();
            let module = path_module(m, &segs).0;
            return (module, m.clone());
        }
    }
    let inner = if krate.dir.is_empty() {
        rel
    } else {
        &rel[krate.dir.len() + 1..]
    };
    let segs: Vec<&str> = inner.trim_end_matches(".rs").split('/').collect();
    match segs.first().copied() {
        Some("src") if segs.get(1) == Some(&"bin") => {
            let (m, _) = path_module(&format!("{name}_bin"), &segs[2..]);
            let root = m.split('.').take(2).collect::<Vec<_>>().join(".");
            (m, root)
        }
        Some("src") => path_module(name, &segs[1..]),
        Some(kind @ ("tests" | "benches" | "examples")) => {
            let (m, _) = path_module(&format!("{name}_{kind}"), &segs[1..]);
            let root = m.split('.').take(2).collect::<Vec<_>>().join(".");
            (m, root)
        }
        _ => path_module(name, &segs),
    }
}

/// `head` followed by the path's segments, a final `mod`, `main` or `lib`
/// left out; the root is `head`.
fn path_module(head: &str, segs: &[&str]) -> (String, String) {
    let mut v: Vec<&str> = vec![head];
    v.extend(segs);
    if v.len() > 1 && matches!(v.last(), Some(&("mod" | "main" | "lib"))) {
        v.pop();
    }
    (v.join("."), head.to_string())
}

/// Scans one file. `module` is its module id (`crate.a.b`), `crate_root`
/// the module `crate::` paths start from.
pub fn scan(src: &str, module: &str, crate_root: &str, file: &str) -> Vec<Concept> {
    let toks = tokens(src, true);
    let total = src.lines().count().max(1) as u32;
    let mut out = vec![Concept::new(module, Kind::Module, file, 1, total)];
    let mut s = Scanner {
        toks: &toks,
        out: &mut out,
        file,
        crate_name: crate_root,
        public: false,
    };
    s.items(0, toks.len(), 0, None);
    for c in out.iter_mut() {
        c.uses.sort();
        c.uses.dedup();
    }
    out
}

struct Scanner<'a> {
    toks: &'a [Tok],
    out: &'a mut Vec<Concept>,
    file: &'a str,
    crate_name: &'a str,
    /// The item being read is `pub`.
    public: bool,
}

impl Scanner<'_> {
    fn name_at(&self, k: usize) -> Option<&str> {
        self.toks.get(k).and_then(name)
    }

    fn line(&self, k: usize) -> u32 {
        self.toks.get(k).map_or(0, |t| t.line)
    }

    /// Items between `from` and `to`, owned by concept `owner`; `impl_type`:
    /// inside an `impl` or `trait` block, the type's concept.
    fn items(&mut self, from: usize, to: usize, owner: usize, impl_type: Option<usize>) {
        let mut k = from;
        let mut attrs_start: Option<usize> = None;
        let mut is_test = false;
        let mut doc: Option<String> = None;
        while k < to {
            match &self.toks[k].t {
                T::Doc(d) => {
                    doc = Some(d.clone());
                    k += 1;
                    continue;
                }
                T::InnerDoc(d) => {
                    if self.out[owner].doc.is_empty() {
                        self.out[owner].doc = first_paragraph(d);
                    }
                    k += 1;
                    continue;
                }
                _ => {}
            }
            // Attributes: #[...] and #![...]
            if is_op(self.toks.get(k), '#') {
                let mut j = k + 1;
                if is_op(self.toks.get(j), '!') {
                    j += 1;
                }
                if is_op(self.toks.get(j), '[') {
                    let end = close(self.toks, j);
                    let words: Vec<&str> = self.toks[j..end].iter().filter_map(name).collect();
                    if words.contains(&"test") && !words.contains(&"cfg") {
                        is_test = true;
                    }
                    attrs_start.get_or_insert(k);
                    k = end + 1;
                    continue;
                }
            }
            let start = attrs_start.take().unwrap_or(k);
            let test = std::mem::take(&mut is_test);
            // Visibility and qualifiers.
            let mut j = k;
            self.public = impl_type.is_some_and(|t| self.out[t].signature.starts_with("trait"));
            loop {
                match self.name_at(j) {
                    Some("pub") => {
                        self.public = true;
                        j += 1;
                        if is_op(self.toks.get(j), '(') {
                            j = close(self.toks, j) + 1;
                        }
                    }
                    Some("async" | "unsafe" | "const" | "extern" | "default") if !matches!(self.name_at(j + 1), Some(n) if n != "fn" && n != "unsafe" && n != "async" && n != "extern" && n != "impl" && n != "trait") =>
                    {
                        j += 1;
                    }
                    _ if matches!(self.toks.get(j).map(|t| &t.t), Some(T::Lit(_))) => j += 1, // extern "C"
                    _ => break,
                }
            }
            let kw = self.name_at(j).unwrap_or("").to_string();
            let before = self.out.len();
            match kw.as_str() {
                "fn" => {
                    k = self.function(start, j, owner, impl_type, test);
                }
                "struct" | "enum" | "union" | "trait" | "type" => {
                    k = self.type_item(start, j, owner, &kw);
                }
                "const" | "static" => {
                    k = self.value_item(start, j, owner);
                }
                "mod" => {
                    k = self.module(start, j, owner);
                }
                "impl" => {
                    k = self.impl_block(j, owner);
                }
                "use" => {
                    k = self.use_decl(j, owner);
                }
                "macro_rules" if is_op(self.toks.get(j + 1), '!') => {
                    let n = self.name_at(j + 2).unwrap_or("").to_string();
                    let open = (j..to)
                        .find(|&x| is_op(self.toks.get(x), '{') || is_op(self.toks.get(x), '('))
                        .unwrap_or(to);
                    let end = close(self.toks, open);
                    if !n.is_empty() {
                        self.push(owner, &n, Kind::Function, start, end, String::new());
                    }
                    k = end + 1;
                }
                // A test written as a macro call: `rgtest!(name, |dir, cmd| { … })`.
                m if m.contains("test")
                    && is_op(self.toks.get(j + 1), '!')
                    && is_op(self.toks.get(j + 2), '(')
                    && self.name_at(j + 3).is_some()
                    && is_op(self.toks.get(j + 4), ',') =>
                {
                    let end = close(self.toks, j + 2);
                    let n = self.name_at(j + 3).unwrap_or("").to_string();
                    let idx = self.push(
                        owner,
                        &n,
                        Kind::Function,
                        start,
                        end,
                        format!("{m}!({n}, …)"),
                    );
                    let uses = self.paths(j + 4, end, None, owner);
                    self.out[idx].uses.extend(uses);
                    self.out[idx].test = true;
                    k = end + 1;
                }
                _ => {
                    // Anything else at item level (a macro call, a stray token): skip a
                    // bracketed group or one token.
                    if matches!(self.toks.get(k).map(|t| &t.t), Some(T::Op('{' | '(' | '['))) {
                        k = close(self.toks, k) + 1;
                    } else {
                        k += 1;
                    }
                }
            }
            if let Some(d) = doc.take() {
                if let Some(c) = self.out.get_mut(before) {
                    c.doc = first_paragraph(&d);
                }
            }
        }
    }

    fn push(
        &mut self,
        owner: usize,
        n: &str,
        kind: Kind,
        start: usize,
        end: usize,
        signature: String,
    ) -> usize {
        let id = format!("{}.{}", self.out[owner].id, n);
        if let Some(i) = self.out.iter().position(|c| c.id == id) {
            let (s, e) = (self.line(start), self.line(end));
            self.out[i].also.push((s, e));
            return i;
        }
        let mut c = Concept::new(&id, kind, self.file, self.line(start), self.line(end));
        c.parent = Some(self.out[owner].id.clone());
        c.signature = signature;
        c.public = self.public;
        self.out.push(c);
        self.out.len() - 1
    }

    /// The end of an item that ends with `;` or a `{…}` block, from `k`.
    fn item_end(&self, k: usize) -> (usize, Option<usize>) {
        let mut j = k;
        let mut depth = 0i32;
        while j < self.toks.len() {
            match self.toks[j].t {
                T::Op('(' | '[') => depth += 1,
                T::Op(')' | ']') => depth -= 1,
                T::Op('<') if depth == 0 => {}
                T::Op(';') if depth <= 0 => return (j, None),
                T::Op('{') if depth <= 0 => return (close(self.toks, j), Some(j)),
                _ => {}
            }
            j += 1;
        }
        (self.toks.len().saturating_sub(1), None)
    }

    fn render(&self, from: usize, to: usize) -> String {
        let mut s = String::new();
        for t in &self.toks[from..to.min(self.toks.len())] {
            match &t.t {
                T::Name(n) => {
                    if s.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        s.push(' ');
                    }
                    s.push_str(n);
                }
                T::Op(',') => s.push_str(", "),
                T::Op(c) => s.push(*c),
                T::Lit(_) => s.push_str("\"…\""),
                T::Num => s.push('0'),
                _ => {}
            }
        }
        s.replace("->", " -> ")
            .replace(":", ": ")
            .replace(":  :", "::")
            .replace(": :", "::")
    }

    fn function(
        &mut self,
        start: usize,
        j: usize,
        owner: usize,
        impl_type: Option<usize>,
        test: bool,
    ) -> usize {
        let Some(n) = self.name_at(j + 1).map(String::from) else {
            return j + 1;
        };
        let (end, body) = self.item_end(j);
        let sig_end = body.unwrap_or(end);
        let parent = impl_type.unwrap_or(owner);
        let kind = if impl_type.is_some() {
            Kind::Method
        } else {
            Kind::Function
        };
        let sig = format!("fn {}", self.render(j + 1, sig_end).trim_start());
        let idx = self.push(parent, &n, kind, start, end, sig);
        let c_uses = self.paths(j + 2, end, impl_type, owner);
        let c = &mut self.out[idx];
        c.uses.extend(c_uses);
        c.test |= test;
        // `&self`, `&mut self`, `self`: a method of the type.
        if impl_type.is_some() {
            let params: Vec<&str> = self.toks[j + 2..sig_end.min(self.toks.len())]
                .iter()
                .take(5)
                .filter_map(name)
                .collect();
            if params.contains(&"self") {
                self.out[idx].self_name = Some("self".into());
            }
        }
        // Items nested in a function body (rare): not scanned.
        end + 1
    }

    fn type_item(&mut self, start: usize, j: usize, owner: usize, kw: &str) -> usize {
        let Some(n) = self.name_at(j + 1).map(String::from) else {
            return j + 1;
        };
        let (end, body) = self.item_end(j);
        let sig_end = body.unwrap_or(end);
        let kind = if kw == "type" {
            Kind::Attribute
        } else {
            Kind::Class
        };
        let sig = format!("{kw} {}", self.render(j + 1, sig_end).trim());
        let idx = self.push(owner, &n, kind, start, end, sig);
        let uses = self.paths(j + 2, end, None, owner);
        self.out[idx].uses.extend(uses);
        if kw == "trait" {
            if let Some(open) = body {
                self.items(open + 1, end, owner, Some(idx));
            }
        }
        end + 1
    }

    fn value_item(&mut self, start: usize, j: usize, owner: usize) -> usize {
        let n = self.name_at(j + 1).map(String::from);
        let (end, _) = self.item_end(j);
        if let Some(n) = n.filter(|n| n != "_") {
            let sig = self.render(j, (j + 8).min(end));
            let idx = self.push(owner, &n, Kind::Attribute, start, end, sig);
            let uses = self.paths(j + 2, end, None, owner);
            self.out[idx].uses.extend(uses);
        }
        end + 1
    }

    fn module(&mut self, start: usize, j: usize, owner: usize) -> usize {
        let Some(n) = self.name_at(j + 1).map(String::from) else {
            return j + 1;
        };
        if is_op(self.toks.get(j + 2), ';') {
            // A module in its own file. In a crate root that is not `lib.rs`,
            // `main.rs` or `mod.rs` (`tests/x.rs`), it is a sibling file:
            // `tests/utils.rs`, named `krate_tests.utils`.
            let stem = self
                .file
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim_end_matches(".rs");
            let me = &self.out[owner].id;
            if owner == 0 && me == self.crate_name && !matches!(stem, "lib" | "main" | "mod") {
                if let Some((parent, _)) = me.rsplit_once('.') {
                    let path = format!("{parent}.{n}");
                    self.out[owner].imports.push((n.clone(), path));
                }
            }
            return j + 3;
        }
        let (end, body) = self.item_end(j);
        let idx = self.push(owner, &n, Kind::Module, start, end, String::new());
        if let Some(open) = body {
            self.items(open + 1, end, idx, None);
        }
        end + 1
    }

    fn impl_block(&mut self, j: usize, owner: usize) -> usize {
        let (end, body) = self.item_end(j);
        let Some(open) = body else { return end + 1 };
        // `impl<T> Trait<X> for Type<T> where … {`: the type after `for`, else the first path.
        let mut depth = 0i32;
        let mut top_names: Vec<(usize, &str)> = Vec::new();
        for x in j + 1..open {
            match self.toks[x].t {
                T::Op('<') => depth += 1,
                T::Op('>') if !is_op(self.toks.get(x.wrapping_sub(1)), '-') => depth -= 1,
                T::Name(ref n) if depth == 0 => top_names.push((x, n.as_str())),
                _ => {}
            }
        }
        let ty_name = match top_names.iter().position(|(_, n)| *n == "for") {
            Some(p) => top_names[p + 1..]
                .iter()
                .find(|(_, n)| !matches!(*n, "dyn" | "mut" | "const"))
                .map(|(_, n)| *n),
            None => top_names
                .iter()
                .rev()
                .find(|(_, n)| *n != "where" && !ITEM_KEYWORDS.contains(n))
                .map(|(_, n)| *n),
        };
        let trait_name = top_names
            .iter()
            .position(|(_, n)| *n == "for")
            .and_then(|p| top_names[..p].last())
            .map(|(_, n)| n.to_string());
        let Some(ty) = ty_name.map(String::from) else {
            return end + 1;
        };
        let id = format!("{}.{ty}", self.out[owner].id);
        let idx = match self.out.iter().position(|c| c.id == id) {
            Some(i) => i,
            None => {
                // The type is defined elsewhere: its methods still group under its name here.
                let mut c = Concept::new(&id, Kind::Class, self.file, self.line(j), self.line(end));
                c.parent = Some(self.out[owner].id.clone());
                // It depends on the type it extends, wherever that is defined.
                c.uses.push(ty.clone());
                self.out.push(c);
                self.out.len() - 1
            }
        };
        if let Some(t) = trait_name {
            if !self.out[idx].bases.contains(&t) {
                self.out[idx].bases.push(t);
            }
        }
        self.items(open + 1, end, owner, Some(idx));
        end + 1
    }

    fn use_decl(&mut self, j: usize, owner: usize) -> usize {
        let (end, _) = self.item_end(j);
        let module = self.out[owner].id.clone();
        let mut imports = Vec::new();
        self.use_tree(j + 1, end, &[], &module, &mut imports);
        self.out[owner].imports.extend(imports);
        end + 1
    }

    /// Expands a use tree (`a::{b, c::d as e, self, *}`) into (local, path) pairs.
    fn use_tree(
        &self,
        from: usize,
        to: usize,
        prefix: &[String],
        module: &str,
        out: &mut Vec<(String, String)>,
    ) {
        let mut k = from;
        let mut segs: Vec<String> = Vec::new();
        while k < to {
            match &self.toks[k].t {
                T::Name(n) if n == "as" => {
                    if let Some(alias) = self.name_at(k + 1) {
                        let path = self.absolute(prefix, &segs, module);
                        out.push((alias.to_string(), path));
                    }
                    segs.clear();
                    k += 2;
                    continue;
                }
                T::Name(n) => segs.push(n.clone()),
                T::Op('*') => {
                    out.push(("*".into(), self.absolute(prefix, &segs, module)));
                    segs.clear();
                }
                T::Op('{') => {
                    let c = close(self.toks, k);
                    let mut p = prefix.to_vec();
                    p.append(&mut segs);
                    // Split the group at top-level commas.
                    let mut s = k + 1;
                    let mut depth = 0;
                    for x in k + 1..=c {
                        match self.toks[x].t {
                            T::Op('{') => depth += 1,
                            T::Op('}') if depth > 0 => depth -= 1,
                            T::Op(',') | T::Op('}') if depth == 0 => {
                                self.use_tree(s, x, &p, module, out);
                                s = x + 1;
                            }
                            _ => {}
                        }
                    }
                    k = c + 1;
                    continue;
                }
                T::Op(',') if !segs.is_empty() => {
                    self.leaf(prefix, &segs, module, out);
                    segs.clear();
                }
                _ => {}
            }
            k += 1;
        }
        if !segs.is_empty() {
            self.leaf(prefix, &segs, module, out);
        }
    }

    fn leaf(
        &self,
        prefix: &[String],
        segs: &[String],
        module: &str,
        out: &mut Vec<(String, String)>,
    ) {
        if segs.last().map(String::as_str) == Some("self") {
            let path = self.absolute(prefix, &segs[..segs.len() - 1], module);
            let local = path.rsplit('.').next().unwrap_or("").to_string();
            out.push((local, path));
        } else if let Some(last) = segs.last() {
            out.push((last.clone(), self.absolute(prefix, segs, module)));
        }
    }

    /// `crate::a::b`, `self::x`, `super::y` as absolute dotted ids.
    fn absolute(&self, prefix: &[String], segs: &[String], module: &str) -> String {
        let all: Vec<&str> = prefix
            .iter()
            .chain(segs.iter())
            .map(String::as_str)
            .collect();
        absolute_path(&all, module, self.crate_name)
    }

    /// Dotted paths used between `from` and `to`.
    fn paths(&self, from: usize, to: usize, impl_type: Option<usize>, owner: usize) -> Vec<String> {
        let module = self.out[owner].id.clone();
        let self_ty = impl_type.map(|i| self.out[i].id.clone());
        let mut out = Vec::new();
        let mut k = from;
        let to = to.min(self.toks.len());
        while k < to {
            let Some(n) = self.name_at(k) else {
                k += 1;
                continue;
            };
            let after_dot = k > 0
                && is_op(self.toks.get(k - 1), '.')
                && !is_op(self.toks.get(k.wrapping_sub(2)), '.');
            if after_dot || (ITEM_KEYWORDS.contains(&n) && n != "crate") {
                k += 1;
                continue;
            }
            let mut segs = vec![n.to_string()];
            let mut j = k + 1;
            while is_op(self.toks.get(j), ':') && is_op(self.toks.get(j + 1), ':') {
                // Skip turbofish `::<…>`.
                if is_op(self.toks.get(j + 2), '<') {
                    let mut d = 0;
                    let mut x = j + 2;
                    while x < to {
                        match self.toks[x].t {
                            T::Op('<') => d += 1,
                            T::Op('>') => {
                                d -= 1;
                                if d == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        x += 1;
                    }
                    j = x + 1;
                    continue;
                }
                match self.name_at(j + 2) {
                    Some(m) => {
                        segs.push(m.to_string());
                        j += 3;
                    }
                    None => break,
                }
            }
            // `self.f(…)` in a method.
            if n == "self" && segs.len() == 1 && is_op(self.toks.get(j), '.') {
                if let Some(f) = self.name_at(j + 1) {
                    out.push(format!("self.{f}"));
                }
                k = j + 2;
                continue;
            }
            if segs.len() == 1 && matches!(n, "self" | "crate" | "super") {
                k = j;
                continue;
            }
            let path = match segs[0].as_str() {
                "Self" => match &self_ty {
                    Some(t) => std::iter::once(t.clone())
                        .chain(segs[1..].iter().cloned())
                        .collect::<Vec<_>>()
                        .join("."),
                    None => segs.join("."),
                },
                "crate" | "super" | "self" => {
                    let all: Vec<&str> = segs.iter().map(String::as_str).collect();
                    absolute_path(&all, &module, self.crate_name)
                }
                _ => segs.join("."),
            };
            // `Type::new(…)` gives an object whose other methods are then
            // called through `.`, which a scan does not follow: the type too.
            if segs.len() >= 2 && segs[segs.len() - 2].starts_with(char::is_uppercase) {
                if let Some((ty, _)) = path.rsplit_once('.') {
                    out.push(ty.to_string());
                }
            }
            out.push(path);
            k = j;
        }
        out
    }
}

/// Makes `crate::`, `self::` and `super::` paths absolute, as dotted ids.
fn absolute_path(segs: &[&str], module: &str, crate_name: &str) -> String {
    let mut base: Vec<String> = Vec::new();
    let mut rest = segs;
    match segs.first() {
        Some(&"crate") => {
            base.push(crate_name.to_string());
            rest = &segs[1..];
        }
        Some(&"self") => {
            base = module.split('.').map(String::from).collect();
            rest = &segs[1..];
        }
        Some(&"super") => {
            base = module.split('.').map(String::from).collect();
            while rest.first() == Some(&"super") {
                base.pop();
                rest = &rest[1..];
            }
        }
        _ => {}
    }
    base.extend(rest.iter().map(|s| s.to_string()));
    base.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
use crate::filter::{SizeFilter, owner::Owner as O};
use std::path::Path;

/// A searcher
/// of files.
///
/// More.
#[derive(Debug)]
pub struct Searcher { size: SizeFilter }

impl Searcher {
    pub fn new() -> Self { Self::with(O::default()) }
    fn with(o: O) -> Self { helper(&o); Searcher { size: SizeFilter::new() } }
    pub fn run(&self) { self.with_path(Path::new("x")) }
}

impl Default for Searcher { fn default() -> Self { Self::new() } }

fn helper<T>(x: &T) -> usize { super::count::<T>(x) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds() { assert!(Searcher::new().run() == ()); }
}
"#;

    #[test]
    fn items_methods_uses_and_tests() {
        let cs = scan(SRC, "fd.walk", "fd", "src/walk.rs");
        let ids: Vec<&str> = cs.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "fd.walk",
                "fd.walk.Searcher",
                "fd.walk.Searcher.new",
                "fd.walk.Searcher.with",
                "fd.walk.Searcher.run",
                "fd.walk.Searcher.default",
                "fd.walk.helper",
                "fd.walk.tests",
                "fd.walk.tests.finds"
            ]
        );
        assert_eq!(
            cs[0].imports,
            [
                ("SizeFilter".to_string(), "fd.filter.SizeFilter".to_string()),
                ("O".into(), "fd.filter.owner.Owner".into()),
                ("Path".into(), "std.path.Path".into()),
            ]
        );
        assert_eq!(cs[1].bases, ["Default"]);
        assert_eq!(cs[1].doc, "A searcher of files.");
        assert!(cs[1].public && cs[2].public && !cs[3].public);
        assert_eq!(
            cs[2].uses,
            [
                "O",
                "O.default",
                "fd.walk.Searcher",
                "fd.walk.Searcher.with"
            ]
        );
        assert_eq!(cs[4].uses, ["Path", "Path.new", "self.with_path"]);
        assert_eq!(cs[6].uses, ["T", "fd.count", "usize", "x"]);
        assert!(cs[8].test && !cs[6].test);
        assert_eq!(cs[7].imports, [("*".to_string(), "fd.walk".to_string())]);
    }
}
