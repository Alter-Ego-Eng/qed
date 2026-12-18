//! Preferences (step 49): `Preference "NAME" for a CLASS:`, its condition,
//! then its items in their one order.

use super::*;
use crate::ir::Preference;

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

pub(super) fn preference_block(p: &Preference, detail: Detail) -> Result<String> {
    let class = last_segment(&p.class);
    let mut s = format!(
        "Preference \"{}\" for {} {class}:\n  {}.\n",
        words(&p.name),
        article(class, false),
        condition(&p.id, &p.condition)?
    );
    s.push_str(&format!("  - weight {}\n", p.weight));
    if let Some(a) = &p.applies {
        s.push_str(&format!("  - applies if {}\n", condition(&p.id, a)?));
    }
    if !p.conflicts.is_empty() {
        let names: Vec<String> = p.conflicts.iter().map(|c| quoted(c)).collect();
        let joined = match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.concat(),
        };
        s.push_str(&format!("  - conflicts with {joined}\n"));
    }
    s.push_str(&format!("  - source {}\n", quoted(&p.source)));
    if !p.fix.is_empty() {
        let mut sets = Vec::new();
        for a in &p.fix {
            sets.push(format!(
                "set the {} to {}",
                words(last_segment(&a.target)),
                value(&p.id, &a.value, 0)?
            ));
        }
        s.push_str(&format!("  - fix: {}\n", sets.join(" and ")));
    }
    desc(&mut s, &p.description, "", detail);
    Ok(s)
}
