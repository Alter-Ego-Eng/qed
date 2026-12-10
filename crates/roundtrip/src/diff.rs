//! Line and token differences between generated files and edited ones.

use std::collections::BTreeMap;

/// Generated or edited files, by path relative to the output directory.
pub type Files = BTreeMap<String, String>;

/// One region where an edited file differs from the generated one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub file: String,
    /// First differing line in the generated file (1-based).
    pub old_line: usize,
    pub old: Vec<String>,
    /// First differing line in the edited file (1-based).
    pub new_line: usize,
    pub new: Vec<String>,
}

impl Hunk {
    /// The tokens that differ, with the common tokens at both ends removed:
    /// `(old, new, tokens before, tokens after)` in the edited text.
    pub fn changed(&self) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
        let o = tokens(&self.old.join("\n"));
        let n = tokens(&self.new.join("\n"));
        let p = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
        let max_s = o.len().min(n.len()) - p;
        let s = o
            .iter()
            .rev()
            .zip(n.iter().rev())
            .take(max_s)
            .take_while(|(a, b)| a == b)
            .count();
        (
            o[p..o.len() - s].to_vec(),
            n[p..n.len() - s].to_vec(),
            n[..p].to_vec(),
            n[n.len() - s..].to_vec(),
        )
    }

    /// How far apart the two sides are: the differing tokens, at least 1
    /// (a change of spacing alone still counts).
    pub fn cost(&self) -> usize {
        let (o, n, _, _) = self.changed();
        (o.len() + n.len()).max(1)
    }
}

/// Every hunk between the generated files and the edited ones, by file
/// then by line. A file on one side only is one hunk of the whole file.
pub fn hunks(generated: &Files, edited: &Files) -> Vec<Hunk> {
    let mut out = Vec::new();
    let paths: std::collections::BTreeSet<&String> =
        generated.keys().chain(edited.keys()).collect();
    for path in paths {
        let a = generated.get(path).map_or("", String::as_str);
        let b = edited.get(path).map_or("", String::as_str);
        if a != b {
            file_hunks(path, a, b, &mut out);
        }
    }
    out
}

/// The distance between generated and edited files: the sum of the hunk
/// costs, 0 exactly when they are equal.
pub fn distance(generated: &Files, edited: &Files) -> usize {
    hunks(generated, edited).iter().map(Hunk::cost).sum()
}

/// Above this many cells the middle of a file is one hunk.
const MAX_CELLS: usize = 4_000_000;

fn file_hunks(path: &str, a: &str, b: &str, out: &mut Vec<Hunk>) {
    let a: Vec<&str> = a.lines().collect();
    let b: Vec<&str> = b.lines().collect();
    let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let max_s = a.len().min(b.len()) - p;
    let s = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(max_s)
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[p..a.len() - s], &b[p..b.len() - s]);
    let push = |out: &mut Vec<Hunk>, i0: usize, i1: usize, j0: usize, j1: usize| {
        out.push(Hunk {
            file: path.to_string(),
            old_line: p + i0 + 1,
            old: am[i0..i1].iter().map(|l| l.to_string()).collect(),
            new_line: p + j0 + 1,
            new: bm[j0..j1].iter().map(|l| l.to_string()).collect(),
        });
    };
    if am.is_empty() && bm.is_empty() {
        // Only a final newline differs.
        push(out, 0, 0, 0, 0);
        return;
    }
    let (n, m) = (am.len(), bm.len());
    if (n + 1) * (m + 1) > MAX_CELLS {
        push(out, 0, n, 0, m);
        return;
    }
    // Longest common subsequence of lines, from the end.
    let w = m + 1;
    let mut t = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i * w + j] = if am[i] == bm[j] {
                t[(i + 1) * w + j + 1] + 1
            } else {
                t[(i + 1) * w + j].max(t[i * w + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let (mut hi, mut hj) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && am[i] == bm[j] {
            if (hi, hj) != (i, j) {
                push(out, hi, i, hj, j);
            }
            i += 1;
            j += 1;
            (hi, hj) = (i, j);
        } else if j < m && (i == n || t[i * w + j + 1] >= t[(i + 1) * w + j]) {
            j += 1;
        } else {
            i += 1;
        }
    }
    if (hi, hj) != (n, m) {
        push(out, hi, n, hj, m);
    }
}

/// Code tokens: words (identifiers and numbers), two-character operators,
/// and single characters; spacing is not a token.
pub fn tokens(s: &str) -> Vec<String> {
    spans(s)
        .into_iter()
        .map(|(a, b)| s[a..b].to_string())
        .collect()
}

/// The byte spans of the tokens of a text.
pub fn spans(s: &str) -> Vec<(usize, usize)> {
    const OPS: [&str; 12] = [
        "<=", ">=", "==", "!=", "&&", "||", "->", "::", "<<", ">>", "+=", "-=",
    ];
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let end = |k: usize| chars.get(k).map_or(s.len(), |c| c.0);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut k = 0;
    while k < chars.len() {
        let (at, c) = chars[k];
        if c.is_whitespace() {
            k += 1;
        } else if word(c) {
            let mut e = k + 1;
            while e < chars.len() {
                let d = chars[e].1;
                // A decimal point inside a number belongs to it.
                let point = d == '.'
                    && c.is_ascii_digit()
                    && chars.get(e + 1).is_some_and(|n| n.1.is_ascii_digit());
                if word(d) || point {
                    e += 1;
                } else {
                    break;
                }
            }
            out.push((at, end(e)));
            k = e;
        } else if OPS.iter().any(|op| s[at..].starts_with(op)) {
            out.push((at, at + 2));
            k += 2;
        } else {
            out.push((at, end(k + 1)));
            k += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(text: &str) -> Files {
        Files::from([("a.c".to_string(), text.to_string())])
    }

    #[test]
    fn equal_files_have_no_hunk() {
        assert!(hunks(&files("x\ny\n"), &files("x\ny\n")).is_empty());
        assert_eq!(distance(&files("x"), &files("x")), 0);
    }

    #[test]
    fn hunks_are_separate_and_located() {
        let a = "a\nb <= 4900\nc\nd\ne\nf < 9\ng\n";
        let b = "a\nb <= 4800\nc\nd\ne\nf <= 9\ng\n";
        let h = hunks(&files(a), &files(b));
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].old_line, h[0].new_line), (2, 2));
        assert_eq!(h[1].old_line, 6);
        let (o, n, before, _) = h[0].changed();
        assert_eq!((o, n), (vec!["4900".to_string()], vec!["4800".to_string()]));
        assert_eq!(before, vec!["b", "<="]);
        let (o, n, _, after) = h[1].changed();
        assert_eq!((o, n), (vec!["<".to_string()], vec!["<=".to_string()]));
        assert_eq!(after, vec!["9"]);
    }

    #[test]
    fn spacing_alone_costs_one() {
        assert_eq!(distance(&files("a  b\n"), &files("a b\n")), 1);
    }

    #[test]
    fn decimals_are_one_token() {
        assert_eq!(tokens("x = 12.5;"), vec!["x", "=", "12.5", ";"]);
        assert_eq!(tokens("a.b"), vec!["a", ".", "b"]);
    }
}
