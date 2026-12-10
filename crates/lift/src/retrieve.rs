//! Deterministic retrieval: which files an issue text is about.
//!
//! Okapi BM25 over the words of each source file's concepts (identifiers
//! split at underscores and case changes, signatures, first docstring
//! paragraphs, the path), plus bonuses for what the text names exactly:
//! a file path (as in a traceback), a qualified name that ends a concept's
//! (`QuerySet.bulk_create`, `django.db.models.Q`), and identifiers the file
//! declares, weighted by how rare they are; a capitalised name of the text
//! that is a file's stem (`<Rating />`). Files in directories of examples,
//! documentation, benchmarks and scripts count half. Fixed parameters, no
//! learning:
//! the same graph and text always give the same ranking.

use crate::{Graph, Language};
use std::collections::{BTreeMap, BTreeSet};

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// Added per identifier of the file that the text names exactly, times
/// the identifier's rarity across files.
const EXACT: f64 = 1.0;
/// Added when the text names the file's path (a traceback line).
const PATH: f64 = 10.0;
/// Added per qualified name (two parts or more) of the text that ends the
/// name of one of the file's concepts.
const QUALIFIED: f64 = 6.0;
/// Added when the text names the file's stem as written (`<Rating />`,
/// `[Link]`, `QuerySet`), times the stem's rarity across files.
const STEM: f64 = 3.0;
/// The weight of a file in a directory of examples, documentation,
/// benchmarks or scripts: code about the codebase, rarely what an issue
/// is about.
const SECONDARY: f64 = 0.5;

/// Directories of code about the codebase rather than of it.
const SECONDARY_DIRS: [&str; 12] = [
    "examples",
    "example",
    "docs",
    "doc",
    "demo",
    "demos",
    "benchmark",
    "benchmarks",
    "bench",
    "scripts",
    "samples",
    "sample",
];

fn secondary(file: &str) -> bool {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    parts.iter().any(|d| SECONDARY_DIRS.contains(d))
}

/// A file's stem: its name without extensions (`Rating.d.ts`: `Rating`).
fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.split('.').next().unwrap_or(name)
}

/// Names of a text as written that may be a file's stem: words of three
/// letters or more that start with a capital, as components and classes
/// are named (`Rating`, `QuerySet`). Lower-case names are left out: in C,
/// Go, Rust and Python they named files less reliably than they misled
/// (development split, 2026-12-10).
fn stems(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| w.len() >= 3 && w.chars().next().is_some_and(char::is_uppercase))
        .map(String::from)
        .collect()
}

/// Source file paths a text names (`django/db/models/query.py`,
/// `pkg/cmd/pr/create.go`), without a leading directory outside the codebase.
fn paths(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_alphanumeric() || "_/.-".contains(c)))
        .filter(|w| Language::source(w) && w.contains('.') && w.len() > 3)
        .map(|w| w.trim_start_matches(['.', '/']).to_string())
        .collect()
}

/// Qualified names a text names: two parts or more, joined by dots.
fn qualified(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .map(|w| w.trim_matches('.'))
        .filter(|w| {
            w.contains('.')
                && !Language::source(w)
                && w.split('.')
                    .all(|p| !p.is_empty() && !p.chars().next().is_some_and(|c| c.is_ascii_digit()))
        })
        .map(String::from)
        .collect()
}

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
    let named_paths = paths(text);
    let named_qualified = qualified(text);
    let named_stems = stems(text);
    let mut stem_df: BTreeMap<&str, u32> = BTreeMap::new();
    for file in docs.keys() {
        *stem_df.entry(stem(file)).or_insert(0) += 1;
    }
    let mut name_df: BTreeMap<&str, u32> = BTreeMap::new();
    for (_, _, names) in docs.values() {
        for nm in names {
            *name_df.entry(nm.as_str()).or_insert(0) += 1;
        }
    }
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
            for i in named.iter().filter(|i| names.contains(*i)) {
                let d = name_df.get(i.as_str()).copied().unwrap_or(1) as f64;
                s += EXACT * (1.0 + n / d).ln();
            }
            if named_paths
                .iter()
                .any(|p| file.ends_with(p.as_str()) || p.ends_with(file.as_str()))
            {
                s += PATH;
            }
            for q in &named_qualified {
                let suffix = format!(".{q}");
                if g.in_file(file)
                    .any(|c| c.id == *q || c.id.ends_with(&suffix))
                {
                    s += QUALIFIED;
                }
            }
            if named_stems.contains(stem(file)) {
                let d = stem_df.get(stem(file)).copied().unwrap_or(1) as f64;
                s += STEM * (1.0 + n / d).ln();
            }
            if secondary(file) {
                s *= SECONDARY;
            }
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
    fn stems_and_secondary_directories() {
        assert_eq!(
            stem("packages/mui-material/src/Rating/Rating.d.ts"),
            "Rating"
        );
        let s = stems("Can't position icons in <Rating /> (the rating_icon)");
        assert!(s.contains("Rating") && !s.contains("rating_icon"));
        assert!(secondary("examples/vite/src/App.tsx"));
        assert!(secondary("docs/data/material/Demo.js"));
        assert!(!secondary("packages/docs-utils.js"));
        assert!(!secondary("src/docs.rs"));
    }

    #[test]
    fn identifiers_split_into_words() {
        assert_eq!(
            words("QuerySet.bulk_create fails"),
            ["query", "set", "bulk", "create", "fails"]
        );
        assert!(identifiers("Calling QuerySet.bulk_create() with x").contains("bulk_create"));
        let tb =
            "File \"/usr/lib/python3/site-packages/django/db/models/query.py\", line 3, in get";
        assert!(paths(tb).contains("usr/lib/python3/site-packages/django/db/models/query.py"));
        assert_eq!(
            qualified("see django.db.models.Q and v1.2 or x."),
            ["django.db.models.Q".to_string()].into()
        );
    }
}
