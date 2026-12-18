//! Patching preferences (step 49): added, replaced by name, and removed with
//! `Remove from a Room: - Preference "NAME"`. Their class may be declared in
//! a model this one uses, so they are found by name, not under their class.

use super::*;

/// The index of the preference named `name` for `class`.
pub(super) fn find(doc: &Document, name: &str, class: &str) -> Option<usize> {
    doc.decls
        .iter()
        .position(|d| matches!(d, Decl::Preference(p) if p.name == name && p.context.text == class))
}

fn names_for(doc: &Document, class: &str) -> String {
    let names: Vec<String> = doc
        .decls
        .iter()
        .filter_map(|d| match d {
            Decl::Preference(p) if p.context.text == class => Some(format!("\"{}\"", p.name)),
            _ => None,
        })
        .collect();
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

/// `Add:` of a preference: a new one.
pub(super) fn add(doc: &mut Document, d: &Decl) -> Result<(), Error> {
    let Decl::Preference(p) = d else {
        unreachable!("a preference")
    };
    if find(doc, &p.name, &p.context.text).is_some() {
        return Err(Error::at(
            p.name_pos,
            format!(
                "preference \"{}\" already exists for {}; use \"Replace:\" to change it",
                p.name, p.context.text
            ),
        ));
    }
    doc.decls.push(d.clone());
    Ok(())
}

/// `Replace:` of a preference: the one of the same name and class.
pub(super) fn replace(doc: &mut Document, d: &Decl) -> Result<(), Error> {
    let Decl::Preference(p) = d else {
        unreachable!("a preference")
    };
    let Some(i) = find(doc, &p.name, &p.context.text) else {
        return Err(Error::at(
            p.name_pos,
            format!(
                "{} has no preference \"{}\" in this model; its preferences are: {}",
                p.context.text,
                p.name,
                names_for(doc, &p.context.text)
            ),
        ));
    };
    doc.decls[i] = d.clone();
    Ok(())
}

/// `Remove from a CLASS: - Preference "NAME"`.
pub(super) fn remove(doc: &mut Document, ty: &Ident, name: &str, pos: Pos) -> Result<(), Error> {
    let Some(i) = find(doc, name, &ty.text) else {
        return Err(Error::at(
            pos,
            format!(
                "{} has no preference \"{name}\" in this model; its preferences are: {}",
                ty.text,
                names_for(doc, &ty.text)
            ),
        ));
    };
    doc.decls.remove(i);
    Ok(())
}
