//! Traversal of a local filesystem directory tree.

use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

use hugtak_core::{Context, NodeRef};

use crate::errors::WalkError;
use crate::model::Directory;
use crate::utils::{add_link, file_node};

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

/// Build a filesystem node for one local regular file.
///
/// Unlike `walk`, this does not traverse the file's parent directory or any
/// sibling entries. The node path is relative to the file's parent directory.
pub fn walk_file(file: impl AsRef<Path>) -> Result<NodeRef, WalkError> {
    let path = fs::canonicalize(file)?;
    let metadata = fs::metadata(&path)?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "filesystem graph file root must be a regular file",
        )
        .into());
    }

    let relative_path = path
        .file_name()
        .map(Path::new)
        .expect("canonical file must have a file name")
        .to_path_buf();
    file_node(relative_path, metadata.len(), || {
        Ok(Arc::<str>::from(fs::read_to_string(&path)?))
    })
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
            let node = file_node(relative_path, metadata.len(), || {
                Ok(Arc::<str>::from(fs::read_to_string(&path)?))
            })?;
            add_link(&directory, node, context)?;
        }
    }

    Ok(directory)
}
