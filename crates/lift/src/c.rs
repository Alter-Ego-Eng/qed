//! C: a syntax scan of a file's top-level declarations.
//!
//! Function definitions and prototypes, structures, unions, enumerations
//! and their constants, typedefs, global variables and `#define`d macros,
//! each with its span. A function's body gives the names it uses; C has one
//! global namespace, so the graph resolves them by name ([`crate::Graph`]
//! prefers a definition in a `.c` file to a declaration in a header).
//! Preprocessor conditionals are read through: both branches are scanned.

use crate::clike::{T, Tok, close, is_op, name, tokens};
use crate::python::first_paragraph;
use crate::{Concept, Kind};

const KEYWORDS: [&str; 44] = [
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "_Bool",
    "bool",
    "NULL",
    "true",
    "false",
    "__inline",
    "__inline__",
    "__attribute__",
    "defined",
    "_Static_assert",
];

/// The module id of a C file: its path, dotted; a header gets `_h`.
pub fn module_name(rel: &str) -> String {
    match rel.strip_suffix(".h") {
        Some(stem) => format!("{}_h", stem.replace('/', ".")),
        None => rel.trim_end_matches(".c").replace('/', "."),
    }
}

pub fn scan(src: &str, module: &str, file: &str) -> Vec<Concept> {
    let toks = tokens(src, false);
    let total = src.lines().count().max(1) as u32;
    let mut out = vec![Concept::new(module, Kind::Module, file, 1, total)];
    let mut k = 0;
    let mut doc: Option<String> = None;
    while k < toks.len() {
        match &toks[k].t {
            T::Doc(d) | T::InnerDoc(d) => {
                doc = Some(d.clone());
                k += 1;
                continue;
            }
            _ => {}
        }
        let before = out.len();
        let pending = doc.take();
        let give = |out: &mut Vec<Concept>| {
            if let (Some(d), Some(c)) = (&pending, out.get_mut(before)) {
                c.doc = first_paragraph(d);
            }
        };
        if toks[k].t == T::Hash {
            k = directive(&toks, k, module, file, &mut out);
            give(&mut out);
            continue;
        }
        // `extern "C" {`: read the block's contents as top level.
        if name(&toks[k]) == Some("extern")
            && matches!(toks.get(k + 1).map(|t| &t.t), Some(T::Lit(_)))
            && is_op(toks.get(k + 2), '{')
        {
            k += 3;
            continue;
        }
        if is_op(toks.get(k), '}') || is_op(toks.get(k), ';') {
            k += 1;
            continue;
        }
        k = declaration(&toks, k, module, file, &mut out);
        give(&mut out);
    }
    for c in out.iter_mut() {
        c.uses.sort();
        c.uses.dedup();
    }
    out
}

/// A preprocessor line: `#define NAME …` becomes a concept.
pub(crate) fn directive(
    toks: &[Tok],
    k: usize,
    module: &str,
    file: &str,
    out: &mut Vec<Concept>,
) -> usize {
    let end = (k..toks.len())
        .find(|&j| toks[j].t == T::LineEnd)
        .unwrap_or(toks.len());
    if name(&toks[k + 1.min(toks.len() - k - 1)]) == Some("define") {
        if let Some(n) = toks.get(k + 2).and_then(name) {
            let id = format!("{module}.{n}");
            if !out.iter().any(|c| c.id == id) {
                let mut c = Concept::new(
                    &id,
                    Kind::Attribute,
                    file,
                    toks[k].line,
                    toks[end.saturating_sub(1).max(k)].line,
                );
                c.parent = Some(module.to_string());
                c.signature = format!("#define {n}");
                c.uses = toks[k + 3..end]
                    .iter()
                    .filter_map(name)
                    .filter(|w| !KEYWORDS.contains(w))
                    .map(String::from)
                    .collect();
                out.push(c);
            }
        }
    }
    end + 1
}

/// One top-level declaration from `k`: up to its `;`, or a function body.
fn declaration(toks: &[Tok], k: usize, module: &str, file: &str, out: &mut Vec<Concept>) -> usize {
    let mut j = k;
    let mut first_paren: Option<usize> = None;
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    while j < toks.len() {
        match toks[j].t {
            T::Hash => break, // a directive inside a declaration: stop here
            T::Op(';') => break,
            T::Op('(') => {
                if first_paren.is_none() {
                    first_paren = Some(j);
                }
                j = close(toks, j);
            }
            T::Op('[') => j = close(toks, j),
            T::Op('{') => {
                let c = close(toks, j);
                // A function body: `name ( … ) {`, the parentheses closing just before.
                let is_function = first_paren.is_some_and(|p| {
                    let pc = close(toks, p);
                    pc + 1 == j
                        || (pc < j && toks[pc + 1..j].iter().all(|t| matches!(t.t, T::Name(_))))
                });
                if is_function && !toks[k..j].iter().any(|t| is_op(Some(t), '=')) {
                    return function(toks, k, first_paren.unwrap_or(j), j, c, module, file, out);
                }
                blocks.push((j, c));
                j = c;
            }
            _ => {}
        }
        j += 1;
    }
    let end = j.min(toks.len().saturating_sub(1));
    let words: Vec<&str> = toks[k..end].iter().filter_map(name).collect();
    let is_static = words.first() == Some(&"static") || words.contains(&"static");
    let line = |x: usize| toks.get(x).map_or(0, |t| t.line);
    let mut add = |n: &str, kind: Kind, sig: String, uses: Vec<String>, s: usize, e: usize| {
        let id = format!("{module}.{n}");
        if let Some(c) = out.iter_mut().find(|c| c.id == id) {
            // A prototype then its definition, or a forward declaration.
            if kind == Kind::Class || c.signature.ends_with(';') {
                c.start = line(s);
                c.end = line(e);
            }
            c.uses.extend(uses);
            return;
        }
        let mut c = Concept::new(&id, kind, file, line(s), line(e));
        c.parent = Some(module.to_string());
        c.signature = sig;
        c.uses = uses;
        c.public = !is_static;
        out.push(c);
    };
    let body_names = |from: usize, to: usize| -> Vec<String> {
        toks[from..to.min(toks.len())]
            .iter()
            .filter_map(name)
            .filter(|w| !KEYWORDS.contains(w))
            .map(String::from)
            .collect()
    };
    // `struct X {…}`, `enum X {…}`, `typedef struct X {…} Y;`
    for (x, w) in toks[k..end].iter().enumerate() {
        if matches!(name(w), Some("struct" | "union" | "enum")) {
            if let (Some(n), true) = (
                toks.get(k + x + 1).and_then(name),
                is_op(toks.get(k + x + 2), '{'),
            ) {
                let open = k + x + 2;
                let c = close(toks, open);
                add(
                    n,
                    Kind::Class,
                    format!("{} {n}", name(w).unwrap_or("")),
                    body_names(open, c),
                    k,
                    c,
                );
            }
            if name(w) == Some("enum") {
                // Its constants are global names too.
                if let Some(&(o, c)) = blocks.iter().find(|(o, _)| *o > k + x) {
                    let mut expect = true;
                    for t in &toks[o + 1..c] {
                        match &t.t {
                            T::Name(n) if expect => {
                                add(
                                    n,
                                    Kind::Attribute,
                                    format!("enum constant {n}"),
                                    vec![],
                                    o,
                                    c,
                                );
                                expect = false;
                            }
                            T::Op(',') => expect = true,
                            _ => {}
                        }
                    }
                }
            }
            break;
        }
    }
    let after_blocks = |x: usize| blocks.iter().all(|&(o, c)| x < o || x > c);
    if words.first() == Some(&"typedef") {
        // The typedef name: `(*NAME)` for a function pointer, else the last name.
        let n = match first_paren {
            Some(p) if is_op(toks.get(p + 1), '*') && after_blocks(p) => {
                toks.get(p + 2).and_then(name)
            }
            _ => toks[k..end]
                .iter()
                .enumerate()
                .rev()
                .filter(|(x, _)| after_blocks(k + x))
                .find_map(|(_, t)| name(t)),
        };
        if let Some(n) = n {
            add(
                n,
                Kind::Class,
                format!("typedef {n}"),
                body_names(k, end),
                k,
                end,
            );
        }
        return end + 1;
    }
    // A prototype `T name(…);` or a variable `T name = …;`.
    if let Some(p) =
        first_paren.filter(|&p| after_blocks(p) && !toks[k..p].iter().any(|t| is_op(Some(t), '=')))
    {
        if let Some(n) = toks.get(p.wrapping_sub(1)).and_then(name) {
            if !KEYWORDS.contains(&n) {
                let sig = format!("{};", render(&toks[k..end]));
                add(n, Kind::Function, sig, vec![], k, end);
            }
        }
        return end + 1;
    }
    let stop = (k..end)
        .find(|&x| is_op(toks.get(x), '=') || is_op(toks.get(x), '['))
        .unwrap_or(end);
    if let Some(n) = toks[k..stop].iter().rev().find_map(name) {
        // `struct x;` alone is a forward declaration, not a variable.
        let forward =
            words.len() == 2 && matches!(words[0], "struct" | "enum" | "union") && stop == end;
        if !KEYWORDS.contains(&n)
            && words.len() > 1
            && !forward
            && blocks.iter().all(|&(o, _)| o > stop)
        {
            add(
                n,
                Kind::Attribute,
                render(&toks[k..stop]),
                body_names(stop, end),
                k,
                end,
            );
        }
    }
    end + 1
}

#[allow(clippy::too_many_arguments)]
fn function(
    toks: &[Tok],
    k: usize,
    paren: usize,
    open: usize,
    end: usize,
    module: &str,
    file: &str,
    out: &mut Vec<Concept>,
) -> usize {
    let Some(n) = toks.get(paren.wrapping_sub(1)).and_then(name) else {
        return end + 1;
    };
    let id = format!("{module}.{n}");
    let mut uses = Vec::new();
    for x in paren..end {
        if let Some(w) = name(&toks[x]) {
            let member = is_op(toks.get(x.wrapping_sub(1)), '.')
                || (is_op(toks.get(x.wrapping_sub(1)), '>')
                    && is_op(toks.get(x.wrapping_sub(2)), '-'));
            if !member && !KEYWORDS.contains(&w) && w != n {
                uses.push(w.to_string());
            }
        }
    }
    let sig = render(&toks[k..open]);
    let is_static = toks[k..paren].iter().any(|t| name(t) == Some("static"));
    if let Some(c) = out.iter_mut().find(|c| c.id == id) {
        if c.signature.ends_with(';') || c.kind != Kind::Function {
            // A prototype, then its definition.
            c.start = toks[k].line;
            c.end = toks[end].line;
            c.signature = sig;
        } else {
            // A second definition, in another branch of `#if … #else`.
            c.also.push((toks[k].line, toks[end].line));
        }
        c.uses.extend(uses);
    } else {
        let mut c = Concept::new(&id, Kind::Function, file, toks[k].line, toks[end].line);
        c.parent = Some(module.to_string());
        c.signature = sig;
        c.uses = uses;
        c.public = !is_static;
        out.push(c);
    }
    end + 1
}

fn render(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match &t.t {
            T::Name(n) => {
                if s.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '*' || c == ',') {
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

    const SRC: &str = r#"#include "jv.h"
#define MAX_DEPTH 256

typedef struct jq_state jq_state;
typedef int (*cmp_fn)(const void *, const void *);

struct frame {
  int depth;
  jv value;
};

enum kind { K_NULL, K_TRUE = 3 };

static int counter = 0;
int jq_flags[4];
static const struct cfunction function_list[] = {{f_match, "match"}, {jv_equal, "eq"}};

int jv_equal(jv a, jv b);

/** Matches a regex.
 *
 * Details. */
static jv f_match(jq_state *jq, jv input) {
  struct frame f;
  f.depth = MAX_DEPTH;
  return jv_copy(input)->x;
}

int jv_equal(jv a, jv b)
{
  return f_match(0, a) == K_TRUE;
}
#ifndef HAVE_ONIG
static jv f_match(jq_state *jq, jv input) { return input; }
#endif
#ifdef WIN32
int umain(int argc, char* argv[]) {
#else
int main(int argc, char* argv[]) {
#endif
  return 0;
}
"#;

    #[test]
    fn declarations_and_uses() {
        let cs = scan(SRC, "src.builtin", "src/builtin.c");
        let ids: Vec<(&str, u32, u32)> =
            cs.iter().map(|c| (c.id.as_str(), c.start, c.end)).collect();
        assert_eq!(
            ids,
            [
                ("src.builtin", 1, 42),
                ("src.builtin.MAX_DEPTH", 2, 2),
                ("src.builtin.jq_state", 4, 4),
                ("src.builtin.cmp_fn", 5, 5),
                ("src.builtin.frame", 7, 10),
                ("src.builtin.kind", 12, 12),
                ("src.builtin.K_NULL", 12, 12),
                ("src.builtin.K_TRUE", 12, 12),
                ("src.builtin.counter", 14, 14),
                ("src.builtin.jq_flags", 15, 15),
                ("src.builtin.function_list", 16, 16),
                ("src.builtin.jv_equal", 29, 32),
                ("src.builtin.f_match", 23, 27),
                ("src.builtin.main", 39, 42),
            ]
        );
        let f = &cs[12];
        assert!(!f.public);
        assert_eq!(f.doc, "Matches a regex.");
        assert_eq!(f.also, [(34, 34)]);
        // Alternative heads for one body: the last branch is read.
        let main = cs.iter().find(|c| c.id == "src.builtin.main").unwrap();
        assert_eq!((main.start, main.end), (39, 42));
        assert!(!cs.iter().any(|c| c.id == "src.builtin.umain"));
        let table = cs
            .iter()
            .find(|c| c.id == "src.builtin.function_list")
            .unwrap();
        assert!(table.uses.contains(&"f_match".to_string()));
        assert_eq!(
            f.uses,
            [
                "MAX_DEPTH",
                "f",
                "frame",
                "input",
                "jq",
                "jq_state",
                "jv",
                "jv_copy"
            ]
        );
        assert_eq!(cs[11].uses, ["K_TRUE", "a", "b", "f_match", "jv"]);
        assert_eq!(module_name("src/jv.h"), "src.jv_h");
    }
}
