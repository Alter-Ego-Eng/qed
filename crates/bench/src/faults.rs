//! `qed-bench faults`: a fault-injection benchmark that needs no LLM.
//!
//! Known faults are injected into the example models, deterministically
//! (a seeded generator), each on its own line: misspelled names at the places
//! they are used (states, attributes, enumeration values, types, operations)
//! and dropped keywords. For each sample it measures:
//!
//! - how many of the faults the first report shows (one pass);
//! - whether `qed fix` alone restores the model (the same IR), and whether it
//!   ever "fixes" a fault into another valid but different model;
//! - the rounds a perfect repairer needs, which repairs exactly the faults
//!   the report points at: with every problem at once, with the first
//!   problem only (as a reader that stops at the first error), and after
//!   `qed fix`.
//!
//! The repairer is an oracle (it knows the original lines), so the rounds
//! measure the reports, not a model's skill.

use std::collections::BTreeSet;

use qed_model::ir::Model;
use qed_model::tuml::{self, fix, names};
use serde::Serialize;
use serde_json::{Value, json};

/// A small deterministic generator (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Where a fault can go: a name used on a line, or a keyword.
#[derive(Clone)]
struct Site {
    line: usize,
    start: usize,
    word: String,
    kind: &'static str,
}

const KEYWORDS: &[&str] = &["becomes", "then", "initially", "for"];

/// The names a model declares, as written: (name, kind).
fn declared(m: &Model) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for e in &m.enums {
        out.push((e.name.clone(), "type"));
        for l in &e.literals {
            out.push((l.name.clone(), "value"));
        }
    }
    for c in &m.classes {
        out.push((c.name.clone(), "type"));
        for a in &c.attrs {
            out.push((names::words(&a.name), "attribute"));
        }
        if let Some(sm) = &c.statemachine {
            for s in &sm.states {
                out.push((s.name.clone(), "state"));
            }
        }
    }
    for o in &m.operations {
        out.push((names::words(&o.name), "operation"));
    }
    // Longest first, so "alarm count" is found before "alarm".
    out.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    out
}

/// A line that declares names rather than using them.
fn declares(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('>')
        || t.starts_with("- states:")
        || t.starts_with("Model ")
        || t.starts_with("State machine ")
        || t.starts_with("Association ")
        || (t.starts_with("A ") || t.starts_with("An ")) && t.ends_with("has:")
        || t.contains(" is one of:")
        || t.starts_with("Operation ")
        // An attribute's own line declares its name (its type is a use).
        || line.starts_with("  - ") && !line.starts_with("    ") && t.contains(':') && !t.starts_with("- on ")
}

fn is_word_char(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

/// Every place a declared name is used, and every keyword.
fn sites(text: &str, m: &Model) -> Vec<Site> {
    let names = declared(m);
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let bytes = line.as_bytes();
        let mut taken = vec![false; bytes.len()];
        let t = line.trim_start();
        let attr_line = line.starts_with("  - ")
            && !t.starts_with("- on ")
            && !t.starts_with("- states:")
            && t.contains(':');
        for (name, kind) in &names {
            // On an attribute's line, only its type (after the colon) is a use.
            let from = if attr_line && declares(line) {
                line.find(':').map_or(bytes.len(), |i| i + 1)
            } else if declares(line) {
                continue;
            } else {
                0
            };
            let mut i = from;
            while let Some(p) = line[i..].find(name.as_str()) {
                let s = i + p;
                let e = s + name.len();
                let bounded = (s == 0 || !is_word_char(bytes[s - 1]))
                    && (e == bytes.len() || !is_word_char(bytes[e]));
                if bounded && !taken[s..e].iter().any(|t| *t) {
                    taken[s..e].iter_mut().for_each(|t| *t = true);
                    out.push(Site {
                        line: n,
                        start: s,
                        word: name.clone(),
                        kind,
                    });
                }
                i = e;
            }
        }
        if !declares(line) || attr_line {
            for k in KEYWORDS {
                let mut i = 0;
                while let Some(p) = line[i..].find(&format!(" {k} ")) {
                    let s = i + p + 1;
                    if !taken[s] {
                        out.push(Site {
                            line: n,
                            start: s,
                            word: (*k).to_string(),
                            kind: "keyword",
                        });
                    }
                    i = s + k.len();
                }
            }
        }
    }
    out
}

/// A misspelling of `w`: a letter dropped, doubled, swapped with the next,
/// or replaced.
fn misspell(w: &str, rng: &mut Rng) -> String {
    let c: Vec<char> = w.chars().collect();
    // Change a letter inside a word, not a space.
    let letters: Vec<usize> = (0..c.len()).filter(|&i| c[i].is_alphanumeric()).collect();
    let i = letters[rng.below(letters.len())];
    let mut out = c.clone();
    match rng.below(4) {
        0 if c.len() > 2 => {
            out.remove(i);
        }
        1 => out.insert(i, c[i]),
        2 if i + 1 < c.len() && c[i + 1].is_alphanumeric() && c[i] != c[i + 1] => {
            out.swap(i, i + 1);
        }
        _ => {
            let pool = "aeiourstnl";
            let p: Vec<char> = pool
                .chars()
                .filter(|x| *x != c[i].to_ascii_lowercase())
                .collect();
            let r = p[rng.below(p.len())];
            out[i] = if c[i].is_uppercase() {
                r.to_ascii_uppercase()
            } else {
                r
            };
        }
    }
    out.into_iter().collect()
}

#[derive(Serialize, Clone)]
struct Sample {
    model: String,
    faults: usize,
    kinds: Vec<&'static str>,
    /// Each fault: the line and column (1-based), the text removed and the
    /// text written instead.
    edits: Vec<(usize, usize, String, String)>,
    /// Faults the first report points at (by line).
    first_report: usize,
    /// Problems in the first report on no faulty line (noise).
    noise: usize,
    /// `qed fix` alone gives back the original IR.
    fix_restores: bool,
    /// `qed fix` gave a model that reads, but differs from the original.
    fix_wrong: bool,
    /// Faults `qed fix` repaired (lines restored exactly).
    fix_repaired: usize,
    rounds_all: u32,
    rounds_first: u32,
    rounds_after_fix: u32,
}

/// Rounds for the oracle: each round it restores the faulty lines the report
/// points at (all of them, or the first only). A report that points at no
/// faulty line is a dead end: counted as rounds = faults left + 1.
fn rounds(original: &[&str], mut lines: Vec<String>, first_only: bool) -> u32 {
    let mut n = 0;
    for _ in 0..50 {
        let text = lines.join("\n");
        let Err(problems) = tuml::parse_all(&text) else {
            return n;
        };
        n += 1;
        let mut hit: BTreeSet<usize> = BTreeSet::new();
        for p in &problems {
            let l = p.pos.line.saturating_sub(1) as usize;
            if lines.get(l).is_some_and(|x| x != original[l]) {
                hit.insert(l);
                if first_only {
                    break;
                }
            }
            if first_only {
                break;
            }
        }
        if hit.is_empty() {
            let left = lines.iter().zip(original).filter(|(a, b)| a != b).count();
            return n + left as u32;
        }
        for l in hit {
            lines[l] = original[l].to_string();
        }
    }
    n
}

fn sample(model: &str, text: &str, m: &Model, k: usize, rng: &mut Rng) -> Option<Sample> {
    let all = sites(text, m);
    let original: Vec<&str> = text.split('\n').collect();
    let mut lines: Vec<String> = original.iter().map(|s| (*s).to_string()).collect();
    let mut used_lines = BTreeSet::new();
    let mut kinds = Vec::new();
    let mut tries = 0;
    while kinds.len() < k && tries < 200 {
        tries += 1;
        let s = &all[rng.below(all.len())];
        if !used_lines.insert(s.line) {
            continue;
        }
        let line = &lines[s.line];
        let new = if s.kind == "keyword" {
            // Drop the keyword and the space after it.
            format!(
                "{}{}",
                &line[..s.start],
                &line[s.start + s.word.len() + 1..]
            )
        } else {
            let bad = misspell(&s.word, rng);
            format!(
                "{}{bad}{}",
                &line[..s.start],
                &line[s.start + s.word.len()..]
            )
        };
        lines[s.line] = new;
        kinds.push(s.kind);
    }
    if kinds.len() < k {
        return None;
    }
    let faulty = lines.join("\n");
    // Each fault on its own must make the model unreadable (a misspelling
    // may hit another valid name: such samples are discarded).
    for (l, orig) in original.iter().enumerate() {
        if lines[l] != *orig {
            let mut one: Vec<String> = original.iter().map(|s| (*s).to_string()).collect();
            one[l] = lines[l].clone();
            if tuml::parse_all(&one.join("\n")).is_ok() {
                return None;
            }
        }
    }
    let problems = tuml::parse_all(&faulty).err()?;
    let faulty_lines: BTreeSet<usize> = (0..lines.len())
        .filter(|&l| lines[l] != original[l])
        .collect();
    let reported: BTreeSet<usize> = problems
        .iter()
        .map(|p| p.pos.line.saturating_sub(1) as usize)
        .collect();
    let first_report = faulty_lines.intersection(&reported).count();
    let noise = problems
        .iter()
        .filter(|p| !faulty_lines.contains(&(p.pos.line.saturating_sub(1) as usize)))
        .count();
    let (fixed, _) = fix::auto_model(&faulty);
    let fixed_lines: Vec<String> = fixed.split('\n').map(str::to_string).collect();
    let fix_repaired = faulty_lines
        .iter()
        .filter(|&&l| fixed_lines.get(l).map(String::as_str) == Some(original[l]))
        .count();
    let ir = tuml::parse(&fixed).ok();
    let fix_restores = ir.as_ref() == Some(m);
    let fix_wrong = ir.is_some() && !fix_restores;
    let edits = faulty_lines
        .iter()
        .map(|&l| change(l, original[l], &lines[l]))
        .collect();
    Some(Sample {
        model: model.to_string(),
        faults: k,
        kinds,
        edits,
        first_report,
        noise,
        fix_restores,
        fix_wrong,
        fix_repaired,
        rounds_all: rounds(&original, lines.clone(), false),
        rounds_first: rounds(&original, lines, true),
        rounds_after_fix: if fixed_lines.len() == original.len() {
            rounds(&original, fixed_lines, false)
        } else {
            0
        },
    })
}

/// What differs between two versions of a line: (line, column, removed,
/// written), after their common prefix and suffix.
fn change(l: usize, a: &str, b: &str) -> (usize, usize, String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let s = a[p..]
        .iter()
        .rev()
        .zip(b[p..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    (
        l + 1,
        p + 1,
        a[p..a.len() - s].iter().collect(),
        b[p..b.len() - s].iter().collect(),
    )
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Run the benchmark on `models` (path, text) and return the results.
pub fn run(models: &[(String, String)], seed: u64, per: usize, sizes: &[usize]) -> Value {
    let mut rng = Rng(seed.max(1));
    let mut samples = Vec::new();
    for (path, text) in models {
        let Ok(m) = tuml::parse(text) else {
            continue;
        };
        for &k in sizes {
            let mut got = 0;
            let mut tries = 0;
            while got < per && tries < per * 20 {
                tries += 1;
                if let Some(s) = sample(path, text, &m, k, &mut rng) {
                    samples.push(s);
                    got += 1;
                }
            }
        }
    }
    let summary: Vec<Value> = sizes
        .iter()
        .map(|&k| {
            let s: Vec<&Sample> = samples.iter().filter(|s| s.faults == k).collect();
            let f = |g: &dyn Fn(&Sample) -> f64| round2(mean(s.iter().map(|x| g(x))));
            json!({
                "faults": k,
                "samples": s.len(),
                "shown_in_first_report": f(&|x| x.first_report as f64 / x.faults as f64),
                "noise_per_report": f(&|x| x.noise as f64),
                "fix_restores": f(&|x| f64::from(u8::from(x.fix_restores))),
                "fix_wrong": f(&|x| f64::from(u8::from(x.fix_wrong))),
                "fix_repaired_share": f(&|x| x.fix_repaired as f64 / x.faults as f64),
                "rounds_all_at_once": f(&|x| f64::from(x.rounds_all)),
                "rounds_first_only": f(&|x| f64::from(x.rounds_first)),
                "rounds_after_fix": f(&|x| f64::from(x.rounds_after_fix)),
            })
        })
        .collect();
    let by_kind: Vec<Value> = [
        "state",
        "attribute",
        "value",
        "type",
        "operation",
        "keyword",
    ]
    .iter()
    .map(|kind| {
        let s: Vec<&Sample> = samples
            .iter()
            .filter(|s| s.faults == 1 && s.kinds[0] == *kind)
            .collect();
        json!({
            "kind": kind,
            "samples": s.len(),
            "fix_restores": round2(mean(s.iter().map(|x| f64::from(u8::from(x.fix_restores))))),
            "fix_wrong": round2(mean(s.iter().map(|x| f64::from(u8::from(x.fix_wrong))))),
        })
    })
    .collect();
    json!({
        "benchmark": "faults-v1",
        "seed": seed,
        "per_model_and_size": per,
        "models": models.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(),
        "summary": summary,
        "single_fault_by_kind": by_kind,
        "samples": samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUMP: &str = include_str!("../../../model/domain/pump.tuml");

    #[test]
    fn deterministic_and_sound() {
        let models = vec![("pump".to_string(), PUMP.to_string())];
        let a = run(&models, 7, 5, &[1, 3]);
        let b = run(&models, 7, 5, &[1, 3]);
        assert_eq!(a, b);
        for s in a["samples"].as_array().unwrap() {
            // The oracle needs at most one round per fault when shown the
            // first problem only, and never more with all of them.
            assert!(
                s["rounds_all"].as_u64() <= s["rounds_first"].as_u64(),
                "{s}"
            );
        }
    }

    #[test]
    fn sites_skip_declarations() {
        let m = tuml::parse(PUMP).unwrap();
        let s = sites(PUMP, &m);
        assert!(s.iter().all(|s| {
            !PUMP
                .lines()
                .nth(s.line)
                .unwrap()
                .trim_start()
                .starts_with("- states:")
        }));
        assert!(s.iter().any(|s| s.kind == "state"));
        assert!(s.iter().any(|s| s.kind == "keyword"));
    }
}
