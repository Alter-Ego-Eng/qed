//! Candidate model texts that could explain one hunk of edited code. Each is
//! only a guess: the search keeps a candidate when regenerating from it
//! brings the code closer to the edited code, and accepts the result only
//! when the code is reproduced exactly.

use crate::diff::{Hunk, spans};
use std::collections::BTreeSet;

/// At most this many single-occurrence candidates per kind and hunk.
const MAX_SINGLE: usize = 12;

/// Candidate model texts for one hunk, in a fixed order.
pub fn for_hunk(model: &str, hunk: &Hunk) -> Vec<String> {
    let (o, n, _, after) = hunk.changed();
    let context: BTreeSet<String> = hunk
        .new
        .iter()
        .flat_map(|l| crate::diff::tokens(l))
        .filter(|t| word(t))
        .flat_map(|t| words(&t))
        .collect();
    let mut out = Vec::new();
    // Pairs of tokens that may stand for each other: all of them when the
    // two sides align, else the first and the last (a changed bound can
    // change how the check around it is written).
    let pairs: Vec<(usize, usize)> = if o.len() == n.len() {
        (0..o.len())
            .filter(|&i| o[i] != n[i])
            .map(|i| (i, i))
            .collect()
    } else if o.is_empty() || n.is_empty() {
        Vec::new()
    } else {
        vec![(0, 0), (o.len() - 1, n.len() - 1)]
    };
    {
        for (i, j) in pairs {
            let (a, b) = (&o[i], &n[j]);
            if let (Some(x), Some(y)) = (affixed(a), affixed(b))
                && (x.0, x.2) == (y.0, y.2)
            {
                numbers(model, x.1, y.1, &context, &mut out);
            }
            if word(a) && word(b) {
                renames(model, a, b, &mut out);
            } else if let Some(next) = n.get(j + 1).or(after.first()) {
                comparisons(model, a, b, next, &mut out);
            }
        }
    }
    if !o.is_empty() {
        phrases(model, &o, &n, &mut out);
    }
    out
}

/// A whole number without sign or suffix.
fn number(t: &str) -> Option<i64> {
    if t.bytes().all(|b| b.is_ascii_digit()) {
        t.parse().ok()
    } else {
        None
    }
}

/// A number in code, with the letters around it: `0U`, Verilog's `d0` and
/// `sd100` (after `13'`), `100i32`. Gives (prefix, value, suffix).
fn affixed(t: &str) -> Option<(&str, i64, &str)> {
    let start = t.find(|c: char| c.is_ascii_digit())?;
    let end = start
        + t[start..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(t.len() - start);
    let (pre, digits, post) = (&t[..start], &t[start..end], &t[end..]);
    let letters = |s: &str| s.len() <= 3 && s.chars().all(|c| c.is_ascii_alphabetic());
    (letters(pre)
        && (letters(post) || post.chars().all(|c| c.is_ascii_alphanumeric()) && post.len() <= 5))
        .then(|| digits.parse().ok().map(|v| (pre, v, post)))
        .flatten()
}

fn word(t: &str) -> bool {
    t.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
}

/// Whole numbers written in the model, with their byte spans. A number in
/// a decimal (`12.5`) or a name is not one.
fn model_numbers(model: &str) -> Vec<(usize, usize, i64)> {
    spans(model)
        .into_iter()
        .filter_map(|(a, b)| number(&model[a..b]).map(|v| (a, b, v)))
        .collect()
}

/// The code changed the number `x` to `y`: the model number it comes from
/// may be `x` itself, or one off (`less than 10` printed as `<= 9`).
fn numbers(model: &str, x: i64, y: i64, context: &BTreeSet<String>, out: &mut Vec<String>) {
    let mut all = model_numbers(model);
    // Most likely first: the model lines that share the most words with
    // the code line (`next.remaining = 0U` and `set the remaining to 0`).
    let score = |at: usize| {
        let start = model[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = model[at..].find('\n').map_or(model.len(), |i| at + i);
        model[start..end]
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| context.contains(&w.to_lowercase()))
            .count()
    };
    all.sort_by_key(|n| std::cmp::Reverse(score(n.0)));
    let equal: Vec<_> = all.iter().filter(|n| n.2 == x).collect();
    if equal.len() > 1 {
        let mut by_place = equal.clone();
        by_place.sort_by_key(|n| n.0);
        out.push(splice(
            model,
            by_place.iter().map(|n| (n.0, n.1, y.to_string())),
        ));
    }
    for d in [0, -1, 1] {
        for n in all.iter().filter(|n| n.2 == x + d).take(MAX_SINGLE) {
            let v = y + d;
            if v >= 0 {
                out.push(splice(model, [(n.0, n.1, v.to_string())]));
            }
        }
    }
}

/// The words of an identifier: `PUMP_ALARM_COUNT`, `alarmCount`,
/// `AlarmCount` and `alarm_count` all have the words `alarm count`.
pub fn words(ident: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = ident.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' || !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1);
        let boundary = c.is_uppercase()
            && !cur.is_empty()
            && (prev.is_some_and(char::is_lowercase)
                || prev.is_some_and(|p| p.is_ascii_digit())
                || next.is_some_and(|n| n.is_lowercase()));
        if boundary {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn upper_camel(words: &[String]) -> String {
    words
        .iter()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// The code renamed the identifier `a` to `b`. The model spells the same
/// name in words (`alarm count`) or in one capitalised word (`AirInLine`);
/// the code adds prefixes (`PUMP_ALARM_`), so every run of words around
/// the change is tried, shortest first.
fn renames(model: &str, a: &str, b: &str, out: &mut Vec<String>) {
    let (wa, wb) = (words(a), words(b));
    let p = wa.iter().zip(&wb).take_while(|(x, y)| x == y).count();
    let max_s = wa.len().min(wb.len()) - p;
    let s = wa
        .iter()
        .rev()
        .zip(wb.iter().rev())
        .take(max_s)
        .take_while(|(x, y)| x == y)
        .count();
    let (ea, eb) = (wa.len() - s, wb.len() - s);
    let mut windows = Vec::new();
    for start in 0..=p {
        for end in ea..=wa.len() {
            if end > start && end - start <= 6 {
                let new_end = end - ea + eb;
                if new_end > start {
                    windows.push((start, end, new_end));
                }
            }
        }
    }
    windows.sort_by_key(|&(s, e, _)| (e - s, s));
    for (start, end, new_end) in windows {
        let (old, new) = (&wa[start..end], &wb[start..new_end]);
        for (from, to) in [
            (old.join(" "), new.join(" ")),
            (upper_camel(old), upper_camel(new)),
        ] {
            let at = occurrences(model, &from);
            if at.is_empty() {
                continue;
            }
            out.push(splice(
                model,
                at.iter().map(|&i| (i, i + from.len(), to.clone())),
            ));
            // A rename in code leaves the names of rules alone.
            let unquoted: Vec<usize> = at.iter().copied().filter(|&i| !quoted(model, i)).collect();
            if !unquoted.is_empty() && unquoted.len() < at.len() {
                out.push(splice(
                    model,
                    unquoted.iter().map(|&i| (i, i + from.len(), to.clone())),
                ));
            }
            if at.len() > 1 {
                for &i in at.iter().take(MAX_SINGLE) {
                    out.push(splice(model, [(i, i + from.len(), to.clone())]));
                }
            }
        }
    }
}

/// Whether a place in the model is inside a quoted name (`Rule "…"`).
fn quoted(model: &str, at: usize) -> bool {
    let line_start = model[..at].rfind('\n').map_or(0, |i| i + 1);
    model[line_start..at].matches('"').count() % 2 == 1
}

/// Whole-word occurrences of a phrase in the model.
fn occurrences(model: &str, phrase: &str) -> Vec<usize> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    model
        .match_indices(phrase)
        .map(|(i, _)| i)
        .filter(|&i| {
            !model[..i].chars().next_back().is_some_and(ident)
                && !model[i + phrase.len()..].chars().next().is_some_and(ident)
        })
        .collect()
}

/// The code changed a comparison before `next` (`< 9` to `<= 9`): the
/// model says it in words.
fn comparisons(model: &str, a: &str, b: &str, next: &str, out: &mut Vec<String>) {
    let words = |op: &str| match op {
        "<" => Some("less than"),
        "<=" => Some("at most"),
        ">" => Some("greater than"),
        ">=" => Some("at least"),
        _ => None,
    };
    let (Some(wa), Some(wb)) = (words(a), words(b)) else {
        return;
    };
    let from = format!("{wa} {next}");
    for i in occurrences(model, &from).into_iter().take(MAX_SINGLE) {
        out.push(splice(model, [(i, i + wa.len(), wb.to_string())]));
    }
}

/// The code changed a run of tokens, as in a comment that carries a
/// description: find the same run in the model, line breaks and the
/// description marks `>` aside, and replace it.
fn phrases(model: &str, old: &[String], new: &[String], out: &mut Vec<String>) {
    let spans: Vec<(usize, usize)> = spans(model)
        .into_iter()
        .filter(|&(a, b)| {
            // A description mark: `>` first on its line.
            !(&model[a..b] == ">"
                && model[..a]
                    .rsplit('\n')
                    .next()
                    .is_some_and(|l| l.trim().is_empty()))
        })
        .collect();
    let text: Vec<&str> = spans.iter().map(|&(a, b)| &model[a..b]).collect();
    let found: Vec<(usize, usize)> = (0..text.len().saturating_sub(old.len() - 1))
        .filter(|&i| text[i..i + old.len()].iter().zip(old).all(|(x, y)| *x == y))
        .map(|i| (spans[i].0, spans[i + old.len() - 1].1))
        .collect();
    let to = join(new);
    if found.len() > 1 {
        out.push(splice(
            model,
            found.iter().map(|&(a, b)| (a, b, to.clone())),
        ));
    }
    for &(a, b) in found.iter().take(MAX_SINGLE) {
        out.push(splice(model, [(a, b, to.clone())]));
    }
}

/// Tokens back to text: a space between words, none before punctuation.
fn join(tokens: &[String]) -> String {
    let mut s = String::new();
    for t in tokens {
        let tight = matches!(t.as_str(), "," | "." | ";" | ":" | ")" | "!" | "?");
        if !s.is_empty() && !tight && !s.ends_with('(') {
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

/// Replace byte spans (in increasing order, not overlapping) of a text.
fn splice(text: &str, edits: impl IntoIterator<Item = (usize, usize, String)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (a, b, with) in edits {
        out.push_str(&text[at..a]);
        out.push_str(&with);
        at = b;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_identifiers() {
        for id in ["ALARM_COUNT", "alarmCount", "AlarmCount", "alarm_count"] {
            assert_eq!(words(id), ["alarm", "count"].map(String::from)[..], "{id}")
        }
        assert_eq!(words("AirInLine"), ["air", "in", "line"]);
        assert_eq!(words("HTTPServer"), ["http", "server"]);
    }

    #[test]
    fn renames_find_the_model_spelling() {
        let model = "- alarm count: integer\n- on air detected, Running becomes AirInLine\n";
        let mut out = Vec::new();
        renames(model, "PUMP_AIR_IN_LINE", "PUMP_AIR_IN_TUBE", &mut out);
        assert!(
            out.iter().any(|m| m.contains("becomes AirInTube")),
            "{out:?}"
        );
        out.clear();
        renames(model, "alarm_count", "alarm_total", &mut out);
        assert!(out.iter().any(|m| m.contains("- alarm total: integer")));
    }

    #[test]
    fn numbers_in_code_carry_affixes() {
        assert_eq!(affixed("0U"), Some(("", 0, "U")));
        assert_eq!(affixed("sd100"), Some(("sd", 100, "")));
        assert_eq!(affixed("100i32"), Some(("", 100, "i32")));
        assert_eq!(affixed("total"), None);
    }

    #[test]
    fn numbers_may_be_one_off() {
        let mut out = Vec::new();
        numbers(
            "if the count is less than 10",
            9,
            7,
            &BTreeSet::new(),
            &mut out,
        );
        assert!(out.contains(&"if the count is less than 8".to_string()));
    }

    #[test]
    fn phrases_cross_description_lines() {
        let model = "  > One delivery\n  > cycle. The dose\n";
        let old: Vec<String> = ["delivery", "cycle"].map(String::from).to_vec();
        let new: Vec<String> = ["pumping", "cycle"].map(String::from).to_vec();
        let mut out = Vec::new();
        phrases(model, &old, &new, &mut out);
        assert_eq!(out, ["  > One pumping cycle. The dose\n"]);
    }
}
