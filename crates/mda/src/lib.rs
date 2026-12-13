//! MDA lowering: a platform-independent domain model (PIM, the IR) and a
//! target profile become a platform-specific model (PSM, [`qed_model::psm`]).
//!
//! The lowering is a pure, deterministic function, organised as passes:
//! 1. storage: tables, columns, keys and check constraints;
//! 2. API: one resource per concrete class, one operation per state machine
//!    event, and a health check;
//! 3. security: authentication on every operation but the health check,
//!    TLS, network policy and secret references;
//! 4. observability: logs, traces and metrics, and a span name per operation;
//! 5. scaling and deployment: replicas and the running components.
//!
//! Platform decisions are taken here, once; cartridges only print the PSM.

mod lower;
pub mod profile;

pub use lower::{LowerError, lower};
pub use profile::Profile;
pub use qed_model::naming::{plural, snake};
