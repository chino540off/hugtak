//! Utilities shared by filesystem traversal backends.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use hugtak_core::{attach_structure, set_structure_other, Context, NodeRef, StructureRef};

use crate::errors::WalkError;
use crate::model::{Directory, File, JavaFile, Link};

/// Build the appropriate Hugtak node for a regular file.
///
/// The content loader is invoked only for Java source files, keeping file
/// reading and UTF-8 conversion in one place without loading other files.
pub(crate) fn file_node(
    path: PathBuf,
    size: u64,
    load_content: impl FnOnce() -> Result<Arc<str>, WalkError>,
) -> Result<NodeRef, WalkError> {
    if path
        .extension()
        .is_some_and(|extension| extension == "java")
    {
        Ok(Arc::new(JavaFile {
            path,
            size,
            content: load_content()?,
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        }))
    } else {
        Ok(Arc::new(File {
            path,
            size,
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        }))
    }
}

/// Convert invalid UTF-8 source content into a traversal error.
pub(crate) fn source_content(bytes: &[u8]) -> Result<Arc<str>, WalkError> {
    std::str::from_utf8(bytes)
        .map(Arc::<str>::from)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error).into())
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
