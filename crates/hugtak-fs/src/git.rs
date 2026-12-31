//! Traversal of a remote Git repository at a selected revision.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use git2::build::RepoBuilder;
use git2::{FetchOptions, ObjectType, Repository, Tree};
use hugtak_core::{Context, NodeRef};

use crate::errors::WalkError;
use crate::model::Directory;
use crate::utils::{add_link, file_node, source_content};

/// Fetch a remote repository and build a filesystem graph for its selected tree.
///
/// The repository is cloned bare into a temporary directory: only Git objects
/// are fetched, no working tree is checked out. When `revision` is `None` and
/// the remote is reached over the network (`http(s)://`, `ssh://`, `git://`
/// or `user@host:path`), the clone is shallow (depth 1), fetching only the
/// default branch's latest commit.
///
/// Otherwise, `revision` may identify a commit, branch, or tag understood by
/// `git2::Repository::revparse_single`; a remote branch name such as
/// `develop` is also resolved as `origin/develop`. Git submodules and symbolic
/// links are ignored, matching the behavior of the local filesystem walker.
pub fn walk(remote: &str, revision: Option<&str>) -> Result<Arc<Directory>, WalkError> {
    let temporary_directory = tempfile::tempdir()?;

    let mut fetch_options = FetchOptions::new();
    if revision.is_none() && is_network_remote(remote) {
        fetch_options.depth(1);
    }
    let repository = RepoBuilder::new()
        .bare(true)
        .fetch_options(fetch_options)
        .clone(remote, temporary_directory.path())?;

    let commit = match revision {
        Some(revision) => resolve_revision(&repository, revision)?.peel_to_commit()?,
        None => repository.head()?.peel_to_commit()?,
    };
    let tree = commit.tree()?;

    let context = Context::new();
    walk_tree(&repository, &tree, Path::new(""), &context)
}

/// Resolve `revision` directly, then as a remote-tracking branch of `origin`.
fn resolve_revision<'repository>(
    repository: &'repository Repository,
    revision: &str,
) -> Result<git2::Object<'repository>, git2::Error> {
    repository.revparse_single(revision).or_else(|error| {
        repository
            .revparse_single(&format!("origin/{revision}"))
            .map_err(|_| error)
    })
}

/// Whether `remote` uses a network transport, for which shallow fetches are
/// supported. Local paths and `file://` URLs always get a full clone.
fn is_network_remote(remote: &str) -> bool {
    const SCHEMES: [&str; 5] = ["https://", "http://", "ssh://", "git://", "git+ssh://"];
    if SCHEMES.iter().any(|scheme| remote.starts_with(scheme)) {
        return true;
    }
    // scp-like syntax: `user@host:path`.
    match (remote.find('@'), remote.find(':')) {
        (Some(at), Some(colon)) => at < colon && !remote.contains("://"),
        _ => false,
    }
}

fn walk_tree(
    repository: &Repository,
    tree: &Tree<'_>,
    directory_path: &Path,
    context: &Context,
) -> Result<Arc<Directory>, WalkError> {
    let directory = Directory::new(directory_path.to_path_buf());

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

#[cfg(test)]
mod tests {
    use super::is_network_remote;

    #[test]
    fn detects_network_remotes() {
        assert!(is_network_remote("https://github.com/example/project.git"));
        assert!(is_network_remote("ssh://git@example.com/project.git"));
        assert!(is_network_remote("git@github.com:example/project.git"));
        assert!(!is_network_remote("/tmp/repository"));
        assert!(!is_network_remote("file:///tmp/repository"));
        assert!(!is_network_remote("./relative/repo"));
    }
}
