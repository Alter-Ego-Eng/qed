//! Deterministic retrieval: which files an issue text is about.
//!
//! Okapi BM25 over the words of each source file's concepts (identifiers
//! split at underscores and case changes, signatures, first docstring
//! paragraphs, the path), plus a bonus for identifiers the text names
//! exactly (`QuerySet.bulk_create`, `bulk_create`). Fixed parameters, no
//! learning: the same graph and text always give the same ranking.

use crate::Graph;
use std::collections::{BTreeMap, BTreeSet};

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// Added per identifier of the file that the text names exactly.
const EXACT: f64 = 2.0;

/// Lowercase words of a text, identifiers split into their parts.
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if raw.is_empty() {
            continue;
        }
        let mut cur = String::new();
        let mut prev_lower = false;
        for c in raw.chars() {
            if c == '_' || (c.is_uppercase() && prev_lower) {
                if cur.len() > 1 {
                    out.push(cur.to_lowercase());
                }
                cur.clear();
            }
            if c != '_' {
                cur.push(c);
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
        }
        if cur.len() > 1 {
            out.push(cur.to_lowercase());
        }
    }
    out.retain(|w| !STOP.contains(&w.as_str()));
    out
}

const STOP: [&str; 40] = [
    "the", "and", "is", "in", "to", "of", "it", "that", "this", "for", "be", "on", "with", "as",
    "an", "are", "not", "or", "but", "if", "by", "at", "from", "self", "none", "true", "false",
    "def", "return", "class", "import", "py", "we", "can", "when", "should", "would", "which",
    "there", "was",
];

/// Identifiers a text names: words with an underscore, a dot or an inner
/// capital (code-like), split at dots into their last parts too.
fn identifiers(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for raw in text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')) {
        let raw = raw.trim_matches('.');
        let codey =
            raw.contains('_') || raw.contains('.') || raw.chars().skip(1).any(char::is_uppercase);
        if !codey || raw.len() < 3 {
            continue;
        }
        for part in raw.split('.') {
            if part.len() >= 3 {
                out.insert(part.to_string());
            }
        }
    }
    out
}

/// A file as a document: term frequencies, length, the names it declares.
type Doc = (BTreeMap<String, u32>, u32, BTreeSet<String>);

pub fn rank(g: &Graph, text: &str) -> Vec<(String, f64)> {
    let mut docs: BTreeMap<String, Doc> = BTreeMap::new();
    for (file, ids) in &g.by_file {
        if Graph::is_test_file(file) {
            continue;
        }
        let mut tf = BTreeMap::new();
        let mut len = 0;
        let mut names = BTreeSet::new();
        let mut add = |s: &str, tf: &mut BTreeMap<String, u32>| {
            for w in words(s) {
                *tf.entry(w).or_insert(0) += 1;
                len += 1;
            }
        };
        add(file, &mut tf);
        for id in ids {
            let Some(c) = g.concepts.get(id) else {
                continue;
            };
            let name = c.id.rsplit('.').next().unwrap_or("");
            names.insert(name.to_string());
            add(name, &mut tf);
            add(&c.doc, &mut tf);
        }
        docs.insert(file.clone(), (tf, len, names));
    }
    let n = docs.len().max(1) as f64;
    let avg = docs.values().map(|d| d.1 as f64).sum::<f64>() / n;
    let mut df: BTreeMap<&str, u32> = BTreeMap::new();
    for (tf, _, _) in docs.values() {
        for w in tf.keys() {
            *df.entry(w.as_str()).or_insert(0) += 1;
        }
    }
    let query: BTreeSet<String> = words(text).into_iter().collect();
    let named = identifiers(text);
    let mut scores: Vec<(String, f64)> = docs
        .iter()
        .map(|(file, (tf, len, names))| {
            let mut s = 0.0;
            for q in &query {
                let (Some(&f), Some(&d)) = (tf.get(q), df.get(q.as_str())) else {
                    continue;
                };
                let idf = ((n - d as f64 + 0.5) / (d as f64 + 0.5) + 1.0).ln();
                let f = f as f64;
                s += idf * f * (K1 + 1.0) / (f + K1 * (1.0 - B + B * *len as f64 / avg.max(1.0)));
            }
            s += EXACT * named.iter().filter(|i| names.contains(*i)).count() as f64;
            (file.clone(), s)
        })
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scores
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_split_into_words() {
        assert_eq!(
            words("QuerySet.bulk_create fails"),
            ["query", "set", "bulk", "create", "fails"]
        );
        assert!(identifiers("Calling QuerySet.bulk_create() with x").contains("bulk_create"));
    }
}
