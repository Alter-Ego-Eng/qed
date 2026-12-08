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
