#![cfg(feature = "git")]

use std::fs;
use std::sync::Arc;

use git2::{IndexAddOption, Repository, Signature};
use hugtak_core::{Node, RelationRef};
use hugtak_fs::{git, Directory, File, JavaFile};
use rstest::{fixture, rstest};

#[fixture]
fn repository() -> (tempfile::TempDir, git2::Oid, git2::Oid) {
    let temporary_directory = tempfile::tempdir().unwrap();
    let repository = Repository::init(temporary_directory.path()).unwrap();
    let signature = Signature::now("Hugtak tests", "hugtak@example.com").unwrap();

    fs::write(temporary_directory.path().join("Old.java"), "class Old {}").unwrap();
    fs::create_dir(temporary_directory.path().join("src")).unwrap();
    fs::write(
        temporary_directory.path().join("src/lib.rs"),
        "pub fn old() {}",
    )
    .unwrap();

    let mut index = repository.index().unwrap();
    index
        .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
        .unwrap();
    let first_tree_id = index.write_tree().unwrap();
    let first_commit = {
        let first_tree = repository.find_tree(first_tree_id).unwrap();
        repository
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                "first revision",
                &first_tree,
                &[],
            )
            .unwrap()
    };

    fs::write(temporary_directory.path().join("new.txt"), "new content").unwrap();
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
        .unwrap();
    let second_tree_id = index.write_tree().unwrap();
    let second_commit = {
        let second_tree = repository.find_tree(second_tree_id).unwrap();
        let parent = repository.find_commit(first_commit).unwrap();
        repository
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                "second revision",
                &second_tree,
                &[&parent],
            )
            .unwrap()
    };

    (temporary_directory, first_commit, second_commit)
}

fn child_paths(directory: &Directory) -> Vec<std::path::PathBuf> {
    directory
        .relations()
        .read()
        .unwrap()
        .iter()
        .filter_map(|relation| match relation {
            RelationRef::Structure(link) => {
                let target = link.other().read().unwrap().clone();
                if let Some(directory) = target.as_any().downcast_ref::<Directory>() {
                    Some(directory.path.clone())
                } else if let Some(file) = target.as_any().downcast_ref::<File>() {
                    Some(file.path.clone())
                } else {
                    target
                        .as_any()
                        .downcast_ref::<JavaFile>()
                        .map(|file| file.path.clone())
                }
            }
            RelationRef::Behavior(_) => None,
        })
        .collect()
}

#[rstest]
fn walks_the_default_remote_revision(repository: (tempfile::TempDir, git2::Oid, git2::Oid)) {
    let (temporary_directory, _first, _second) = repository;
    let root = git::walk(temporary_directory.path().to_str().unwrap(), None).unwrap();

    assert!(root.as_any().is::<Directory>());
    assert_eq!(
        child_paths(&root),
        vec![
            std::path::PathBuf::from("Old.java"),
            std::path::PathBuf::from("new.txt"),
            std::path::PathBuf::from("src")
        ]
    );

    let java = root
        .relations()
        .read()
        .unwrap()
        .iter()
        .find_map(|relation| match relation {
            RelationRef::Structure(link) => {
                let target = link.other().read().unwrap().clone();
                target
                    .as_any()
                    .downcast_ref::<JavaFile>()
                    .map(|file| Arc::clone(&file.content))
            }
            RelationRef::Behavior(_) => None,
        })
        .unwrap();
    assert_eq!(&*java, "class Old {}");

    let source_paths = root
        .relations()
        .read()
        .unwrap()
        .iter()
        .find_map(|relation| match relation {
            RelationRef::Structure(link) => {
                let target = link.other().read().unwrap().clone();
                target
                    .as_any()
                    .downcast_ref::<Directory>()
                    .filter(|directory| directory.path == std::path::Path::new("src"))
                    .map(child_paths)
            }
            RelationRef::Behavior(_) => None,
        })
        .unwrap();
    assert_eq!(source_paths, vec![std::path::PathBuf::from("src/lib.rs")]);
}

#[rstest]
fn walks_an_explicit_commit_revision(repository: (tempfile::TempDir, git2::Oid, git2::Oid)) {
    let (temporary_directory, first, _second) = repository;
    let revision = first.to_string();
    let root = git::walk(
        temporary_directory.path().to_str().unwrap(),
        Some(&revision),
    )
    .unwrap();

    assert_eq!(
        child_paths(&root),
        vec![
            std::path::PathBuf::from("Old.java"),
            std::path::PathBuf::from("src")
        ]
    );
    let target = match &root.relations().read().unwrap()[0] {
        RelationRef::Structure(link) => link.other().read().unwrap().clone(),
        RelationRef::Behavior(_) => panic!("expected a file link"),
    };
    assert!(target.as_any().is::<JavaFile>());
    assert_eq!(
        &*target.as_any().downcast_ref::<JavaFile>().unwrap().content,
        "class Old {}"
    );
}

#[rstest]
fn rejects_an_unknown_revision(repository: (tempfile::TempDir, git2::Oid, git2::Oid)) {
    let (temporary_directory, _first, _second) = repository;

    let result = git::walk(
        temporary_directory.path().to_str().unwrap(),
        Some("this-revision-does-not-exist"),
    );

    assert!(matches!(result, Err(hugtak_fs::WalkError::Git(_))));
}
