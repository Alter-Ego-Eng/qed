//! Likely duplicates (step 37b): two classes whose names share a sense in
//! WordNet and whose attributes are mostly the same, or two attributes of
//! one class whose names share a sense and whose types are the same. Hints
//! only, from the word table when it is installed: a model is never
//! refused for them.

use crate::ir::{Attribute, Class, Model};
use crate::lexicon::Lexicon;
use crate::naming::snake;

/// A likely duplicate: the element the hint is about, and the hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    pub element: String,
    pub message: String,
}

fn words(name: &str) -> String {
    snake(name).replace('_', " ")
}

/// Whether two names are the same word, or one is declared as another name
/// of the other.
fn named_alike(a: &str, b: &str, a_synonyms: &[String], b_synonyms: &[String]) -> bool {
    a == b || a_synonyms.iter().any(|s| s == b) || b_synonyms.iter().any(|s| s == a)
}

fn same_attribute(lx: &Lexicon, x: &Attribute, y: &Attribute) -> bool {
    named_alike(&x.name, &y.name, &x.synonyms, &y.synonyms)
        || lx.same_sense(&words(&x.name), &words(&y.name))
}

/// Whether one class inherits from the other.
fn related(model: &Model, a: &Class, b: &Class) -> bool {
    let above = |c: &Class, target: &str| {
        let mut cur = c.superclass.clone();
        let mut steps = 0;
        while let Some(id) = cur {
            if id == target || steps > model.classes.len() {
                return true;
            }
            cur = model
                .classes
                .iter()
                .find(|k| k.id == id)
                .and_then(|k| k.superclass.clone());
            steps += 1;
        }
        false
    };
    above(a, &b.id) || above(b, &a.id)
}

/// The likely duplicates of a model, in the model's order.
pub fn find(model: &Model, lx: &Lexicon) -> Vec<Duplicate> {
    let mut out = Vec::new();
    for (i, a) in model.classes.iter().enumerate() {
        for b in &model.classes[i + 1..] {
            if named_alike(&a.name, &b.name, &a.synonyms, &b.synonyms)
                || related(model, a, b)
                || !lx.same_sense(&words(&a.name), &words(&b.name))
            {
                continue;
            }
            let (small, large) = if a.attrs.len() <= b.attrs.len() {
                (a, b)
            } else {
                (b, a)
            };
            let fewer = small.attrs.len();
            let shared = small
                .attrs
                .iter()
                .filter(|x| large.attrs.iter().any(|y| same_attribute(lx, x, y)))
                .count();
            if fewer == 0 || shared * 2 < fewer {
                continue;
            }
            out.push(Duplicate {
                element: b.id.clone(),
                message: format!(
                    "{} and {} may be one class: their names share a sense in WordNet and they share {shared} of {fewer} attributes; merge them, or declare one name as another name of the class (\"A {}, also called {}, has:\")",
                    a.name, b.name, a.name, b.name
                ),
            });
        }
        for (j, x) in a.attrs.iter().enumerate() {
            for y in &a.attrs[j + 1..] {
                if x.r#type == y.r#type
                    && !named_alike(&x.name, &y.name, &x.synonyms, &y.synonyms)
                    && lx.same_sense(&words(&x.name), &words(&y.name))
                {
                    out.push(Duplicate {
                        element: y.id.clone(),
                        message: format!(
                            "\"{}\" and \"{}\" of a {} may be one attribute: their names share a sense in WordNet and their types are the same; merge them, or declare one name as another name of the attribute (\"{}, also called {}: …\")",
                            words(&x.name),
                            words(&y.name),
                            a.name,
                            words(&x.name),
                            words(&y.name)
                        ),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# qed lexicon 1
w\tclient\tn\t1-n
w\tcustomer\tn\t1-n,2-n
w\temail\tn\t3-n
w\tmail address\tn\t4-n
w\tphone\tn\t5-n
w\ttelephone\tn\t5-n
";

    const MODEL: &str = "Model Shop, version 1.

A Customer has:
  - name: text
  - phone: text
  - telephone: text

A Client has:
  - name: text
  - phone: text
";

    #[test]
    fn synonymous_classes_and_attributes_are_hinted() {
        let lx = Lexicon::parse(TABLE).unwrap();
        let m = crate::tuml::parse(MODEL).unwrap();
        let found = find(&m, &lx);
        let messages: Vec<&str> = found.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(found.len(), 2, "{messages:?}");
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("\"phone\" and \"telephone\" of a Customer")),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("Customer and Client may be one class")),
            "{messages:?}"
        );
        // Declared as another name: no hint.
        let m = crate::tuml::parse(
            &MODEL
                .replace("A Client has:\n  - name: text\n  - phone: text\n", "")
                .replace("A Customer has:", "A Customer, also called Client, has:")
                .replace("  - telephone: text\n", ""),
        )
        .unwrap();
        assert!(find(&m, &lx).is_empty());
    }
}
