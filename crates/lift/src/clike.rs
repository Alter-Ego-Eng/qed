//! A tokenizer for C and Rust: names, punctuation, string and character
//! literals (skipped), comments (skipped), each token with its line.
//! Rust raw strings (`r#"…"#`), byte strings and lifetimes (`'a`) are
//! recognised; in C, preprocessor lines become one `Hash` token followed by
//! their words, ended by a `LineEnd` token.

#[derive(Debug, Clone, PartialEq)]
pub enum T {
    Name(String),
    Op(char),
    /// A string or character literal, with its text between the quotes
    /// (escapes kept as written; empty for raw strings).
    Lit(String),
    Num,
    /// `#` at the start of a C preprocessor line.
    Hash,
    /// The end of a C preprocessor line.
    LineEnd,
    /// A documentation comment of the item that follows (`///`, `/** */`),
    /// without its markers.
    Doc(String),
    /// A documentation comment of the enclosing item (`//!`, `/*! */`).
    InnerDoc(String),
}

#[derive(Debug, Clone)]
pub struct Tok {
    pub t: T,
    pub line: u32,
}

pub fn tokens(src: &str, rust: bool) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1u32);
    let mut in_pp = false; // inside a C preprocessor line
    let mut line_start = true;
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            if in_pp {
                out.push(Tok {
                    t: T::LineEnd,
                    line,
                });
                in_pp = false;
            }
            line += 1;
            i += 1;
            line_start = true;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        // Line continuation in a preprocessor line.
        if ch == '\\' && c.get(i + 1) == Some(&'\n') {
            i += 2;
            line += 1;
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            let s = i;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let text: String = c[s..i].iter().collect();
            let doc = |t: String| t.strip_prefix(' ').map(String::from).unwrap_or(t);
            if let Some(d) = text.strip_prefix("///").filter(|d| !d.starts_with('/')) {
                push_doc(&mut out, T::Doc(doc(d.to_string())), line);
            } else if let Some(d) = text.strip_prefix("//!") {
                push_doc(&mut out, T::InnerDoc(doc(d.to_string())), line);
            }
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            let mut depth = 1;
            let (s, start_line) = (i, line);
            i += 2;
            while i < c.len() && depth > 0 {
                if c[i] == '\n' {
                    line += 1;
                }
                if rust && c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let text: String = c[s..i.min(c.len())].iter().collect();
            let body = |t: &str| -> String {
                t.trim_end_matches("*/")
                    .lines()
                    .map(|l| l.trim().trim_start_matches('*').trim())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            if let Some(d) = text
                .strip_prefix("/**")
                .filter(|d| !d.starts_with('*') && !d.starts_with('/'))
            {
                out.push(Tok {
                    t: T::Doc(body(d)),
                    line: start_line,
                });
            } else if let Some(d) = text.strip_prefix("/*!") {
                out.push(Tok {
                    t: T::InnerDoc(body(d)),
                    line: start_line,
                });
            }
            continue;
        }
        let first_on_line = line_start;
        line_start = false;
        if !rust && ch == '#' && first_on_line {
            out.push(Tok { t: T::Hash, line });
            in_pp = true;
            i += 1;
            continue;
        }
        // C++ raw strings: R"delim(…)delim".
        // (A token starts here, so `R` is not the end of a longer name.)
        if !rust && ch == 'R' && c.get(i + 1) == Some(&'"') {
            let mut j = i + 2;
            let mut delim = String::new();
            while j < c.len() && c[j] != '(' && delim.len() < 16 {
                delim.push(c[j]);
                j += 1;
            }
            let close_seq: Vec<char> = format!("){delim}\"").chars().collect();
            let start_line = line;
            j += 1;
            while j < c.len() && c[j..].iter().take(close_seq.len()).ne(close_seq.iter()) {
                if c[j] == '\n' {
                    line += 1;
                }
                j += 1;
            }
            out.push(Tok {
                t: T::Lit(String::new()),
                line: start_line,
            });
            i = (j + close_seq.len()).min(c.len());
            continue;
        }
        // Rust raw strings: r"…", r#"…"#, br#"…"#.
        if rust && (ch == 'r' || (ch == 'b' && c.get(i + 1) == Some(&'r'))) {
            let mut j = if ch == 'b' { i + 2 } else { i + 1 };
            let mut hashes = 0;
            while c.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if c.get(j) == Some(&'"') && (hashes > 0 || j == i + 1 || (ch == 'b' && j == i + 2)) {
                j += 1;
                loop {
                    if j >= c.len() {
                        break;
                    }
                    if c[j] == '\n' {
                        line += 1;
                    }
                    if c[j] == '"' && (0..hashes).all(|k| c.get(j + 1 + k) == Some(&'#')) {
                        j += 1 + hashes;
                        break;
                    }
                    j += 1;
                }
                out.push(Tok {
                    t: T::Lit(String::new()),
                    line,
                });
                i = j;
                continue;
            }
        }
        if ch == '"' || (rust && ch == 'b' && c.get(i + 1) == Some(&'"')) {
            let start_line = line;
            let mut j = if ch == 'b' { i + 2 } else { i + 1 };
            let from = j;
            while j < c.len() && c[j] != '"' {
                if c[j] == '\\' {
                    j += 1;
                }
                if c.get(j) == Some(&'\n') {
                    line += 1;
                }
                j += 1;
            }
            out.push(Tok {
                t: T::Lit(c[from..j.min(c.len())].iter().collect()),
                line: start_line,
            });
            i = j + 1;
            continue;
        }
        // Go raw strings and JavaScript template literals: `…`, over lines.
        if ch == '`' && !rust {
            let mut j = i + 1;
            while j < c.len() && c[j] != '`' {
                if c[j] == '\n' {
                    line += 1;
                }
                j += 1;
            }
            out.push(Tok {
                t: T::Lit(c[(i + 1).min(c.len())..j.min(c.len())].iter().collect()),
                line,
            });
            i = j + 1;
            continue;
        }
        if ch == '\'' {
            // Rust lifetime or label: 'a not followed by a closing quote.
            if rust {
                let mut j = i + 1;
                while j < c.len() && (c[j].is_alphanumeric() || c[j] == '_') {
                    j += 1;
                }
                if j > i + 1 && c.get(j) != Some(&'\'') {
                    i = j;
                    continue;
                }
            }
            let mut j = i + 1;
            while j < c.len() && c[j] != '\'' && c[j] != '\n' {
                if c[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            out.push(Tok {
                t: T::Lit(c[(i + 1).min(c.len())..j.min(c.len())].iter().collect()),
                line,
            });
            i = j + 1;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok {
                t: T::Name(c[s..i].iter().collect()),
                line,
            });
            continue;
        }
        if ch.is_ascii_digit() {
            while i < c.len()
                && (c[i].is_alphanumeric()
                    || c[i] == '_'
                    || (c[i] == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit))
                    || (!rust
                        && c[i] == '\''
                        && c.get(i + 1).is_some_and(char::is_ascii_alphanumeric)))
            {
                i += 1;
            }
            out.push(Tok { t: T::Num, line });
            continue;
        }
        out.push(Tok { t: T::Op(ch), line });
        i += 1;
    }
    if in_pp {
        out.push(Tok {
            t: T::LineEnd,
            line,
        });
    }
    if rust { out } else { alternatives(out) }
}

/// Conditional branches that open or close braces the same way
/// (`#ifdef WIN32 int umain(…) { #else int main(…) { #endif`) are
/// alternatives for one body: only the last branch is kept, or braces would
/// not match. Branches that leave braces balanced are all kept.
fn alternatives(toks: Vec<Tok>) -> Vec<Tok> {
    struct Frame {
        start_depth: i32,
        /// Each branch: its first token and its change of brace depth.
        branches: Vec<(usize, i32)>,
    }
    let directive = |k: usize| -> Option<&str> {
        match (&toks[k].t, toks.get(k + 1).map(|t| &t.t)) {
            (T::Hash, Some(T::Name(n))) => Some(n.as_str()),
            _ => None,
        }
    };
    let mut drop = vec![false; toks.len()];
    let mut stack: Vec<Frame> = Vec::new();
    let mut depth = 0i32;
    for (k, tok) in toks.iter().enumerate() {
        match directive(k) {
            Some("if" | "ifdef" | "ifndef") => stack.push(Frame {
                start_depth: depth,
                branches: vec![(k, 0)],
            }),
            Some("elif" | "else") => {
                if let Some(f) = stack.last_mut() {
                    if let Some(b) = f.branches.last_mut() {
                        b.1 = depth - f.start_depth;
                    }
                    f.branches.push((k, 0));
                    depth = f.start_depth;
                }
            }
            Some("endif") => {
                if let Some(mut f) = stack.pop() {
                    if let Some(b) = f.branches.last_mut() {
                        b.1 = depth - f.start_depth;
                    }
                    let first = f.branches[0].1;
                    let alternative = f.branches.len() > 1
                        && first != 0
                        && f.branches.iter().all(|b| b.1 == first);
                    if alternative {
                        let last = f.branches[f.branches.len() - 1].0;
                        for d in drop.iter_mut().take(last).skip(f.branches[0].0) {
                            *d = true;
                        }
                    }
                    // Braces as the first branch leaves them (the same for alternatives).
                    depth = f.start_depth + first;
                }
            }
            _ => match tok.t {
                T::Op('{') => depth += 1,
                T::Op('}') => depth -= 1,
                _ => {}
            },
        }
    }
    toks.into_iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(t, _)| t)
        .collect()
}

/// Consecutive `///` lines make one comment.
fn push_doc(out: &mut Vec<Tok>, t: T, line: u32) {
    if let Some(last) = out.last_mut() {
        match (&mut last.t, &t) {
            (T::Doc(a), T::Doc(b)) | (T::InnerDoc(a), T::InnerDoc(b)) if last.line + 1 == line => {
                a.push('\n');
                a.push_str(b);
                last.line = line;
                return;
            }
            _ => {}
        }
    }
    out.push(Tok { t, line });
}

/// The index of the token closing the bracket at `open` (`{`, `(`, `[`).
pub fn close(toks: &[Tok], open: usize) -> usize {
    let mut depth = 0i32;
    for (k, t) in toks.iter().enumerate().skip(open) {
        match t.t {
            T::Op('{' | '(' | '[') => depth += 1,
            T::Op('}' | ')' | ']') => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    toks.len().saturating_sub(1)
}

pub fn name(t: &Tok) -> Option<&str> {
    match &t.t {
        T::Name(n) => Some(n),
        _ => None,
    }
}

pub fn is_op(t: Option<&Tok>, c: char) -> bool {
    matches!(t, Some(Tok { t: T::Op(x), .. }) if *x == c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_comments_and_lifetimes() {
        let src =
            "fn f<'a>(x: &'a str) -> char { /* a /* nested */ */ let s = r#\"}\"#; 'x' } // }\n";
        let names: Vec<String> = tokens(src, true)
            .iter()
            .filter_map(|t| name(t).map(String::from))
            .collect();
        assert_eq!(names, ["fn", "f", "x", "str", "char", "let", "s"]);
        let t = tokens(src, true);
        let open = t.iter().position(|t| t.t == T::Op('{')).unwrap();
        assert_eq!(t[close(&t, open)].t, T::Op('}'));
        let c = tokens(
            "#include \"a.h\"\n#define N 3\nint f(void) { return 'x'; }\n",
            false,
        );
        assert_eq!(c[0].t, T::Hash);
        assert!(c.iter().filter(|t| t.t == T::LineEnd).count() == 2);
    }
}
