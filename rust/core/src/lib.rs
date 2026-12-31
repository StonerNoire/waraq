//! Waraq's engine: the script, the standard, page breaks, checks, and every file format.
//! It is the Rust twin of Sources/WaraqCore, which the Mac app uses. Tests hold the two together.
pub mod emphasis;
pub mod error;
pub mod flow;
pub mod linter;
pub mod model;
pub mod paginator;
pub mod smart;
pub mod standard;
pub mod text;

pub mod import;

pub use emphasis::{Emphasis, Run};
pub use error::ImportError;
pub use model::*;
