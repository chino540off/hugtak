//! Traversal of a local filesystem directory tree.

use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

use hugtak_core::{attach_structure, set_structure_other, Context, NodeRef, StructureRef};

use crate::errors::WalkError;
use crate::model::{Directory, File, JavaFile, Link};
use crate::utils::is_java_source;

/// Recursively walk a local directory and return its root Hugtak node.
///
/// Child nodes are kept alive by their corresponding Link structures.
/// Symbolic links and special filesystem entries are ignored.
pub fn walk(root: impl AsRef<Path>) -> Result<Arc<Directory>, WalkError> {
    let root_path = fs::canonicalize(root)?;
    if !fs::metadata(&root_path)?.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "filesystem graph root must be a directory",
        )
        .into());
    }

    let context = Context::new();
    walk_directory(&root_path, &root_path, &context)
}

fn walk_directory(
    root_path: &Path,
    directory_path: &Path,
    context: &Context,
) -> Result<Arc<Directory>, WalkError> {
    let relative_path = directory_path
        .strip_prefix(root_path)
        .expect("directory must be inside traversal root")
        .to_path_buf();
    let directory = Arc::new(Directory {
        path: relative_path,
        relations: RwLock::new(Vec::new()),
        clients: RwLock::new(Vec::new()),
    });

    let mut entries = fs::read_dir(directory_path)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let file_type = entry.file_type()?;
        let path = entry.path();

        if file_type.is_dir() {
            let child = walk_directory(root_path, &path, context)?;
            let target: NodeRef = child;
            add_link(&directory, target, context)?;
        } else if file_type.is_file() {
            let metadata = entry.metadata()?;
            let relative_path = path
                .strip_prefix(root_path)
                .expect("file must be inside traversal root")
                .to_path_buf();
            let child: NodeRef = if is_java_source(&path) {
                Arc::new(JavaFile {
                    path: relative_path,
                    size: metadata.len(),
                    relations: RwLock::new(Vec::new()),
                    clients: RwLock::new(Vec::new()),
                })
            } else {
                Arc::new(File {
                    path: relative_path,
                    size: metadata.len(),
                    relations: RwLock::new(Vec::new()),
                    clients: RwLock::new(Vec::new()),
                })
            };
            add_link(&directory, child, context)?;
        }
    }

    Ok(directory)
}

fn add_link(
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
