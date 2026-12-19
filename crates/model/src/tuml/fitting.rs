//! Refused phrases fitted to readings (step 37g): for a sentence the grammar
//! refuses, find two objects of one association and the verb between them,
//! and propose the clause the language reads (`the parcel on which the
//! house stands` → `the parcel that the house stands on`). A hint, never a
//! second parser: the phrase stays refused, and the proposal is written in
//! the grammar's own form, so it reads once the author accepts it.
//!
//! The readings come from the model; the word table (step 37), when it is
//! installed, adds verbs of the same VerbNet class and WordNet sense, and
//! verbs to declare as new readings.

use super::resolve::participles::{bases, participles};
use super::syntax::{self, Decl};
use crate::lexicon::Lexicon;
use crate::naming::{plural, snake};

/// One end of an association, by the words that may name it.
struct End {
    /// `space`, `spaces`, `parking space` …: singular and plural forms of
    /// the end's name and of its class's.
    singular: Vec<String>,
    plural: Vec<String>,
}

/// A reading, split: its verb words and its object end.
struct Reading {
    /// As declared: `the spaces lie in the house`.
    text: String,
    verb: Vec<String>,
    object: usize,
}

struct Association {
    name: String,
    ends: Vec<End>,
    readings: Vec<Reading>,
}

fn end_of(e: &syntax::EndDecl) -> End {
    // The class gives the singular (`space`); the end's name is its plural
    // (`spaces`) or another name (`owner`), with its own plural.
    let class = snake(&e.participant.text);
    let name = e.name.words.join("_");
    let mut singular = vec![class.replace('_', " ")];
    let mut plurals = vec![plural(&class).replace('_', " ")];
    if name != class && name != plural(&class) {
        singular.push(name.replace('_', " "));
        plurals.push(plural(&name).replace('_', " "));
    }
    End {
        singular,
        plural: plurals,
    }
}

fn names(words: &[String], end: &End) -> bool {
    let w = words.join(" ");
    end.singular.contains(&w) || end.plural.contains(&w)
}

/// A declared reading's words (after its first `the`), split into
/// subject end, verb and object end.
fn split(words: &[String], ends: &[End]) -> Option<Reading> {
    for (si, s) in ends.iter().enumerate() {
        for k in 1..words.len() {
            if !names(&words[..k], s) {
                continue;
            }
            for t in (k + 1..words.len()).rev() {
                if words[t] != "the" {
                    continue;
                }
                if let Some(oi) =
                    (0..ends.len()).find(|&o| o != si && names(&words[t + 1..], &ends[o]))
                {
                    return Some(Reading {
                        text: format!("the {}", words.join(" ")),
                        verb: words[k..t].to_vec(),
                        object: oi,
                    });
                }
            }
        }
    }
    None
}

fn associations(model_text: &str) -> Vec<Association> {
    let Ok(tokens) = super::lexer::tokenize(model_text) else {
        return Vec::new();
    };
    let (Some(doc), _) = syntax::parse_recovering(&tokens) else {
        return Vec::new();
    };
    doc.decls
        .iter()
        .filter_map(|d| match d {
            Decl::Association {
                name,
                ends,
                readings,
                ..
            } => {
                let ends: Vec<End> = ends.iter().map(end_of).collect();
                let readings = readings
                    .iter()
                    .filter_map(|r| split(&r.words, &ends))
                    .collect();
                Some(Association {
                    name: name.text.clone(),
                    ends,
                    readings,
                })
            }
            _ => None,
        })
        .collect()
}

/// The words of the part of `line` around `column` (1-based), between
/// commas, colons and full stops.
fn segment(line: &str, column: u32) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let at = (column.saturating_sub(1) as usize).min(chars.len());
    let stop = |c: &char| matches!(c, ',' | ':' | '.');
    // At a stop itself, the part before it.
    let at = if chars.get(at).is_some_and(stop) {
        at.saturating_sub(1)
    } else {
        at
    };
    let start = chars[..at].iter().rposition(stop).map_or(0, |i| i + 1);
    let end = chars[at..]
        .iter()
        .position(stop)
        .map_or(chars.len(), |i| at + i);
    chars[start..end]
        .iter()
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// A mention of an end in the segment: where, how many words, which end,
/// and whether it is written in the plural.
#[derive(Clone, Copy)]
struct Mention {
    at: usize,
    len: usize,
    end: usize,
    plural: bool,
}

fn mentions(words: &[String], a: &Association) -> Vec<Mention> {
    let mut out: Vec<Mention> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let found = (1..=3.min(words.len() - i)).rev().find_map(|n| {
            let w = words[i..i + n].join(" ");
            a.ends.iter().enumerate().find_map(|(e, end)| {
                if end.plural.contains(&w) && !end.singular.contains(&w) {
                    Some(Mention {
                        at: i,
                        len: n,
                        end: e,
                        plural: true,
                    })
                } else if end.singular.contains(&w) {
                    Some(Mention {
                        at: i,
                        len: n,
                        end: e,
                        plural: false,
                    })
                } else {
                    None
                }
            })
        });
        match found {
            Some(m) => {
                out.push(m);
                i += m.len;
            }
            None => i += 1,
        }
    }
    out
}

/// The base of a declared verb's word (`contain` for `contains`).
fn base(word: &str) -> String {
    bases(word).pop().unwrap_or_else(|| word.to_string())
}

/// Whether a written word is a form of the verb whose base is `b`:
/// itself, its third person, a past participle, or its `-ing` form.
fn form_of(written: &str, b: &str) -> bool {
    written == b
        || written == plural(b)
        || participles(b).iter().any(|p| p == written)
        || written == format!("{}ing", b.strip_suffix('e').unwrap_or(b))
}

/// The verb's word agreeing with a subject in the singular or the plural.
fn agreeing(b: &str, plural_subject: bool) -> String {
    if plural_subject {
        b.to_string()
    } else {
        plural(b)
    }
}

const QUANTIFIERS_EACH: &[&str] = &["each", "every", "all"];
const QUANTIFIERS_SOME: &[&str] = &["some", "there"];

/// The clause the language reads for a head object and a reading.
fn clause(
    words: &[String],
    a: &Association,
    r: &Reading,
    verb_base: &str,
    head: Mention,
    other: Mention,
) -> String {
    let rest = r.verb[1..].join(" ");
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(" {rest}")
    };
    let head_singular = a.ends[head.end].singular[0].clone();
    let other_words = words[other.at..other.at + other.len].join(" ");
    let before: Vec<&str> = words[..head.at].iter().map(String::as_str).collect();
    let each = before.iter().any(|w| QUANTIFIERS_EACH.contains(w));
    let some = before.iter().any(|w| QUANTIFIERS_SOME.contains(w));
    let head_number_plural = head.plural && !each && !some;
    let relative = if head.end == r.object {
        format!(
            "that the {other_words} {}{rest}",
            agreeing(verb_base, other.plural)
        )
    } else {
        format!(
            "that {}{rest} the {other_words}",
            agreeing(verb_base, head_number_plural)
        )
    };
    if each {
        format!("for each {head_singular} {relative}, …")
    } else if some {
        format!("there is a {head_singular} {relative} such that …")
    } else {
        let head_words = words[head.at..head.at + head.len].join(" ");
        format!("the {head_words} {relative}")
    }
}

/// The hint for a refused phrase at `column` of `line`, from the readings
/// of the model's associations and, if given, the word table.
pub fn hint(
    model_text: &str,
    line: &str,
    column: u32,
    lexicon: Option<&Lexicon>,
) -> Option<String> {
    let words = segment(line, column);
    for a in associations(model_text) {
        let ms = mentions(&words, &a);
        let Some(&head) = ms.first() else { continue };
        let Some(&other) = ms.iter().find(|m| m.end != head.end) else {
            continue;
        };
        let nouns = |i: usize| ms.iter().any(|m| i >= m.at && i < m.at + m.len);
        let candidates: Vec<&String> = words
            .iter()
            .enumerate()
            .filter(|(i, _)| !nouns(*i))
            .map(|(_, w)| w)
            .collect();
        // A declared reading, by a form of its verb.
        for r in &a.readings {
            let b = base(&r.verb[0]);
            if candidates.iter().any(|w| form_of(w, &b)) {
                return Some(format!(
                    "this may mean \"{}\" (the reading \"{}\" of {})",
                    clause(&words, &a, r, &b, head, other),
                    r.text,
                    a.name
                ));
            }
        }
        let Some(lx) = lexicon else { continue };
        // A verb of the same class and sense as a declared one.
        for r in &a.readings {
            for w in &candidates {
                if let Some(k) = lx.kinship(w, &r.verb[0]) {
                    return Some(format!(
                        "this may mean \"{}\" (the reading \"{}\" of {}; \"{}\" read as \"{}\": both in VerbNet class {})",
                        clause(&words, &a, r, &base(&r.verb[0]), head, other),
                        r.text,
                        a.name,
                        k.written,
                        k.declared,
                        k.class
                    ));
                }
            }
        }
        // A verb of a VerbNet class with a transitive frame: a reading to
        // declare.
        for w in &candidates {
            let Some(lemma) = lx.verb_lemmas(w).into_iter().find(|l| {
                lx.classes(l).iter().any(|c| {
                    lx.frames(c)
                        .iter()
                        .any(|f| f.starts_with("NP:") && f.contains(" V NP:"))
                })
            }) else {
                continue;
            };
            // The subject is the object named before the verb, or after a
            // participle (`contained in the house`) the other one.
            let at = words.iter().position(|x| x == *w).unwrap_or(0);
            let participle = w.as_str() != lemma && w.as_str() != plural(&lemma);
            let before = [head, other]
                .into_iter()
                .filter(|m| m.at < at)
                .max_by_key(|m| m.at);
            let (s, o) = match before {
                Some(b) if !participle => (b, if b.end == head.end { other } else { head }),
                _ if participle => (other, head),
                _ => (head, other),
            };
            let declared = format!(
                "the {} {} the {}",
                a.ends[s.end].singular[0],
                plural(&lemma),
                a.ends[o.end].plural[0]
            );
            let r = Reading {
                text: declared.clone(),
                verb: vec![plural(&lemma)],
                object: o.end,
            };
            return Some(format!(
                "if \"{declared}\" is meant, declare it with {} (\"- {declared}\") and write \"{}\"",
                a.name,
                clause(&words, &a, &r, &lemma, head, other)
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "Model Homes, version 1.

A House has:
  - storeys: integer from 1 to 3, initially 1

A Parcel has:
  - area: integer from 0 to 9000, initially 500

A Space has:
  - area: integer from 0 to 200, initially 12

Association Sits:
  - house: House
  - parcel: Parcel
  - the house stands on the parcel

Association Contains:
  - house: House
  - spaces: list of Space
  - the house contains the spaces
";

    fn at(line: &str, word: &str, lx: Option<&Lexicon>) -> Option<String> {
        let column = line.find(word).unwrap() as u32 + 1;
        hint(MODEL, line, column, lx)
    }

    #[test]
    fn refused_phrases_fit_declared_readings() {
        let h = at(
            "  the area of the parcel on which the house stands is at least 100.",
            "on which",
            None,
        )
        .unwrap();
        assert!(h.contains("\"the parcel that the house stands on\""), "{h}");
        let h = at(
            "  for each space contained in the house, the area of the space is at least 4.",
            "contained",
            None,
        )
        .unwrap();
        assert!(
            h.contains("\"for each space that the house contains, …\""),
            "{h}"
        );
        let h = at("  some space in the house has", "in the", None);
        assert!(h.is_none(), "{h:?}");
    }

    #[test]
    fn the_word_table_adds_kin_and_readings_to_declare() {
        let lx = Lexicon::parse(
            "# qed lexicon 1
c\tcontain-1\tcontain,hold
c\tshelter-2\tshelter
f\thold\theld
r\tshelter-2\tNP:Agent V NP:Theme
w\tcontain\tv\t1-v
w\thold\tv\t1-v
w\tshelter\tv\t9-v
",
        )
        .unwrap();
        let h = at(
            "  for each space held in the house, the area of the space is at least 4.",
            "held",
            Some(&lx),
        )
        .unwrap();
        assert!(
            h.contains("\"for each space that the house contains, …\""),
            "{h}"
        );
        assert!(h.contains("contain-1"), "{h}");
        let h = at(
            "  for each space the house shelters, the area of the space is at least 4.",
            "the house",
            Some(&lx),
        )
        .unwrap();
        assert!(
            h.contains("declare it with Contains (\"- the house shelters the spaces\")"),
            "{h}"
        );
        assert!(
            h.contains("\"for each space that the house shelters, …\""),
            "{h}"
        );
    }
}
