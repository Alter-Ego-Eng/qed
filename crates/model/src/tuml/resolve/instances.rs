//! Instances (step 38a): the objects a model writes, resolved against its
//! classes and associations and those of the models it uses. The resolver
//! names what is written; the gate checks it (types, ranges, objects,
//! multiplicities, rules: catalogue entries I.*).

use super::*;
use crate::ir::{Datum, Instance, Slot};
use crate::tuml::names::last_segment;
use syntax::Expr as SynExpr;

/// What a slot can name: an attribute, or the far end of an association.
enum Feature<'m> {
    Attribute(&'m Attribute),
    End(&'m crate::ir::AssociationEnd),
}

impl Feature<'_> {
    fn id(&self) -> &str {
        match self {
            Feature::Attribute(a) => &a.id,
            Feature::End(e) => &e.id,
        }
    }
    fn name(&self) -> &str {
        match self {
            Feature::Attribute(a) => &a.name,
            Feature::End(e) => &e.name,
        }
    }
    /// Whether it holds several values: a list attribute, or an end of more
    /// than one object.
    fn many(&self) -> bool {
        let m = match self {
            Feature::Attribute(a) => &a.multiplicity,
            Feature::End(e) => &e.multiplicity,
        };
        m.upper != Some(1)
    }
    fn enumeration(&self) -> Option<&str> {
        match self {
            Feature::Attribute(Attribute {
                r#type: TypeRef::EnumTypeRef { target },
                ..
            }) => Some(target),
            _ => None,
        }
    }
}

impl Resolver {
    /// The instances `doc` writes, each with its values in the order of its
    /// class: the attributes (the superclasses' first), then the far ends of
    /// the associations, in the order of the models.
    pub(super) fn instances(&self, model: &Model, used: &[Model], doc: &Document) -> Vec<Instance> {
        let associations: Vec<&Association> = model
            .associations
            .iter()
            .chain(used.iter().flat_map(|m| m.associations.iter()))
            .collect();
        let mut out = Vec::new();
        for decl in &doc.decls {
            let Decl::Instance(i) = decl else {
                continue;
            };
            let Some(idx) = self.ok(self.class_index(&i.class)) else {
                continue;
            };
            let mut lineage = vec![idx];
            while let Some(s) = model.classes[*lineage.last().unwrap_or(&idx)]
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied())
                .filter(|s| !lineage.contains(s))
            {
                lineage.push(s);
            }
            let ids: Vec<&str> = lineage
                .iter()
                .map(|&c| model.classes[c].id.as_str())
                .collect();
            let mut features: Vec<Feature> = lineage
                .iter()
                .rev()
                .flat_map(|&c| model.classes[c].attrs.iter().map(Feature::Attribute))
                .collect();
            for a in &associations {
                for (k, end) in a.ends.iter().enumerate() {
                    if a.ends.len() != 2 {
                        break;
                    }
                    let near = &a.ends[1 - k.min(1)];
                    if ids.contains(&near.participant.as_str()) {
                        features.push(Feature::End(end));
                    }
                }
            }
            let mut slots: Vec<(usize, Slot)> = Vec::new();
            for slot in &i.slots {
                let n = camel(&slot.name.words);
                // By its name, or another name of an attribute or end (step 37a).
                let Some(k) = features.iter().position(|f| f.name() == n).or_else(|| {
                    features.iter().position(|f| match f {
                        Feature::Attribute(a) => a.synonyms.contains(&n),
                        Feature::End(e) => e.synonyms.contains(&n),
                    })
                }) else {
                    self.note(
                        Error::at(
                            slot.name.pos,
                            format!(
                                "a {} has no attribute or association end \"{}\"",
                                i.class.text,
                                slot.name.words.join(" ")
                            ),
                        )
                        .about(
                            slot.name.words.join(" "),
                            features.iter().map(|f| words(f.name())),
                        ),
                    );
                    continue;
                };
                let feature = &features[k];
                let mut values = Vec::new();
                for v in &slot.values {
                    // A value written by another name (step 37a): read as
                    // the value.
                    let canonical;
                    let v = match (feature.enumeration(), v) {
                        (Some(e), SynExpr::Upper(name)) => {
                            match self
                                .value_synonyms
                                .get(last_segment(e))
                                .and_then(|m| m.get(&name.text))
                            {
                                Some(value) => {
                                    canonical = SynExpr::Upper(Ident {
                                        text: value.clone(),
                                        pos: name.pos,
                                    });
                                    &canonical
                                }
                                None => v,
                            }
                        }
                        _ => v,
                    };
                    if let (Some(e), SynExpr::Upper(name)) = (feature.enumeration(), v)
                        && let Some(literals) = self.enums.get(last_segment(e))
                        && !literals.contains(&name.text)
                    {
                        self.note(
                            Error::at(name.pos, format!("{} is not a value of {e}", name.text))
                                .about(&name.text, literals.iter().cloned()),
                        );
                        continue;
                    }
                    if let Some(d) = self.ok(datum(feature, v)) {
                        values.push(d);
                    }
                }
                if values.len() < slot.values.len() {
                    continue;
                }
                let value = if feature.many() || values.len() > 1 {
                    Datum::ListDatum { items: values }
                } else {
                    values.remove(0)
                };
                slots.push((
                    k,
                    Slot {
                        feature: feature.id().to_string(),
                        value,
                    },
                ));
            }
            slots.sort_by_key(|s| s.0);
            out.push(Instance {
                name: i.name.text.clone(),
                class: model.classes[idx].id.clone(),
                description: i.description.clone(),
                slots: slots.into_iter().map(|s| s.1).collect(),
            });
        }
        out
    }
}

/// A value as written: a number, a text, true or false, a value of the
/// attribute's enumeration, or the name of an instance.
fn datum(feature: &Feature, v: &SynExpr) -> Result<Datum, Error> {
    let literal = |e: Expr| match e {
        Expr::IntLit { value } => Datum::IntDatum { value },
        Expr::DecimalLit { value } => Datum::DecimalDatum { value },
        _ => unreachable!("a number is an integer or a decimal"),
    };
    // A measure with decimals holds no finer value (`2.405` with 2).
    let fine = |text: &str, pos: Pos| match feature {
        Feature::Attribute(Attribute {
            decimals: Some(d), ..
        }) => super::fits(&number(text, false, pos)?, *d as u32, pos),
        _ => Ok(()),
    };
    match v {
        SynExpr::Number(text, pos) => {
            fine(text, *pos)?;
            Ok(literal(number(text, false, *pos)?))
        }
        SynExpr::Negative(x) => match x.as_ref() {
            SynExpr::Number(text, pos) => {
                fine(text, *pos)?;
                Ok(literal(number(text, true, *pos)?))
            }
            _ => Err(not_a_value(v)),
        },
        SynExpr::Text(s) => Ok(Datum::TextDatum { value: s.clone() }),
        SynExpr::Bool(b) => Ok(Datum::BoolDatum { value: *b }),
        SynExpr::Upper(name) => Ok(match feature.enumeration() {
            Some(e) => Datum::LiteralDatum {
                literal: format!("{e}.{}", name.text),
            },
            None => Datum::ObjectDatum {
                instance: name.text.clone(),
            },
        }),
        _ => Err(not_a_value(v)),
    }
}

fn not_a_value(v: &SynExpr) -> Error {
    Error::at(
        syntax_pos(v),
        "expected a value: a number, a text in quotes, true or false, a value of an enumeration or the name of an instance",
    )
}
