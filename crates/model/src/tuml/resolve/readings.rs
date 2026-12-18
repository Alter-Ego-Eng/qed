//! Associations read as verbs (step 37d, asked for by step 49): a reading
//! declared with an association (`- the house stands on the parcel`), and
//! the relative clauses that use it (`the parcel that the house stands on`,
//! `the house that stands on the parcel`, `for each space that the house
//! contains, …`). They resolve to the navigation and the quantifiers over
//! association ends the gate already reads (`Linked`, `LinkedEach`), so a
//! reading adds words, never a meaning.

use super::*;
use crate::ir::{AssociationEnd, Reading};
use crate::tuml::syntax::{AFTER_VALUE, ReadingDecl, Rel};

/// Whether `words` name the end, as it is named or in the singular
/// (`space` for the end `spaces`).
fn names(words: &[String], end: &AssociationEnd) -> bool {
    if words.is_empty() {
        return false;
    }
    let written = camel(words);
    written == end.name
        || crate::naming::plural(&crate::naming::snake(&written)) == crate::naming::snake(&end.name)
}

/// The readings declared with an association whose ends are `ends`.
pub(super) fn declared(
    ends: &[AssociationEnd],
    decls: &[ReadingDecl],
) -> Result<Vec<Reading>, Error> {
    let mut out: Vec<Reading> = Vec::new();
    for d in decls {
        let w = &d.words;
        let split = ends.iter().find_map(|s| {
            (1..w.len()).find_map(|k| {
                if !names(&w[..k], s) {
                    return None;
                }
                ends.iter().filter(|o| o.id != s.id).find_map(|o| {
                    (k + 1..w.len()).rev().find_map(|t| {
                        (w[t] == "the" && names(&w[t + 1..], o)).then(|| (s, &w[k..t], o))
                    })
                })
            })
        });
        let Some((subject, verb, object)) = split else {
            let names: Vec<String> = ends.iter().map(|e| words(&e.name)).collect();
            return Err(Error::at(
                d.pos,
                format!(
                    "a reading is \"the END VERB the END\" with two ends of the association ({})",
                    names.join(", ")
                ),
            ));
        };
        if verb.is_empty() {
            return Err(Error::at(
                d.pos,
                "a reading needs a verb between its two ends",
            ));
        }
        if let Some(bad) = verb
            .iter()
            .find(|v| AFTER_VALUE.contains(&v.as_str()) || !is_valid_word(v))
        {
            return Err(Error::at(
                d.pos,
                format!(
                    "\"{bad}\" cannot be part of a verb: a verb uses lowercase words other than {}",
                    AFTER_VALUE.join(", ")
                ),
            ));
        }
        let reading = Reading {
            subject: subject.id.clone(),
            verb: verb.join(" "),
            object: object.id.clone(),
        };
        if out
            .iter()
            .any(|r| r.subject == reading.subject && r.verb == reading.verb)
        {
            return Err(Error::at(d.pos, "this reading is declared twice"));
        }
        out.push(reading);
    }
    Ok(out)
}

impl Resolver {
    /// The far end a relative clause names, from the object of the scope:
    /// `head` is the object named (`parcel`), `rel` the clause.
    pub(super) fn relative_end<'m>(
        &self,
        scope: &Scope<'m>,
        head: &Name,
        rel: &Rel,
    ) -> Result<&'m AssociationEnd, Error> {
        let model = scope.model;
        let pos = match rel {
            Rel::Object(_, pos) => *pos,
            Rel::Subject(_, object) => object.pos,
        };
        let Some(class) = scope.class else {
            return Err(Error::at(
                pos,
                "a relative clause reads an association from an object: only in rules, conditions and preferences of a class",
            ));
        };
        let kinds = kinds(model, &model.classes[class].id);
        let end = |id: &str| {
            model
                .associations
                .iter()
                .flat_map(|a| &a.ends)
                .find(|e| e.id == id)
        };
        let mut found: Vec<&'m AssociationEnd> = Vec::new();
        let mut known = Vec::new();
        for a in &model.associations {
            for r in &a.readings {
                let (Some(s), Some(o)) = (end(&r.subject), end(&r.object)) else {
                    continue;
                };
                known.push(format!(
                    "the {} {} the {}",
                    words(&s.name),
                    r.verb,
                    words(&o.name)
                ));
                let verb: Vec<String> = r.verb.split(' ').map(str::to_string).collect();
                let far = match rel {
                    // `the parcel that the house stands on`, from the house.
                    Rel::Object(w, _) => (w.len() > verb.len()
                        && w.ends_with(&verb)
                        && names(&w[..w.len() - verb.len()], s)
                        && kinds.contains(&s.participant)
                        && names(&head.words, o))
                    .then_some(o),
                    // `the house that stands on the parcel`, from the parcel.
                    Rel::Subject(v, object) => (*v == verb
                        && names(&object.words, o)
                        && kinds.contains(&o.participant)
                        && names(&head.words, s))
                    .then_some(s),
                };
                if let Some(f) = far
                    && !found.iter().any(|x| x.id == f.id)
                {
                    found.push(f);
                }
            }
        }
        let clause = match rel {
            Rel::Object(w, _) => format!("the {} that the {}", head.words.join(" "), w.join(" ")),
            Rel::Subject(v, o) => format!(
                "the {} that {} the {}",
                head.words.join(" "),
                v.join(" "),
                o.words.join(" ")
            ),
        };
        match found.as_slice() {
            [one] => Ok(one),
            [] => Err(Error::at(
                head.pos,
                if known.is_empty() {
                    format!(
                        "\"{clause}\": no association declares a reading (\"- the house contains the spaces\", after its ends)"
                    )
                } else {
                    format!(
                        "\"{clause}\" matches no reading of an association for a {}; declared: {}",
                        model.classes[class].name,
                        known.join("; ")
                    )
                },
            )),
            _ => Err(Error::at(
                head.pos,
                format!(
                    "\"{clause}\" matches several readings ({}): name the end instead",
                    found
                        .iter()
                        .map(|e| e.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
        }
    }

    /// `the parcel that the house stands on`: the object at that end.
    pub(super) fn relative(
        &self,
        scope: &Scope<'_>,
        head: &Name,
        rel: &Rel,
    ) -> Result<Expr, Error> {
        let far = self.relative_end(scope, head, rel)?;
        if far.multiplicity.upper != Some(1) {
            return Err(Error::at(
                head.pos,
                format!(
                    "the {0} are a list: read them with \"for each {1} that …, …\" or \"there is a {1} that … such that …\"",
                    words(&far.name),
                    head.words.join(" ")
                ),
            ));
        }
        Ok(Expr::Linked {
            end: far.id.clone(),
        })
    }

    /// `for each space that the house contains, …`, `there is a space that
    /// the house contains such that …`.
    pub(super) fn each(
        &self,
        scope: &Scope<'_>,
        all: bool,
        var: &Name,
        rel: &Rel,
        body: &syntax::Expr,
    ) -> Result<Expr, Error> {
        let far = self.relative_end(scope, var, rel)?;
        if far.multiplicity.upper == Some(1) {
            return Err(Error::at(
                var.pos,
                format!(
                    "the {} is one object: read it as \"the {} that …\"",
                    words(&far.name),
                    var.words.join(" ")
                ),
            ));
        }
        let (var, body) = self.linked_each(scope, var, &far.id, body)?;
        Ok(Expr::LinkedEach {
            all,
            var,
            end: far.id.clone(),
            body: Box::new(body),
        })
    }
}

/// The class and its superclasses.
fn kinds(model: &crate::ir::Model, class: &str) -> Vec<String> {
    let mut kinds = vec![class.to_string()];
    while let Some(sup) = model
        .classes
        .iter()
        .find(|c| Some(&c.id) == kinds.last())
        .and_then(|c| c.superclass.clone())
    {
        if kinds.contains(&sup) {
            break;
        }
        kinds.push(sup);
    }
    kinds
}
