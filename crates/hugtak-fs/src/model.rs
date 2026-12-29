//! Filesystem-specific Hugtak node and structure models.

use std::path::PathBuf;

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
/// Parsing is intentionally left to a higher-level Hugtak model.
#[hugtak_core::node]
pub struct JavaFile {
    /// Path relative to the root passed to walk.
    pub path: PathBuf,
    /// File size in bytes.
    pub size: u64,
}

/// A directory entry connecting its parent directory to a child node.
///
/// The target is stored in the Hugtak structure's `other` field.
#[hugtak_core::structure]
pub struct Link {}
