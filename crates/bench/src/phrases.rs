//! `qed-bench phrases`: how qed answers phrases people write that the
//! grammar refuses (step 37e). Each case of `bench/phrases/cases.toml`
//! writes one line of `bench/phrases/homes.tuml` differently; for each, the
//! benchmark records:
//!
//! - whether the written model is refused (or reads as written);
//! - whether a rewrite is offered (37c), and whether, applied, it gives back
//!   the model's meaning: the same IR as the original (right) or another
//!   model that reads (wrong, which must stay at zero);
//! - whether only a hint is offered (37f, 37g).
//!
//! Only qed's own lexicon is read (not the fetched table), so the results
//! are the same on every machine.

use qed_model::lexicon::Lexicon;
use qed_model::tuml::{self, fitting};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    /// Words of a line of the model, as the model writes them.
    line: String,
    /// The same words as people write them.
    written: String,
}

fn ir(text: &str) -> Option<String> {
    qed_model::canonical::to_string(&tuml::parse(text).ok()?).ok()
}

/// The text with the rewrite's edit made.
fn edited(text: &str, f: &tuml::fix::Fix) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let line = &mut lines[f.pos.line as usize - 1];
    let chars: Vec<char> = line.chars().collect();
    let start = f.pos.column as usize - 1;
    let end = start + f.len as usize;
    *line = chars[..start].iter().collect::<String>()
        + &f.text
        + &chars[end..].iter().collect::<String>();
    lines.join("\n")
}

pub fn run(model: &str, cases: &str) -> Result<Value, String> {
    let cases: Cases = toml::from_str(cases).map_err(|e| e.to_string())?;
    let original = ir(model).ok_or("the benchmark's model does not read")?;
    let lexicon = Lexicon::default().with_own();
    let mut samples = Vec::new();
    let (mut read, mut refused, mut right, mut wrong, mut not_reading, mut hint_only, mut nothing) =
        (0, 0, 0, 0, 0, 0, 0);
    for c in &cases.case {
        if model.matches(&c.line).count() != 1 {
            return Err(format!("\"{}\" is not written once in the model", c.line));
        }
        let text = model.replacen(&c.line, &c.written, 1);
        let problems = tuml::problems(&text);
        let outcome = if problems.is_empty() {
            read += 1;
            if ir(&text) == Some(original.clone()) {
                "reads, same meaning"
            } else {
                "reads, other meaning"
            }
        } else {
            refused += 1;
            let e = &problems[0];
            let line = text.lines().nth(e.pos.line as usize - 1).unwrap_or("");
            match fitting::rewrite(&text, e.pos.line, e.pos.column, Some(&lexicon)) {
                Some(f) => match ir(&edited(&text, &f)) {
                    Some(m) if m == original => {
                        right += 1;
                        "rewrite, same meaning"
                    }
                    Some(_) => {
                        wrong += 1;
                        "rewrite, other meaning"
                    }
                    None => {
                        not_reading += 1;
                        "rewrite that does not read"
                    }
                },
                None if fitting::hint(&text, line, e.pos.column, Some(&lexicon)).is_some()
                    || !e.verbs().is_empty() && lexicon.verb_hint(e.verbs()).is_some() =>
                {
                    hint_only += 1;
                    "hint only"
                }
                None => {
                    nothing += 1;
                    "nothing"
                }
            }
        };
        samples.push(json!({"written": c.written, "outcome": outcome}));
    }
    Ok(json!({
        "benchmark": "phrases",
        "cases": cases.case.len(),
        "read_as_written": read,
        "refused": refused,
        "rewrites_right": right,
        "rewrites_wrong": wrong,
        "rewrites_not_reading": not_reading,
        "hint_only": hint_only,
        "nothing": nothing,
        "samples": samples,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_rewrite_changes_the_meaning() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/phrases/");
        let r = super::run(
            &std::fs::read_to_string(format!("{root}homes.tuml")).unwrap(),
            &std::fs::read_to_string(format!("{root}cases.toml")).unwrap(),
        )
        .unwrap();
        assert_eq!(r["rewrites_wrong"], 0, "{r:#}");
        assert_eq!(r["rewrites_not_reading"], 0, "{r:#}");
        assert!(r["rewrites_right"].as_u64().unwrap() >= 15, "{r:#}");
    }
}
