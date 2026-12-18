//! Preferences (step 49): weighted, sourced conditions on a class of the
//! model or of a model it uses. The resolver names what is written; the
//! gate checks the conditions, the weights, the conflicts and the fixes, and
//! evaluates the preferences on instances (catalogue entries P.*).

use super::*;
use crate::ir::{Assignment, Preference};

impl Resolver {
    pub(super) fn preferences(
        &self,
        model: &Model,
        used: &[Model],
        doc: &Document,
    ) -> Vec<Preference> {
        if !doc.decls.iter().any(|d| matches!(d, Decl::Preference(_))) {
            return Vec::new();
        }
        // A catalogue reads the ends of the associations of the models it
        // uses too (`the number of the openings`).
        let mut with_ends = model.clone();
        with_ends
            .associations
            .extend(used.iter().flat_map(|m| m.associations.iter().cloned()));
        let model = &with_ends;
        let mut out: Vec<Preference> = Vec::new();
        for decl in &doc.decls {
            let Decl::Preference(p) = decl else {
                continue;
            };
            let Some(idx) = self.ok(self.class_index(&p.context)) else {
                continue;
            };
            let words: Vec<String> = p.name.split(' ').map(str::to_string).collect();
            let id = format!("{}.{}", p.context.text, camel(&words));
            if out.iter().any(|o| o.id == id) {
                self.note(Error::at(
                    p.name_pos,
                    format!(
                        "preference \"{}\" is already declared for {}",
                        p.name, p.context.text
                    ),
                ));
                continue;
            }
            let Some((weight, _)) = p.weight else {
                self.note(Error::at(
                    p.name_pos,
                    "a preference has a weight: write \"- weight N\" (1 to 100) after its condition",
                ));
                continue;
            };
            let Some(source) = p.source.clone() else {
                self.note(Error::at(
                    p.name_pos,
                    "a preference has a source: write \"- source \\\"…\\\"\" (a reference, a standard or a person)",
                ));
                continue;
            };
            let scope = Scope {
                model,
                class: Some(idx),
                params: &[],
                post: false,
                bound: None,
            };
            let Some(condition) = self.ok(self.expr(&scope, &p.condition)) else {
                continue;
            };
            let applies = match &p.applies {
                Some(a) => match self.ok(self.expr(&scope, a)) {
                    Some(e) => Some(e),
                    None => continue,
                },
                None => None,
            };
            let mut fix = Vec::new();
            let mut fine = true;
            for (target, value) in &p.fix {
                let Some(n) = self.ok(self.name(target)) else {
                    fine = false;
                    continue;
                };
                let Some(attr) = self.find_attr(model, Some(idx), &n) else {
                    self.note(
                        Error::at(
                            target.pos,
                            format!(
                                "{} has no attribute \"{}\"",
                                p.context.text,
                                target.words.join(" ")
                            ),
                        )
                        .about(
                            target.words.join(" "),
                            self.attr_names(model, Some(idx), false),
                        ),
                    );
                    fine = false;
                    continue;
                };
                // A fix sets values written as they are: it becomes a patch.
                let Some(value) = self.ok(self.literal(value).map_err(|e| {
                    Error::at(
                        target.pos,
                        format!(
                            "a fix sets a value written as it is (a number, a text, true, false or a value of an enumeration): {}",
                            e.message
                        ),
                    )
                })) else {
                    fine = false;
                    continue;
                };
                if let Some(d) = attr.decimals
                    && self.ok(super::fits(&value, d as u32, target.pos)).is_none()
                {
                    fine = false;
                    continue;
                }
                fix.push(Assignment {
                    target: attr.id.clone(),
                    value,
                });
            }
            if !fine {
                continue;
            }
            out.push(Preference {
                id,
                name: camel(&words),
                class: model.classes[idx].id.clone(),
                condition,
                weight,
                applies,
                conflicts: p.conflicts.iter().map(|(c, _)| c.clone()).collect(),
                source,
                fix,
                description: p.description.clone(),
            });
        }
        out
    }
}
