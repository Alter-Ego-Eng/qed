//! C++: a syntax scan of declarations, on the C tokenizer.
//!
//! Namespaces (nested, anonymous, `a::b`), classes, structs, unions and
//! enumerations with their members, member functions defined in the class or
//! out of it (`void Parser::parse() {`), free functions, aliases (`using X =
//! …`, `typedef`), variables and `#define`d macros; templates are read
//! through. Tests written with googletest (`TEST(Suite, Name)`, `TEST_F`,
//! `TEST_P`, `TYPED_TEST`) are named `Suite.Name`; Catch2 and doctest
//! (`TEST_CASE("…")`) by their line. Bodies give the names and qualified
//! paths they use (`a::b::c`); members reached through `.` and `->` need
//! types and are not followed. The graph links a declaration in a header to
//! its definition by their qualified name ([`crate::Graph`]).

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

const KEYWORDS: [&str; 74] = [
    "alignas",
    "alignof",
    "auto",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "nullptr",
    "operator",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
    "override",
    "final",
    "NULL",
    "requires",
    "concept",
];

/// googletest's test macros: `MACRO(Suite, Name) { … }`.
const GTEST: [&str; 6] = [
    "TEST",
    "TEST_F",
    "TEST_P",
    "TYPED_TEST",
    "TYPED_TEST_P",
    "FRIEND_TEST",
];
/// Catch2 and doctest: `MACRO("description", …) { … }`.
const CASES: [&str; 6] = [
    "TEST_CASE",
    "SCENARIO",
    "TEST_CASE_METHOD",
    "TEMPLATE_TEST_CASE",
    "TEST_CASE_TEMPLATE",
    "SUBCASE",
];

/// Whether a file is C++ source or a C++ header (`.h` is decided by the
/// codebase: see [`crate::Graph::from_sources`]).
pub fn is_cpp(file: &str) -> bool {
    [
        ".cc", ".cpp", ".cxx", ".c++", ".hpp", ".hh", ".hxx", ".ipp", ".tpp", ".inl",
    ]
    .iter()
    .any(|e| file.ends_with(e))
}

/// Whether a file is a header.
/// A header written in C++: it uses `::`, `namespace` or `template <`,
/// which C has not.
pub fn looks_cpp(src: &str) -> bool {
    src.contains("::")
        || src.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("namespace ") || l.starts_with("template <") || l.starts_with("template<")
        })
}

pub fn is_header(file: &str) -> bool {
    [".h", ".hpp", ".hh", ".hxx", ".ipp", ".tpp", ".inl"]
        .iter()
        .any(|e| file.ends_with(e))
}

/// The module id of a C++ file: its path, dotted; a header gets `_h`.
pub fn module_name(rel: &str) -> String {
    let (stem, ext) = rel.rsplit_once('.').unwrap_or((rel, ""));
    let base = stem.replace('/', ".");
    if is_header(&format!(".{ext}")) {
        format!("{base}_h")
    } else {
        base
    }
}

pub fn scan(src: &str, module: &str, file: &str) -> Vec<Concept> {
    let toks = tokens(src, false);
    let total = src.lines().count().max(1) as u32;
    let mut out = vec![Concept::new(module, Kind::Module, file, 1, total)];
    let mut s = Scanner {
        toks: &toks,
        out: &mut out,
        file,
        hidden: 0,
    };
    s.block(0, toks.len(), 0, None);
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
    /// Depth of anonymous namespaces: what is declared there is not public.
    hidden: u32,
}

impl Scanner<'_> {
    fn name_at(&self, k: usize) -> Option<&str> {
        self.toks.get(k).and_then(name)
    }

    fn op(&self, k: usize, c: char) -> bool {
        is_op(self.toks.get(k), c)
    }

    fn line(&self, k: usize) -> u32 {
        self.toks
            .get(k.min(self.toks.len().saturating_sub(1)))
            .map_or(0, |t| t.line)
    }

    /// The token after a `<…>` group starting at `k` (which is `<`).
    fn skip_angles(&self, k: usize, to: usize) -> usize {
        let mut depth = 0i32;
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op('<') => depth += 1,
                T::Op('>') => {
                    depth -= 1;
                    if depth == 0 {
                        return j + 1;
                    }
                }
                T::Op('(' | '[') => j = close(self.toks, j),
                T::Op(';' | '{') => return j,
                _ => {}
            }
            j += 1;
        }
        to
    }

    /// The `;` ending a statement from `k`, past brackets.
    /// After a macro call's `)`: nothing that continues an expression or a
    /// declaration (`;`, `{`, `:`, `,`, `=`, `->`, `)`).
    fn bare(&self, end: usize) -> bool {
        match self.toks.get(end + 1).map(|t| &t.t) {
            None => true,
            Some(T::Op(';' | '{' | ':' | ',' | '=' | ')' | '-' | '(' | '<')) => false,
            _ => true,
        }
    }

    fn statement_end(&self, k: usize, to: usize) -> usize {
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op(';') => return j,
                T::Op('(' | '[' | '{') => j = close(self.toks, j),
                _ => {}
            }
            j += 1;
        }
        to.saturating_sub(1)
    }

    /// Declarations between `from` and `to`, owned by `owner` (a module,
    /// namespace or class); `access`: in a class, whether members are public
    /// so far.
    fn block(&mut self, from: usize, to: usize, owner: usize, mut access: Option<bool>) {
        let mut k = from;
        let mut doc: Option<String> = None;
        while k < to {
            match &self.toks[k].t {
                T::Doc(d) | T::InnerDoc(d) => {
                    doc = Some(d.clone());
                    k += 1;
                    continue;
                }
                T::Hash => {
                    let module = self.out[0].id.clone();
                    k = crate::c::directive(self.toks, k, &module, self.file, self.out);
                    continue;
                }
                T::Op(';' | '}') => {
                    k += 1;
                    continue;
                }
                // `[[nodiscard]]`
                T::Op('[') if self.op(k + 1, '[') => {
                    k = close(self.toks, k) + 1;
                    continue;
                }
                _ => {}
            }
            let before = self.out.len();
            let word = self.name_at(k).unwrap_or("").to_string();
            if word == "template" && self.op(k + 1, '<') {
                // The declaration follows; a comment before `template` is its own.
                k = self.skip_angles(k + 1, to);
                continue;
            }
            k = match word.as_str() {
                "public" | "private" | "protected" if self.op(k + 1, ':') => {
                    access = Some(word == "public");
                    k + 2
                }
                "namespace" => self.namespace(k, to, owner),
                "inline" if self.name_at(k + 1) == Some("namespace") => {
                    self.namespace(k + 1, to, owner)
                }
                "extern"
                    if matches!(self.toks.get(k + 1).map(|t| &t.t), Some(T::Lit(_)))
                        && self.op(k + 2, '{') =>
                {
                    let end = close(self.toks, k + 2);
                    self.block(k + 3, end, owner, access);
                    end + 1
                }
                "using" => self.using(k, to, owner),
                "friend" | "static_assert" => self.statement_end(k, to) + 1,
                w if GTEST.contains(&w) && self.op(k + 1, '(') => self.gtest(k, owner),
                w if CASES.contains(&w) && self.op(k + 1, '(') => self.case(k, owner),
                // `NAMESPACE_BEGIN(detail)`, `DECLARE_TYPE(T)`: a macro call
                // that stands alone; what follows is read as written.
                w if macro_like(w) && self.op(k + 1, '(') && self.bare(close(self.toks, k + 1)) => {
                    // Its arguments may be names it defines
                    // (`MATH_OPERATOR(operator~, …)`).
                    let end = close(self.toks, k + 1);
                    let mut arg = String::new();
                    let mut depth = 0;
                    for t in &self.toks[k + 2..end] {
                        match &t.t {
                            T::Op('(' | '[' | '{') => depth += 1,
                            T::Op(')' | ']' | '}') => depth -= 1,
                            _ => {}
                        }
                        match &t.t {
                            T::Op(',') if depth == 0 => {
                                self.out[0].binds.insert(std::mem::take(&mut arg));
                            }
                            T::Name(n) => arg.push_str(n),
                            T::Op(c) => arg.push(*c),
                            _ => {}
                        }
                    }
                    self.out[0].binds.insert(arg);
                    end + 1
                }
                _ => self.declaration(k, to, owner, access),
            };
            if let Some(d) = doc.take() {
                if let Some(c) = self.out.get_mut(before) {
                    if c.doc.is_empty() {
                        c.doc = first_paragraph(&d);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        owner: usize,
        n: &str,
        kind: Kind,
        s: usize,
        e: usize,
        sig: String,
        public: bool,
    ) -> usize {
        let id = format!("{}.{n}", self.out[owner].id);
        let (ls, le) = (self.line(s), self.line(e));
        if let Some(i) = self.out.iter().position(|c| c.id == id) {
            let c = &mut self.out[i];
            if c.signature.ends_with(';') && !sig.ends_with(';') {
                // A declaration, then its definition.
                (c.start, c.end, c.signature) = (ls, le, sig);
            } else if !sig.ends_with(';')
                && !c.signature.ends_with(';')
                && (c.start, c.end) != (ls, le)
            {
                // An overload or another branch of `#if`.
                c.also.push((ls, le));
            }
            return i;
        }
        let mut c = Concept::new(&id, kind, self.file, ls, le);
        c.parent = Some(self.out[owner].id.clone());
        c.signature = sig;
        c.public = public && self.hidden == 0;
        self.out.push(c);
        self.out.len() - 1
    }

    /// A child of `owner` named `n`, created as `kind` when it is not there:
    /// the class or namespace a qualified definition names.
    fn child(&mut self, owner: usize, n: &str, kind: Kind, k: usize) -> usize {
        let id = format!("{}.{n}", self.out[owner].id);
        match self.out.iter().position(|c| c.id == id) {
            Some(i) => i,
            None => self.push(owner, n, kind, k, k, String::new(), true),
        }
    }

    fn namespace(&mut self, k: usize, to: usize, owner: usize) -> usize {
        let mut j = k + 1;
        let mut names = Vec::new();
        while let Some(n) = self.name_at(j) {
            if n != "inline" {
                names.push(n.to_string());
            }
            j += 1;
            if self.op(j, ':') && self.op(j + 1, ':') {
                j += 2;
            }
        }
        if !self.op(j, '{') {
            return self.statement_end(k, to) + 1; // `namespace a = b;`
        }
        let end = close(self.toks, j);
        let mut cur = owner;
        for n in &names {
            cur = self.child(cur, n, Kind::Module, k);
            let last = self.line(end);
            let c = &mut self.out[cur];
            c.end = c.end.max(last);
        }
        if names.is_empty() {
            self.hidden += 1;
        }
        self.block(j + 1, end, cur, None);
        if names.is_empty() {
            self.hidden -= 1;
        }
        end + 1
    }

    fn using(&mut self, k: usize, to: usize, owner: usize) -> usize {
        let end = self.statement_end(k, to);
        if self.name_at(k + 1) == Some("namespace") {
            return end + 1;
        }
        // `using X = …;`: an alias, a type of its own here.
        if self.op(k + 2, '=') {
            if let Some(n) = self.name_at(k + 1).map(String::from) {
                let sig = format!("using {n} = {}", render(&self.toks[k + 3..end]));
                let i = self.push(owner, &n, Kind::Class, k, end, sig, true);
                let uses = self.paths(k + 3, end);
                self.out[i].uses.extend(uses);
            }
            return end + 1;
        }
        // `using a::b;`: `b` names `a::b` here.
        let path: Vec<&str> = self.toks[k + 1..end]
            .iter()
            .filter_map(name)
            .filter(|n| *n != "typename")
            .collect();
        if let Some(last) = path.last() {
            let local = last.to_string();
            let full = path.join(".");
            self.out[owner].imports.push((local, full));
        }
        end + 1
    }

    fn gtest(&mut self, k: usize, owner: usize) -> usize {
        let close_paren = close(self.toks, k + 1);
        let args: Vec<&str> = self.toks[k + 2..close_paren]
            .iter()
            .filter_map(name)
            .collect();
        if !self.op(close_paren + 1, '{') || args.len() < 2 {
            return close_paren + 1;
        }
        let (suite, test) = (args[0].to_string(), args[args.len() - 1].to_string());
        let end = close(self.toks, close_paren + 1);
        let class = self.child(owner, &suite, Kind::Class, k);
        let macro_name = self.name_at(k).unwrap_or("TEST").to_string();
        let i = self.push(
            class,
            &test,
            Kind::Method,
            k,
            end,
            format!("{macro_name}({suite}, {test})"),
            true,
        );
        let uses = self.paths(close_paren + 1, end);
        self.out[i].uses.extend(uses);
        self.out[i].uses.push(suite);
        self.out[i].test = true;
        end + 1
    }

    fn case(&mut self, k: usize, owner: usize) -> usize {
        let close_paren = close(self.toks, k + 1);
        if !self.op(close_paren + 1, '{') {
            return close_paren + 1;
        }
        let end = close(self.toks, close_paren + 1);
        let n = format!("test_case_{}", self.line(k));
        let macro_name = self.name_at(k).unwrap_or("TEST_CASE").to_string();
        let i = self.push(
            owner,
            &n,
            Kind::Function,
            k,
            end,
            format!("{macro_name}(…)"),
            true,
        );
        let uses = self.paths(k + 2, end);
        self.out[i].uses.extend(uses);
        self.out[i].test = true;
        end + 1
    }

    /// A class, a function, or a variable, from `k`.
    fn declaration(&mut self, k: usize, to: usize, owner: usize, access: Option<bool>) -> usize {
        let public = access.unwrap_or(true);
        let in_class = access.is_some();
        // Find the shape: the first top-level `(`, a type keyword, the end.
        let mut j = k;
        let mut paren: Option<usize> = None;
        let mut type_kw: Option<usize> = None;
        while j < to {
            match &self.toks[j].t {
                T::Op(';') => break,
                T::Op('{') => break,
                T::Op('=')
                    if paren.is_none()
                        && type_kw.is_none()
                        && !self.toks[k..j].iter().any(|t| name(t) == Some("operator")) =>
                {
                    // A variable with an initialiser (or `= default`): to its `;`.
                    break;
                }
                T::Op('<')
                    if j > k && matches!(self.toks[j - 1].t, T::Name(_)) && paren.is_none() =>
                {
                    let after = self.skip_angles(j, to);
                    if after <= j + 1 || after >= to {
                        j += 1;
                    } else {
                        j = after;
                    }
                    continue;
                }
                T::Op('(') if paren.is_none() => {
                    paren = Some(j);
                    j = close(self.toks, j);
                }
                T::Op('(' | '[') => j = close(self.toks, j),
                T::Name(n)
                    if type_kw.is_none()
                        && paren.is_none()
                        && matches!(n.as_str(), "class" | "struct" | "union" | "enum") =>
                {
                    type_kw = Some(j);
                }
                T::Hash => return j,
                _ => {}
            }
            j += 1;
        }
        if j >= to {
            return to;
        }
        // A type with a body: `class X final : public B {`.
        if let (Some(t), true) = (type_kw, self.op(j, '{') && paren.is_none()) {
            return self.class(k, t, j, owner, public);
        }
        // A function: `… name ( … ) [const] [noexcept] [-> T] [: inits] {` or `;`.
        if let Some(p) = paren {
            if let Some((qual, n)) = self.function_name(k, p, in_class) {
                let pc = close(self.toks, p);
                let (body, end) = self.function_end(pc, to);
                let sig_end = body.unwrap_or(end);
                let mut sig = render(&self.toks[k..sig_end]);
                if body.is_none() {
                    sig.push(';');
                }
                let is_static = self.toks[k..p].iter().any(|t| name(t) == Some("static"));
                let mut cur = owner;
                for q in &qual {
                    cur = self.child(cur, q, Kind::Class, k);
                }
                let kind = if in_class || !qual.is_empty() {
                    Kind::Method
                } else {
                    Kind::Function
                };
                let i = self.push(
                    cur,
                    &n,
                    kind,
                    k,
                    end,
                    sig,
                    public && !(is_static && !in_class),
                );
                let uses = self.paths(k, end);
                self.out[i]
                    .uses
                    .extend(uses.into_iter().filter(|u| *u != n));
                return end + 1;
            }
        }
        // A variable or member: the last name before `=`, `{`, `[` or `;`.
        let end = if self.op(j, '{') {
            let c = close(self.toks, j);
            self.statement_end(c, to)
        } else {
            self.statement_end(j, to)
        };
        let stop = (k..end)
            .find(|&x| matches!(self.toks[x].t, T::Op('=' | '{' | '[' | '(')))
            .unwrap_or(end);
        let words: Vec<&str> = self.toks[k..stop].iter().filter_map(name).collect();
        if let Some(n) = words.last().map(|s| s.to_string()) {
            if words.len() > 1 && !KEYWORDS.contains(&n.as_str()) {
                let sig = render(&self.toks[k..stop]);
                let i = self.push(owner, &n, Kind::Attribute, k, end, sig, public);
                let uses = self.paths(k, end);
                self.out[i]
                    .uses
                    .extend(uses.into_iter().filter(|u| *u != n));
            }
        }
        end + 1
    }

    /// The qualifiers and name of the function whose parameters open at `p`:
    /// `ns::Class::name`, `~Class`, `operator==`.
    fn function_name(&self, k: usize, p: usize, in_class: bool) -> Option<(Vec<String>, String)> {
        // `operator…(`: the name is `operator` and the symbols after it.
        if let Some(o) = (k..p).rev().find(|&x| self.name_at(x) == Some("operator")) {
            let mut n = String::from("operator");
            for t in &self.toks[o + 1..p] {
                match &t.t {
                    T::Op(c) => n.push(*c),
                    T::Name(w) => {
                        n.push(' ');
                        n.push_str(w);
                    }
                    _ => {}
                }
            }
            return Some((self.qualifiers(o), n));
        }
        let mut x = p.checked_sub(1)?;
        // `name<T>(` in a specialisation.
        if self.op(x, '>') {
            let mut depth = 0;
            while x > k {
                match self.toks[x].t {
                    T::Op('>') => depth += 1,
                    T::Op('<') => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                x -= 1;
            }
            x = x.checked_sub(1)?;
        }
        let n = self.name_at(x)?;
        if KEYWORDS.contains(&n) || x < k {
            return None;
        }
        let n = if x > k && self.op(x - 1, '~') {
            format!("~{n}")
        } else {
            n.to_string()
        };
        let start = if n.starts_with('~') { x - 1 } else { x };
        // A macro call at the top (`FMT_BEGIN_NAMESPACE`, `Q_OBJECT(…)`) is not a function:
        // a function has a type before its name, or a qualifier, or is a constructor.
        let quals = self.qualifiers(start);
        if start == k
            && quals.is_empty()
            && !in_class
            && !n.starts_with('~')
            && !self.op(close(self.toks, p) + 1, '{')
        {
            return None;
        }
        Some((quals, n))
    }

    /// `a::b::` before token `x`.
    fn qualifiers(&self, x: usize) -> Vec<String> {
        let mut q = Vec::new();
        let mut y = x;
        while y >= 3 && self.op(y - 1, ':') && self.op(y - 2, ':') {
            let mut z = y - 3;
            if self.op(z, '>') {
                // `Class<T>::`
                let mut depth = 0;
                while z > 0 {
                    match self.toks[z].t {
                        T::Op('>') => depth += 1,
                        T::Op('<') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    z -= 1;
                }
                z = z.saturating_sub(1);
            }
            match self.name_at(z) {
                Some(n) => q.push(n.to_string()),
                None => break,
            }
            y = z;
        }
        q.reverse();
        // `A::A::f` is `A::f` (the class's own name inside it).
        q.dedup();
        q
    }

    /// After a function's `)`: its body (`{`) and last token.
    fn function_end(&self, pc: usize, to: usize) -> (Option<usize>, usize) {
        let mut j = pc + 1;
        let mut inits = false;
        while j < to {
            match &self.toks[j].t {
                T::Op(';') => return (None, j),
                T::Op('=') if !inits => {
                    return (None, self.statement_end(j, to)); // `= default;`, `= 0;`
                }
                T::Op(':') if !self.op(j + 1, ':') && !self.op(j.wrapping_sub(1), ':') => {
                    inits = true
                }
                T::Op('(' | '[') => j = close(self.toks, j),
                T::Op('<') => {
                    j = self.skip_angles(j, to);
                    continue;
                }
                T::Op('{') => {
                    // In an initialiser list, `member{…}` initialises.
                    let init =
                        inits && j > 0 && matches!(self.toks[j - 1].t, T::Name(_) | T::Op('>'));
                    let c = close(self.toks, j);
                    if !init {
                        return (Some(j), c);
                    }
                    j = c;
                }
                T::Hash => return (None, j.saturating_sub(1)),
                _ => {}
            }
            j += 1;
        }
        (None, to.saturating_sub(1))
    }

    fn class(&mut self, k: usize, t: usize, open: usize, owner: usize, public: bool) -> usize {
        let kw = self.name_at(t).unwrap_or("class").to_string();
        let end = close(self.toks, open);
        // The name: the first name after the keyword (and `class` of `enum class`)
        // that is not an attribute macro, before `:` or `{`.
        let mut x = t + 1;
        if kw == "enum" && matches!(self.name_at(x), Some("class" | "struct")) {
            x += 1;
        }
        // Outside template arguments (`remove_class<R (C::*)(A...)>`): the
        // last name before the bases' `:` or the body.
        let (mut colon, mut name_at) = (None, None);
        let mut y = x;
        while y < open {
            if self.op(y, '<') {
                y = self.skip_angles(y, open);
                continue;
            }
            if self.op(y, ':') && !self.op(y + 1, ':') && !self.op(y.wrapping_sub(1), ':') {
                colon = Some(y);
                break;
            }
            if self
                .name_at(y)
                .is_some_and(|n| n != "final" && !KEYWORDS.contains(&n))
                && !self.op(y + 1, '(')
            {
                name_at = Some(y);
            }
            y += 1;
        }
        let n = name_at.and_then(|y| self.name_at(y)).map(String::from);
        let after = self.statement_end(end, self.toks.len());
        let Some(n) = n else {
            // An anonymous type: its members belong to the enclosing scope.
            return after + 1;
        };
        let sig = format!("{kw} {n}");
        let i = self.push(owner, &n, Kind::Class, k, end, sig, public);
        if let Some(c) = colon {
            let mut bases = Vec::new();
            let mut seg: Vec<String> = Vec::new();
            let mut y = c + 1;
            while y < open {
                match &self.toks[y].t {
                    T::Name(w)
                        if !matches!(
                            w.as_str(),
                            "public" | "private" | "protected" | "virtual"
                        ) =>
                    {
                        seg.push(w.clone())
                    }
                    T::Op('<') => {
                        y = self.skip_angles(y, open);
                        continue;
                    }
                    T::Op(',') => {
                        if !seg.is_empty() {
                            bases.push(seg.join("."));
                        }
                        seg.clear();
                    }
                    _ => {}
                }
                y += 1;
            }
            if !seg.is_empty() {
                bases.push(seg.join("."));
            }
            if kw != "enum" {
                self.out[i].bases.extend(bases);
            }
        }
        if kw == "enum" {
            // Constants: in the enclosing scope, or in the enum's for `enum class`.
            let scoped = matches!(self.name_at(t + 1), Some("class" | "struct"));
            let holder = if scoped { i } else { owner };
            let mut expect = true;
            let mut y = open + 1;
            while y < end {
                match &self.toks[y].t {
                    T::Name(c) if expect => {
                        let c = c.clone();
                        self.push(
                            holder,
                            &c,
                            Kind::Attribute,
                            y,
                            y,
                            format!("enum constant {c}"),
                            public,
                        );
                        expect = false;
                    }
                    T::Op(',') => expect = true,
                    T::Op('(' | '{' | '[') => {
                        y = close(self.toks, y);
                    }
                    _ => {}
                }
                y += 1;
            }
        } else {
            self.block(open + 1, end, i, Some(kw != "class"));
            let uses = self.paths(t, open);
            self.out[i]
                .uses
                .extend(uses.into_iter().filter(|u| *u != n));
        }
        after + 1
    }

    /// Names and qualified paths used between `from` and `to`.
    fn paths(&self, from: usize, to: usize) -> Vec<String> {
        let mut out = Vec::new();
        let to = to.min(self.toks.len());
        let mut k = from;
        while k < to {
            let Some(n) = self.name_at(k) else {
                k += 1;
                continue;
            };
            let member = self.op(k.wrapping_sub(1), '.')
                || (self.op(k.wrapping_sub(1), '>') && self.op(k.wrapping_sub(2), '-'));
            let qualified_tail = self.op(k.wrapping_sub(1), ':') && self.op(k.wrapping_sub(2), ':');
            if member || qualified_tail || KEYWORDS.contains(&n) {
                k += 1;
                continue;
            }
            let mut segs = vec![n.to_string()];
            let mut j = k + 1;
            loop {
                if self.op(j, '<')
                    && segs
                        .last()
                        .is_some_and(|s| s.starts_with(char::is_uppercase) || segs.len() > 1)
                {
                    let a = self.skip_angles(j, to);
                    if self.op(a, ':') && self.op(a + 1, ':') {
                        j = a;
                        continue;
                    }
                }
                if self.op(j, ':') && self.op(j + 1, ':') {
                    if let Some(m) = self.name_at(j + 2) {
                        segs.push(m.to_string());
                        j += 3;
                        continue;
                    }
                }
                break;
            }
            if segs.len() >= 2 {
                // `Type::make(…)`: the type too.
                out.push(segs[..segs.len() - 1].join("."));
            }
            out.push(segs.join("."));
            k = j;
        }
        out
    }
}

/// A macro's name: capitals, digits and `_`, with at least two capitals.
fn macro_like(w: &str) -> bool {
    w.chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && w.chars().filter(char::is_ascii_uppercase).count() >= 2
}

fn render(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match &t.t {
            T::Name(n) => {
                if s.ends_with(|c: char| {
                    c.is_alphanumeric() || c == '_' || c == ',' || c == '*' || c == '&' || c == '>'
                }) {
                    s.push(' ');
                }
                s.push_str(n);
            }
            T::Op(',') => s.push(','),
            T::Op(c) => s.push(*c),
            T::Lit(_) => s.push_str("\"…\""),
            T::Num => s.push('0'),
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"#include <string>
namespace fmt {
inline namespace v11 {
/// A buffer.
template <typename T> class buffer : public detail::base<T>, private std::allocator<T> {
 public:
  explicit buffer(size_t n) : size_(n), data_{nullptr} { grow(n); }
  ~buffer();
  void grow(size_t n);
  bool operator==(const buffer& other) const { return size_ == other.size_; }
 private:
  size_t size_;
};
template <typename T> buffer<T>::~buffer() {}
template <typename T> void buffer<T>::grow(size_t n) { detail::assert_fail(R"(x")y)", n); }
enum class color : int { red = 1'000, green };
namespace {
int helper(int x) { return x; }
}
std::string format(const char* s);
std::string format(const char* s) { return detail::vformat(s, helper(1)); }
}  // namespace v11
}  // namespace fmt

TEST(BufferTest, Grows) {
  fmt::buffer<int> b(3);
  EXPECT_EQ(fmt::format("x"), "x");
}

TEST_CASE("parses", "[parser]") { fmt::format("y"); }
"#;

    #[test]
    fn namespaces_classes_members_and_tests() {
        let cs = scan(SRC, "include.fmt.format_h", "include/fmt/format.h");
        let got: Vec<(&str, u32, u32)> =
            cs.iter().map(|c| (c.id.as_str(), c.start, c.end)).collect();
        let p = "include.fmt.format_h";
        let want: Vec<(String, u32, u32)> = vec![
            (p.into(), 1, 30),
            (format!("{p}.fmt"), 2, 23),
            (format!("{p}.fmt.v11"), 3, 22),
            (format!("{p}.fmt.v11.buffer"), 5, 13),
            (format!("{p}.fmt.v11.buffer.buffer"), 7, 7),
            (format!("{p}.fmt.v11.buffer.~buffer"), 14, 14),
            (format!("{p}.fmt.v11.buffer.grow"), 15, 15),
            (format!("{p}.fmt.v11.buffer.operator=="), 10, 10),
            (format!("{p}.fmt.v11.buffer.size_"), 12, 12),
            (format!("{p}.fmt.v11.color"), 16, 16),
            (format!("{p}.fmt.v11.color.red"), 16, 16),
            (format!("{p}.fmt.v11.color.green"), 16, 16),
            (format!("{p}.fmt.v11.helper"), 18, 18),
            (format!("{p}.fmt.v11.format"), 21, 21),
            (format!("{p}.BufferTest"), 25, 25),
            (format!("{p}.BufferTest.Grows"), 25, 28),
            (format!("{p}.test_case_30"), 30, 30),
        ];
        let want: Vec<(&str, u32, u32)> =
            want.iter().map(|(a, b, c)| (a.as_str(), *b, *c)).collect();
        assert_eq!(got, want);
        let by = |s: &str| cs.iter().find(|c| c.id == format!("{p}.{s}")).unwrap();
        let buffer = by("fmt.v11.buffer");
        assert_eq!(buffer.bases, ["detail.base", "std.allocator"]);
        assert_eq!(buffer.doc, "A buffer.");
        assert!(
            by("fmt.v11.buffer.grow")
                .uses
                .contains(&"detail.assert_fail".to_string())
        );
        assert!(
            by("fmt.v11.buffer.buffer")
                .uses
                .contains(&"grow".to_string())
        );
        assert!(!by("fmt.v11.buffer.size_").public && by("fmt.v11.buffer.grow").public);
        assert!(!by("fmt.v11.helper").public);
        assert!(by("BufferTest.Grows").test && by("test_case_30").test);
        assert!(
            by("BufferTest.Grows")
                .uses
                .contains(&"fmt.format".to_string())
        );
        assert!(by("fmt.v11.format").uses.contains(&"helper".to_string()));
    }
}
