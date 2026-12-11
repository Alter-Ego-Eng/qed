//! OCL 2.4 as qed's semantic reference and exchange format
//! (`docs/guide/ocl.md`). People and LLMs write qed's controlled language;
//! OCL is read and written only to exchange constraints with other tools.
//! The subset is strict and two-valued: nothing is `null` or `invalid`.

mod export;
mod import;
pub mod syntax;

pub use export::export;
pub use import::{Imported, import};
