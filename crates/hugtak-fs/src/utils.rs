//! Utilities shared by filesystem traversal backends.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use hugtak_core::{attach_structure, set_structure_other, Context, NodeRef, StructureRef};

use crate::errors::WalkError;
use crate::model::{Directory, File, JavaFile, Link};

/// Detect Java source files from their filesystem extension.
pub(crate) fn is_java_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "java")
}

/// Build the appropriate Hugtak node for a regular file.
pub(crate) fn file_node(path: PathBuf, size: u64) -> NodeRef {
    if is_java_source(&path) {
        Arc::new(JavaFile {
            path,
            size,
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        })
    } else {
        Arc::new(File {
            path,
            size,
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        })
    }
}

/// Attach a link from a directory to a strongly-owned child node.
pub(crate) fn add_link(
    parent: &Arc<Directory>,
    target: NodeRef,
    context: &Context,
) -> Result<(), WalkError> {
    let link = Arc::new(Link {
        parent: RwLock::new(None),
        children: RwLock::new(Vec::new()),
        other: RwLock::new(context.undefined()),
        clients: RwLock::new(Vec::new()),
    });
    let parent_ref: NodeRef = parent.clone();
    let link_ref: StructureRef = link;
    attach_structure(&parent_ref, &link_ref)?;
    set_structure_other(&link_ref, &target)?;
    Ok(())
}
