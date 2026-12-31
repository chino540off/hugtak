//! Traversal of a local filesystem directory tree.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hugtak_core::{Context, NodeRef};
use ignore::WalkBuilder;

use crate::errors::WalkError;
use crate::model::Directory;
use crate::utils::{add_link, file_node};

/// Options controlling a local filesystem walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkOptions {
    /// Skip entries excluded by `.gitignore`, `.ignore` and `.git/info/exclude`
    /// files, including those found in parent directories of the root.
    ///
    /// `.gitignore` files are honoured even outside a Git repository. The
    /// user's global Git excludes file is deliberately not read, so results do
    /// not depend on the machine running the walk. Defaults to `true`.
    pub respect_ignore_files: bool,
}

impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            respect_ignore_files: true,
        }
    }
}

/// Recursively walk a local directory and return its root Hugtak node, using
/// the default [`WalkOptions`].
///
/// Child nodes are kept alive by their corresponding Link structures.
/// Symbolic links, special filesystem entries and `.git` directories are
/// ignored, as are entries excluded by ignore files.
pub fn walk(root: impl AsRef<Path>) -> Result<Arc<Directory>, WalkError> {
    walk_with_options(root, &WalkOptions::default())
}

/// Recursively walk a local directory with explicit [`WalkOptions`].
///
/// Symbolic links, special filesystem entries and `.git` directories are
/// always ignored. Hidden files are included unless an ignore file excludes
/// them.
pub fn walk_with_options(
    root: impl AsRef<Path>,
    options: &WalkOptions,
) -> Result<Arc<Directory>, WalkError> {
    let root_path = fs::canonicalize(root)?;
    if !fs::metadata(&root_path)?.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "filesystem graph root must be a directory",
        )
        .into());
    }

    let context = Context::new();
    let root_directory = Directory::new(PathBuf::new());
    let mut directories: HashMap<PathBuf, Arc<Directory>> = HashMap::new();
    directories.insert(root_path.clone(), Arc::clone(&root_directory));

    let mut builder = WalkBuilder::new(&root_path);
    builder
        .standard_filters(options.respect_ignore_files)
        .hidden(false)
        .git_global(false)
        .require_git(false)
        .follow_links(false)
        .sort_by_file_name(|left, right| left.cmp(right))
        .filter_entry(|entry| entry.file_name() != ".git");

    for entry in builder.build() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => match error.into_io_error() {
                Some(error) => return Err(error.into()),
                // Errors without an I/O cause come from malformed ignore
                // files; they must not abort the traversal.
                None => continue,
            },
        };
        if entry.depth() == 0 {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        let Some(parent) = path.parent().and_then(|parent| directories.get(parent)) else {
            continue;
        };
        let parent = Arc::clone(parent);
        let relative_path = path
            .strip_prefix(&root_path)
            .expect("walked entries are inside the traversal root")
            .to_path_buf();

        if file_type.is_dir() {
            let directory = Directory::new(relative_path);
            let target: NodeRef = directory.clone();
            add_link(&parent, target, &context)?;
            directories.insert(path.to_path_buf(), directory);
        } else if file_type.is_file() {
            let size = fs::metadata(path)?.len();
            let node = file_node(relative_path, size, || {
                Ok(Arc::<str>::from(fs::read_to_string(path)?))
            })?;
            add_link(&parent, node, &context)?;
        }
    }

    Ok(root_directory)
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
