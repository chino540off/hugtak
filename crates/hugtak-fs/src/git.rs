//! Traversal of a remote Git repository at a selected revision.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use git2::{ObjectType, Repository, Tree};
use hugtak_core::{Context, NodeRef};

use crate::errors::WalkError;
use crate::model::Directory;
use crate::utils::{add_link, file_node, source_content};

/// Fetch a remote repository and build a filesystem graph for its selected tree.
///
/// When `revision` is `None`, the repository's default checked-out revision is used.
/// Otherwise, `revision` may identify a commit, branch, or tag understood by
/// `git2::Repository::revparse_single`. Git submodules and symbolic links are
/// ignored, matching the behavior of the local filesystem walker.
pub fn walk(remote: &str, revision: Option<&str>) -> Result<Arc<Directory>, WalkError> {
    let temporary_directory = tempfile::tempdir()?;
    let repository = Repository::clone(remote, temporary_directory.path())?;
    let commit = match revision {
        Some(revision) => repository.revparse_single(revision)?.peel_to_commit()?,
        None => repository.head()?.peel_to_commit()?,
    };
    let tree = commit.tree()?;

    let context = Context::new();
    walk_tree(&repository, &tree, Path::new(""), &context)
}

fn walk_tree(
    repository: &Repository,
    tree: &Tree<'_>,
    directory_path: &Path,
    context: &Context,
) -> Result<Arc<Directory>, WalkError> {
    let directory = Arc::new(Directory {
        path: directory_path.to_path_buf(),
        relations: RwLock::new(Vec::new()),
        clients: RwLock::new(Vec::new()),
    });

    let mut entries = tree.iter().collect::<Vec<_>>();
    entries.sort_by(|left, right| left.name_bytes().cmp(right.name_bytes()));

    for entry in entries {
        let Some(name) = git_path_component(entry.name_bytes()) else {
            continue;
        };
        let path = directory_path.join(name);

        match entry.kind() {
            Some(ObjectType::Tree) => {
                let child_tree = repository.find_tree(entry.id())?;
                let child = walk_tree(repository, &child_tree, &path, context)?;
                let target: NodeRef = child;
                add_link(&directory, target, context)?;
            }
            Some(ObjectType::Blob) if entry.filemode() != 0o120000 => {
                let blob = repository.find_blob(entry.id())?;
                let node = file_node(path, blob.size() as u64, || source_content(blob.content()))?;
                add_link(&directory, node, context)?;
            }
            _ => {}
        }
    }

    Ok(directory)
}

#[cfg(unix)]
fn git_path_component(name: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;

    Some(Path::new(std::ffi::OsStr::from_bytes(name)).to_path_buf())
}

#[cfg(not(unix))]
fn git_path_component(name: &[u8]) -> Option<PathBuf> {
    Some(PathBuf::from(String::from_utf8_lossy(name).into_owned()))
}
