//! Filesystem-specific Hugtak node and structure models.

use std::path::PathBuf;
use std::sync::Arc;

/// A directory in the scanned filesystem.
#[hugtak_core::node]
pub struct Directory {
    /// Path relative to the root passed to walk.
    pub path: PathBuf,
}

/// A regular file in the scanned filesystem.
#[hugtak_core::node]
pub struct File {
    /// Path relative to the root passed to walk.
    pub path: PathBuf,
    /// File size in bytes.
    pub size: u64,
}

/// A Java source file in the scanned filesystem.
///
/// Source content is owned by the node so parsing does not depend on the
/// original filesystem or Git checkout remaining available.
#[hugtak_core::node]
pub struct JavaFile {
    /// Path relative to the root passed to walk.
    pub path: PathBuf,
    /// File size in bytes.
    pub size: u64,
    /// UTF-8 source content captured during traversal.
    pub content: Arc<str>,
}

/// A directory entry connecting its parent directory to a child node.
///
/// The target is stored in the Hugtak structure's other field.
#[hugtak_core::structure]
pub struct Link {}
