//! Review projections of a model, for people: Mermaid diagrams, a Markdown
//! documentation page, and review pages that show what a change does.
//!
//! Everything here is a deterministic function of the IR. The projections are
//! read-only: they never feed back into the model.

pub mod changes;
pub mod diff;
pub mod mermaid;
pub mod page;
mod platform;
pub mod risk;
pub mod term;

pub use changes::{Item, Kind, badge, change_set};
pub use diff::{Change, ChangeKind, diff};
pub use page::{document, review};
pub use platform::platform;

/// A review page with `extra` (the rationale, the impact) under its title.
pub fn with_preface(page: &str, extra: &str) -> String {
    if extra.is_empty() {
        return page.to_string();
    }
    let (head, rest) = page.split_once("\n\n").unwrap_or((page, ""));
    let (title, rest) = rest.split_once("\n\n").unwrap_or((rest, ""));
    format!("{head}\n\n{title}\n\n{extra}{rest}")
}

/// The rationale as the requester gave it, labelled: qed never writes it.
pub fn rationale(because: &str) -> String {
    format!("Why (as requested): {}\n\n", because.trim())
}
