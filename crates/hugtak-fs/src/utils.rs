//! Utilities shared by filesystem traversal backends.

use std::path::Path;

/// Detect Java source files from their filesystem extension.
pub(crate) fn is_java_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "java")
}
