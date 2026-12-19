//! The tokens of a Rust source.

use crate::c::{Error, Result, Tk, Tok};

use super::err;

const OPS3: [&str; 4] = ["..=", "...", "<<=", ">>="];
const OPS2: [&str; 17] = [
    "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "..", "^=",
    "|=",
];

/// The tokens of a Rust source: comments dropped, strings, characters and
/// lifetimes read as one token each, numbers without `_` or a type suffix.
pub fn tokens(src: &str) -> Result<Vec<Tk>> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1u32);
    let push = |out: &mut Vec<Tk>, t: Tok, line: u32| out.push(Tk { t, line });
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && c.get(i + 1) == Some(&'*') {
            let mut depth = 0;
            while i < c.len() {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == '"'
            || (ch == 'b' && c.get(i + 1) == Some(&'"'))
            || (matches!(ch, 'r' | 'b') && matches!(c.get(i + 1), Some('#' | '"')) && {
                let mut j = i + 1;
                if ch == 'b' && c.get(j) == Some(&'r') {
                    j += 1;
                }
                while c.get(j) == Some(&'#') {
                    j += 1;
                }
                c.get(j) == Some(&'"')
            })
        {
            let start = line;
            // Raw strings end at `"` and as many `#` as they began with.
            let raw = ch == 'r' || (ch == 'b' && c.get(i + 1) == Some(&'r'));
            if raw {
                while c[i] != '#' && c[i] != '"' {
                    i += 1;
                }
                let mut hashes = 0;
                while c[i] == '#' {
                    hashes += 1;
                    i += 1;
                }
                i += 1;
                loop {
                    if i >= c.len() {
                        return err(start, "a string that does not end");
                    }
                    if c[i] == '"' && (0..hashes).all(|k| c.get(i + 1 + k) == Some(&'#')) {
                        i += 1 + hashes;
                        break;
                    }
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            } else {
                i += if ch == 'b' { 2 } else { 1 };
                loop {
                    match c.get(i) {
                        None => return err(start, "a string that does not end"),
                        Some('\\') => i += 2,
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some('\n') => {
                            line += 1;
                            i += 1;
                        }
                        Some(_) => i += 1,
                    }
                }
            }
            push(&mut out, Tok::Str, start);
        } else if ch == '\'' || (ch == 'b' && c.get(i + 1) == Some(&'\'')) {
            let j = if ch == 'b' { i + 1 } else { i };
            // A character (`'a'`, `'\n'`) or a lifetime (`'a`).
            if c.get(j + 1) == Some(&'\\') {
                let mut k = j + 2;
                while k < c.len() && c[k] != '\'' {
                    k += 1;
                }
                i = k + 1;
                push(&mut out, Tok::Str, line);
            } else if c.get(j + 2) == Some(&'\'') {
                i = j + 3;
                push(&mut out, Tok::Str, line);
            } else {
                let mut k = j + 1;
                while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                    k += 1;
                }
                i = k;
                push(&mut out, Tok::Op("'".into()), line);
            }
        } else if ch.is_ascii_digit() {
            let mut k = i;
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                k += 1;
            }
            // A decimal point followed by a digit makes a float.
            if c.get(k) == Some(&'.') && c.get(k + 1).is_some_and(char::is_ascii_digit) {
                return err(line, "a floating-point number: not lifted");
            }
            let text: String = c[i..k].iter().filter(|x| **x != '_').collect();
            let (digits, radix) = if let Some(h) = text.strip_prefix("0x") {
                (h.to_string(), 16)
            } else if let Some(b) = text.strip_prefix("0b") {
                (b.to_string(), 2)
            } else if let Some(o) = text.strip_prefix("0o") {
                (o.to_string(), 8)
            } else {
                (text.clone(), 10)
            };
            let digits: String = digits.chars().take_while(|x| x.is_digit(radix)).collect();
            let suffix: String = text
                .chars()
                .skip(if radix == 10 { 0 } else { 2 } + digits.len())
                .collect();
            if radix == 10 && suffix.starts_with('f') {
                return err(line, "a floating-point number: not lifted");
            }
            let n = i64::from_str_radix(&digits, radix).map_err(|_| Error {
                line,
                message: format!("the number {text} does not fit 64 bits"),
            })?;
            push(&mut out, Tok::Num(n), line);
            i = k;
        } else if ch.is_alphabetic() || ch == '_' {
            let mut k = i;
            while k < c.len() && (c[k].is_alphanumeric() || c[k] == '_') {
                k += 1;
            }
            let mut word: String = c[i..k].iter().collect();
            // `r#match` is the name `match`.
            if word == "r" && c.get(k) == Some(&'#') {
                let mut m = k + 1;
                while m < c.len() && (c[m].is_alphanumeric() || c[m] == '_') {
                    m += 1;
                }
                word = c[k + 1..m].iter().collect();
                k = m;
            }
            push(&mut out, Tok::Id(word), line);
            i = k;
        } else {
            let rest: String = c[i..(i + 3).min(c.len())].iter().collect();
            let op = OPS3
                .iter()
                .find(|o| rest.starts_with(**o))
                .or_else(|| OPS2.iter().find(|o| rest.starts_with(**o)))
                .map_or_else(|| ch.to_string(), |o| (*o).to_string());
            i += op.chars().count();
            push(&mut out, Tok::Op(op), line);
        }
    }
    Ok(out)
}
