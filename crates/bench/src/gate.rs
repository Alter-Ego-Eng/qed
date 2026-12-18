//! `qed-bench gate`: faults the Lean gate finds, and whether its concrete
//! hints repair them as written.
//!
//! Every site of each fault in the domain models is tried (no sampling):
//!
//! - `bounds`: a range written backwards (`from 1200 to 0`);
//! - `initial`: an initial value just above its range;
//! - `guard`: the condition of a transition that adds to or subtracts from a
//!   ranged attribute removed (a transition whose guard did not protect a
//!   range still passes: counted as `silent`, not as a fault);
//! - `comparison`: the first comparison of a transition's condition or of a
//!   case of an operation turned into its opposite (`is at most` into `is
//!   greater than`);
//! - `constant`: the number of that comparison moved one step the weak way
//!   (`is at most 8` into `is at most 9`, `is less than 7` into `8`);
//! - `target`: a transition going to another state of its machine;
//! - `otherwise`: the `otherwise` case of an operation removed;
//! - `transition`: a transition removed.
//!
//! The last five are faults a model can have and still parse: some only a
//! reviewer can catch. A fault the gate does not reject is `silent`; for it
//! the benchmark records whether the gate warns and whether the review page
//! (`qed diff`) shows a hazard on it.
//!
//! The faulty model goes through `qed check` (the real gate); a literal
//! repairer applies every concrete hint as written (the bounds, the initial
//! value, the condition) and checks again, up to three rounds. A hint that
//! only names a kind of change (Lean's generic hint) cannot be applied
//! literally: a repairer must reason, which costs an LLM round.

use std::process::Command;

use serde_json::{Value, json};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const KINDS: [&str; 8] = [
    "bounds",
    "initial",
    "guard",
    "comparison",
    "constant",
    "target",
    "otherwise",
    "transition",
];

/// Comparisons and their opposites, as written in a condition.
const OPPOSITE: [(&str, &str); 4] = [
    (" is at most ", " is greater than "),
    (" is greater than ", " is at most "),
    (" is less than ", " is at least "),
    (" is at least ", " is less than "),
];

/// Where a condition is on a line: a transition's (`if` up to `, then` or
/// the end) or an operation case's (`- VALUE if CONDITION`).
fn condition_span(l: &str) -> Option<(usize, usize)> {
    let t = l.trim_start();
    if !t.starts_with("- ") {
        return None;
    }
    let i = l.find(" if ")? + " if ".len();
    let j = l[i..].find(", then ").map_or(l.len(), |j| i + j);
    Some((i, j))
}

/// The first comparison in `l[i..j]`: (offset, comparison, its opposite).
fn first_comparison(l: &str, i: usize, j: usize) -> Option<(usize, &'static str, &'static str)> {
    OPPOSITE
        .iter()
        .filter_map(|(c, o)| l[i..j].find(c).map(|at| (i + at, *c, *o)))
        .min_by_key(|(at, _, _)| *at)
}

/// The states of the machine a transition at line `i` belongs to.
fn states_before(lines: &[&str], i: usize) -> Vec<String> {
    lines[..i]
        .iter()
        .rev()
        .find_map(|l| l.trim_start().strip_prefix("- states: "))
        .map(|s| {
            s.split(", ")
                .map(|w| w.split(' ').next().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The faulty variants of one kind of a model: (line, the faulty text).
pub fn faults(text: &str, kind: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let faulty = match kind {
            "bounds" => range(l).filter(|(a, b, _)| a < b).map(|(a, b, at)| {
                let old = format!("from {a} to {b}");
                format!("{}from {b} to {a}{}", &l[..at], &l[at + old.len()..])
            }),
            "initial" => range(l).and_then(|(_, b, _)| {
                let at = l.find(", initially ")? + ", initially ".len();
                let end = l[at..].find([',', ' ']).map_or(l.len(), |e| at + e);
                l[at..end]
                    .parse::<i64>()
                    .ok()
                    .map(|_| format!("{}{}{}", &l[..at], b + 1, &l[end..]))
            }),
            "guard" => {
                let t = l.trim_start();
                let guarded = t.starts_with("- on ")
                    && (l.contains(" plus the ") || l.contains(" minus the "));
                match (guarded, l.find(" if "), l.find(", then ")) {
                    (true, Some(i), Some(j)) if i < j => Some(format!("{}{}", &l[..i], &l[j..])),
                    _ => None,
                }
            }
            "comparison" => condition_span(l).and_then(|(a, b)| {
                let (at, c, o) = first_comparison(l, a, b)?;
                Some(format!("{}{o}{}", &l[..at], &l[at + c.len()..]))
            }),
            "constant" => condition_span(l).and_then(|(a, b)| {
                let (at, c, _) = first_comparison(l, a, b)?;
                let from = at + c.len();
                let digits: String = l[from..].chars().take_while(char::is_ascii_digit).collect();
                let k: i64 = digits.parse().ok()?;
                // The weak way: more values pass the condition.
                let k2 = match c {
                    " is at most " | " is less than " => k + 1,
                    _ => k - 1,
                };
                let k2 = if k2 < 0 {
                    format!("negative {}", -k2)
                } else {
                    k2.to_string()
                };
                Some(format!("{}{k2}{}", &l[..from], &l[from + digits.len()..]))
            }),
            "target" => (|| {
                let at = l.find(" becomes ")? + " becomes ".len();
                let end = l[at..].find([' ', ',']).map_or(l.len(), |e| at + e);
                let to = &l[at..end];
                if !l.trim_start().starts_with("- on ") {
                    return None;
                }
                states_before(&lines, i)
                    .into_iter()
                    .find(|s| s != to && !s.is_empty())
                    .map(|s| format!("{}{s}{}", &l[..at], &l[end..]))
            })(),
            "otherwise" | "transition" => {
                let t = l.trim_start();
                let hit = if kind == "otherwise" {
                    t.starts_with("- ") && t.ends_with(" otherwise")
                } else {
                    t.starts_with("- on ") && t.contains(" becomes ")
                };
                if hit {
                    let mut v: Vec<&str> = lines.clone();
                    v.remove(i);
                    out.push((i + 1, v.join("\n")));
                }
                None
            }
            _ => None,
        };
        if let Some(f) = faulty {
            let mut v: Vec<&str> = lines.clone();
            v[i] = &f;
            out.push((i + 1, v.join("\n")));
        }
    }
    out
}

/// The first `from A to B` of an integer range on a line, and its offset;
/// a measure's range too (`measure in square metres from 1 to 500`).
fn range(l: &str) -> Option<(i64, i64, usize)> {
    let at = match l.find("integer from ") {
        Some(i) => i + "integer ".len(),
        None => {
            let m = l.find("measure in ")?;
            m + l[m..].find(" from ")? + 1
        }
    };
    let mut w = l[at..].split([' ', ',', ')']);
    let (_, a, _, b) = (w.next()?, w.next()?, w.next()?, w.next()?);
    Some((a.parse().ok()?, b.parse().ok()?, at))
}

/// The gate's errors on a model: (line, rule, hint).
/// The warnings of the gate on a model (such as `SM.Exclusive`: two
/// transitions that may both happen).
fn warnings(
    qed: &str,
    hints: &str,
    text: &str,
    file: &std::path::Path,
) -> Result<Vec<(usize, String, String)>> {
    std::fs::write(file, text)?;
    let out = Command::new(qed)
        .env("QED_HINTS", hints)
        .args(["check"])
        .arg(file)
        .args(["--format", "json"])
        .output()?;
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    // The `qed.v1` contract: problems with lower-case severities.
    Ok(v["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["severity"] == "warning")
        .map(|d| {
            (
                d["location"]["line"].as_u64().unwrap_or(0) as usize,
                d["rule"].as_str().unwrap_or("").to_string(),
                d["hint"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect())
}

fn check(
    qed: &str,
    hints: &str,
    text: &str,
    file: &std::path::Path,
) -> Result<Vec<(usize, String, String)>> {
    std::fs::write(file, text)?;
    let out = Command::new(qed)
        .env("QED_HINTS", hints)
        .args(["check"])
        .arg(file)
        .args(["--format", "json"])
        .output()?;
    if out.status.code() == Some(0) {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("qed check: {e}: {}", String::from_utf8_lossy(&out.stderr)))?;
    Ok(v["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["severity"] == "error")
        .map(|d| {
            (
                d["location"]["line"].as_u64().unwrap_or(0) as usize,
                d["rule"].as_str().unwrap_or("").to_string(),
                d["hint"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect())
}

/// The hazards the review page (`qed diff`) shows for a change, and how
/// many of them say what changed (`… instead of …`, `no longer …`) rather
/// than only what to check.
fn hazards(qed: &str, before: &str, after: &str, work: &std::path::Path) -> Result<(usize, usize)> {
    let (a, b) = (work.join("before.tuml"), work.join("after.tuml"));
    std::fs::write(&a, before)?;
    std::fs::write(&b, after)?;
    let out = Command::new(qed)
        .arg("diff")
        .arg(&a)
        .arg(&b)
        .args(["--format", "json"])
        .output()?;
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("qed diff: {e}: {}", String::from_utf8_lossy(&out.stderr)))?;
    let all: Vec<&str> = v["hazards"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["sentence"].as_str())
        .collect();
    let specific = all
        .iter()
        .filter(|s| s.contains(" instead of ") || s.contains(" no longer "))
        .count();
    Ok((all.len(), specific))
}

/// What a concrete hint asks for, if it can be applied as written.
enum Edit {
    Replace(String, String),
    Initial(String, Option<String>),
    Condition(String),
    /// The hint says to change nothing here (it follows from another).
    Nothing,
    /// On the line of the transition on an event: (event, old, new).
    Transition(String, String, String),
}

fn quoted(s: &str) -> Option<&str> {
    s.split('"').nth(1)
}

fn edit(hint: &str) -> Option<Edit> {
    // Exact, and says to change nothing at this element.
    if hint.starts_with("this follows from ") && hint.ends_with("change nothing here") {
        return Some(Edit::Nothing);
    }
    if let Some(r) = hint.strip_prefix("write the bounds in order: ") {
        let new = quoted(r)?;
        let mut w = new.split(' ');
        let (_, a, _, b) = (w.next()?, w.next()?, w.next()?, w.next()?);
        return Some(Edit::Replace(format!("from {b} to {a}"), new.to_string()));
    }
    if let Some(r) = hint.strip_prefix("in the transition on ") {
        let (event, rest) = r.split_once(", write ")?;
        let new = quoted(rest)?;
        let old = rest.split("instead of \"").nth(1)?.split('"').next()?;
        return Some(Edit::Transition(event.into(), old.into(), new.into()));
    }
    if hint.starts_with("write \"initially ") {
        // "… for the total, …": the attribute to write it on.
        let on = hint
            .split(" for the ")
            .nth(1)
            .map(|r| r.split(',').next().unwrap_or(r).to_string());
        return Some(Edit::Initial(
            quoted(hint)?.strip_prefix("initially ")?.to_string(),
            on,
        ));
    }
    if hint.starts_with("add the condition \"if ") {
        return Some(Edit::Condition(
            quoted(hint)?.strip_prefix("if ")?.to_string(),
        ));
    }
    // A hint of the gate that is already exact (R.ListFull's), not a
    // pattern with "...".
    if let Some(r) = hint.strip_prefix("add a condition such as \"if ") {
        let c = r.split('"').next()?;
        return (!c.contains("...")).then(|| Edit::Condition(c.to_string()));
    }
    if hint.starts_with("add \"and ") {
        return Some(Edit::Condition(
            quoted(hint)?.strip_prefix("and ")?.to_string(),
        ));
    }
    None
}

/// Apply the concrete hints to a model; the number applied.
fn repair(text: &str, errors: &[(usize, String, String)]) -> (String, usize) {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let mut applied = 0;
    let mut conditions: Vec<(usize, Vec<String>)> = Vec::new();
    for (line, _, hint) in errors {
        // A transition's head, wherever it is written.
        if let Some(Edit::Transition(event, old, new)) = edit(hint) {
            let heads = [format!("- on {event}, "), format!("- on {event} with ")];
            if let Some(l) = lines.iter_mut().find(|l| {
                heads.iter().any(|h| l.trim_start().starts_with(&h[..])) && l.contains(&old)
            }) {
                *l = l.replacen(&old, &new, 1);
                applied += 1;
            }
            continue;
        }
        // An initial value for a named attribute, on that attribute's line.
        let at = match edit(hint) {
            Some(Edit::Initial(_, Some(a))) => lines
                .iter()
                .position(|l| l.trim_start().starts_with(&format!("- {a}:")))
                .map_or(*line, |i| i + 1),
            _ => *line,
        };
        let Some(l) = lines.get_mut(at.wrapping_sub(1)) else {
            continue;
        };
        match edit(hint) {
            Some(Edit::Replace(old, new)) if l.contains(&old) => {
                *l = l.replacen(&old, &new, 1);
                applied += 1;
            }
            Some(Edit::Initial(v, _)) => {
                if let Some(at) = l.find(", initially ").map(|a| a + ", initially ".len()) {
                    let end = l[at..].find([',', ' ']).map_or(l.len(), |e| at + e);
                    *l = format!("{}{v}{}", &l[..at], &l[end..]);
                    applied += 1;
                }
            }
            Some(Edit::Condition(c)) => match conditions.iter_mut().find(|(n, _)| n == line) {
                Some((_, cs)) if cs.contains(&c) => {}
                Some((_, cs)) => cs.push(c),
                None => conditions.push((*line, vec![c])),
            },
            _ => {}
        }
    }
    for (line, cs) in conditions {
        let l = &mut lines[line - 1];
        let Some(j) = l.find(", then ") else {
            continue;
        };
        let guarded = l[..j].contains(" if ");
        if guarded && l[..j].contains(" or ") {
            continue;
        }
        let all = cs.join(" and ");
        let word = if guarded { "and" } else { "if" };
        *l = format!("{} {word} {all}{}", &l[..j], &l[j..]);
        applied += cs.len();
    }
    (lines.join("\n"), applied)
}

/// A model without its requirements: a change to an element a requirement
/// names is refused before the gate (it no longer reads), which this
/// benchmark of the gate's hints does not measure; the fault benchmark
/// covers requirement lines.
fn without_requirements(text: &str) -> String {
    match text.find("\nRequirement ") {
        Some(i) => text[..=i].to_string(),
        None => text.to_string(),
    }
}

pub fn run(qed: &str, models: &[(String, String)], work: &std::path::Path) -> Result<Value> {
    let models: Vec<(String, String)> = models
        .iter()
        .map(|(n, t)| (n.clone(), without_requirements(t)))
        .collect();
    let models = models.as_slice();
    let (concrete, samples) = run_with(qed, "concrete", models, work)?;
    let (generic, _) = run_with(qed, "generic", models, work)?;
    Ok(json!({
        "benchmark": "gate faults: hints applied as written, with qed's concrete hints and with the Lean gate's generic hints",
        "models": models.iter().map(|m| m.0.clone()).collect::<Vec<_>>(),
        "concrete": concrete,
        "generic": generic,
        "samples": samples,
    }))
}

fn run_with(
    qed: &str,
    hints: &str,
    models: &[(String, String)],
    work: &std::path::Path,
) -> Result<(Value, Vec<Value>)> {
    let file = work.join("model.tuml");
    let mut samples = Vec::new();
    let mut by_kind = serde_json::Map::new();
    for kind in KINDS {
        let (mut faults_n, mut silent, mut errors_n, mut concrete) = (0, 0, 0, 0);
        let (mut one_round, mut repaired, mut rounds_sum, mut restored) = (0, 0, 0, 0);
        let (mut clean, mut warned, mut flagged, mut said) = (0, 0, 0, 0);
        for (name, text) in models {
            for (line, faulty) in faults(text, kind) {
                let errors = check(qed, hints, &faulty, &file)?;
                if errors.is_empty() {
                    // Passes the gate: does the gate warn, does the review
                    // page show a hazard?
                    silent += 1;
                    let w = !warnings(qed, hints, &faulty, &file)?.is_empty();
                    let (h, specific) = hazards(qed, text, &faulty, work)?;
                    warned += usize::from(w);
                    flagged += usize::from(h > 0);
                    said += usize::from(specific > 0);
                    samples.push(json!({
                        "model": name, "kind": kind, "line": line, "rules": [],
                        "warned": w, "hazards": h, "hazards saying what changed": specific,
                    }));
                    continue;
                }
                faults_n += 1;
                errors_n += errors.len();
                concrete += errors.iter().filter(|e| edit(&e.2).is_some()).count();
                let rules: Vec<String> = errors.iter().map(|e| e.1.clone()).collect();
                // Each round sees the whole report, as `qed check` prints it:
                // errors and warnings (rival transitions that may both happen).
                let mut report = errors;
                report.extend(warnings(qed, hints, &faulty, &file)?);
                let (mut current, mut rounds, mut ok) = (faulty, 0, false);
                while rounds < 3 {
                    let (next, applied) = repair(&current, &report);
                    if applied == 0 {
                        break;
                    }
                    rounds += 1;
                    current = next;
                    let errs = check(qed, hints, &current, &file)?;
                    ok = errs.is_empty();
                    let warns = warnings(qed, hints, &current, &file)?;
                    if ok && warns.is_empty() {
                        break;
                    }
                    report = errs;
                    report.extend(warns);
                }
                // Repaired *and* the model as it was: no condition that never
                // holds, no other value than the original.
                let back = ok && current.trim_end() == text.trim_end();
                // Repaired without a new warning (the original has none).
                let quiet = ok && warnings(qed, hints, &current, &file)?.is_empty();
                if quiet {
                    clean += 1;
                }
                if back {
                    restored += 1;
                }
                if ok {
                    repaired += 1;
                    rounds_sum += rounds;
                    if rounds == 1 {
                        one_round += 1;
                    }
                }
                samples.push(json!({
                    "model": name, "kind": kind, "line": line, "rules": rules,
                    "repaired": ok, "restored": back, "without warnings": quiet, "rounds": rounds,
                }));
            }
        }
        let share = |n: usize, d: usize| {
            if d == 0 {
                0.0
            } else {
                (n as f64 / d as f64 * 100.0).round() / 100.0
            }
        };
        by_kind.insert(
            kind.to_string(),
            json!({
                "faults": faults_n,
                "silent": silent,
                "silent, warned by the gate": warned,
                "silent, with a hazard on the review page": flagged,
                "silent, with a hazard saying what changed": said,
                "errors": errors_n,
                "concrete hints": share(concrete, errors_n),
                "repaired in one round": share(one_round, faults_n),
                "repaired": share(repaired, faults_n),
                "restored": share(restored, faults_n),
                "repaired without warnings": share(clean, faults_n),
                "mean rounds when repaired": share(rounds_sum, repaired),
            }),
        );
    }
    Ok((Value::Object(by_kind), samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "  - rate: integer from 0 to 1200, initially 0";

    #[test]
    fn faults_of_each_kind() {
        let b = faults(LINE, "bounds");
        assert_eq!(b[0].1, "  - rate: integer from 1200 to 0, initially 0");
        assert_eq!(
            range("  - area: measure in square metres from 1 to 500"),
            Some((1, 500, 35))
        );
        let i = faults(LINE, "initial");
        assert_eq!(i[0].1, "  - rate: integer from 0 to 1200, initially 1201");
        let g = faults(
            "  - on tick with d (integer from 1 to 9), A becomes A if the x is at most 3, then set the x to the x plus the d",
            "guard",
        );
        assert_eq!(
            g[0].1,
            "  - on tick with d (integer from 1 to 9), A becomes A, then set the x to the x plus the d"
        );
    }

    #[test]
    fn hints_applied_as_written() {
        let text = "  - rate: integer from 1200 to 0, initially 0\n  - on tick, A becomes A, then set the x to the x plus 1";
        let errors = vec![
            (
                1,
                "R.RangeEmpty".into(),
                "write the bounds in order: \"from 0 to 1200\"".into(),
            ),
            (
                2,
                "R.EffectRange".into(),
                "add the condition \"if the x is at most 8\" before \", then\"".into(),
            ),
            (
                2,
                "R.EffectRange".into(),
                "add the condition \"if the y is at least 1\" before \", then\"".into(),
            ),
        ];
        let (out, n) = repair(text, &errors);
        assert_eq!(n, 3);
        assert_eq!(
            out,
            "  - rate: integer from 0 to 1200, initially 0\n  - on tick, A becomes A if the x is at most 8 and the y is at least 1, then set the x to the x plus 1"
        );
    }
}
