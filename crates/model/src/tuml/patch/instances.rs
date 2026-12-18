//! Patching instances (step 38a): `Add:` writes new instances, or values not
//! yet written of an instance that exists.

use super::*;
use crate::tuml::syntax::InstanceDecl;

/// The index of the instance named `instance`.
pub(super) fn find(doc: &Document, instance: &str) -> Option<usize> {
    doc.decls
        .iter()
        .position(|d| matches!(d, Decl::Instance(i) if i.name.text == instance))
}

/// `Add:` of an instance: a new one, or new values of one that exists.
pub(super) fn add(doc: &mut Document, new: &InstanceDecl, d: &Decl) -> Result<(), Error> {
    match find(doc, &new.name.text) {
        None => doc.decls.push(d.clone()),
        Some(i) => {
            let Decl::Instance(old) = &mut doc.decls[i] else {
                unreachable!("found an instance")
            };
            if old.class.text != new.class.text {
                return Err(Error::at(
                    new.class.pos,
                    format!(
                        "{} is a {}, not a {}",
                        new.name.text, old.class.text, new.class.text
                    ),
                ));
            }
            for slot in &new.slots {
                if old.slots.iter().any(|s| s.name.words == slot.name.words) {
                    return Err(Error::at(
                        slot.name.pos,
                        format!(
                            "the {} of {} is already written; use \"Replace:\" to change it",
                            slot.name.words.join(" "),
                            new.name.text
                        ),
                    ));
                }
                old.slots.push(slot.clone());
            }
            if new.description.is_some() {
                old.description = new.description.clone();
            }
        }
    }
    Ok(())
}
