//! Filesystem models and local and Git repository traversal for Hugtak.

pub mod errors;
#[cfg(feature = "git")]
pub mod git;
pub mod local;
pub mod model;
mod utils;

pub use errors::WalkError;
pub use local::{walk, walk_file};
pub use model::{Directory, File, JavaFile, Link};
