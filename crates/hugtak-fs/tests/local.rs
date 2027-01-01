use std::fs;
use std::sync::Arc;

use hugtak_core::{Node, RelationRef, Structure};
use hugtak_fs::{Directory, File, JavaFile};

fn link_target_path(link: Arc<dyn Structure>) -> std::path::PathBuf {
    let target = link.other().read().unwrap().clone();
    if let Some(directory) = target.as_any().downcast_ref::<Directory>() {
        directory.path.clone()
    } else if let Some(file) = target.as_any().downcast_ref::<File>() {
        file.path.clone()
    } else if let Some(file) = target.as_any().downcast_ref::<JavaFile>() {
        file.path.clone()
    } else {
        panic!("unexpected filesystem node type");
    }
}

#[test]
fn walks_nested_directories_and_files() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(root.join("README.md"), "Hugtak").unwrap();
    fs::write(root.join("src/lib.rs"), "pub fn example() {}").unwrap();

    let graph = hugtak_fs::local::walk(root).unwrap();
    let root_node: &dyn Node = graph.as_ref();
    assert!(root_node.as_any().is::<Directory>());
    assert_eq!(graph.relations().read().unwrap().len(), 3);

    let source_directory = graph
        .relations()
        .read()
        .unwrap()
        .iter()
        .find_map(|relation| match relation {
            RelationRef::Structure(link) => (link_target_path(Arc::clone(link))
                == std::path::Path::new("src"))
            .then(|| link.other().read().unwrap().clone()),
            RelationRef::Behavior(_) => None,
        })
        .unwrap();
    let source_directory = source_directory
        .as_any()
        .downcast_ref::<Directory>()
        .unwrap();
    assert_eq!(source_directory.path, std::path::PathBuf::from("src"));
    assert_eq!(source_directory.relations().read().unwrap().len(), 1);
}

#[test]
fn represents_java_sources_without_parsing_them() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let source = "this is deliberately not valid Java";
    fs::write(temporary_directory.path().join("Sample.java"), source).unwrap();

    let root = hugtak_fs::local::walk(temporary_directory.path()).unwrap();
    let relations = root.relations().read().unwrap();
    let java_file = relations.iter().find_map(|relation| match relation {
        RelationRef::Structure(link) => {
            let target = link.other().read().unwrap().clone();
            target
                .as_any()
                .downcast_ref::<JavaFile>()
                .map(|file| (file.path.clone(), file.size, Arc::clone(&file.content)))
        }
        RelationRef::Behavior(_) => None,
    });
    let (path, size, content) = java_file.unwrap();
    assert_eq!(path, std::path::PathBuf::from("Sample.java"));
    assert_eq!(size, source.len() as u64);
    assert_eq!(&*content, source);
}

#[test]
fn represents_other_regular_files_as_file_nodes() {
    let temporary_directory = tempfile::tempdir().unwrap();
    fs::write(temporary_directory.path().join("notes.txt"), "hello").unwrap();

    let root = hugtak_fs::local::walk(temporary_directory.path()).unwrap();
    let relations = root.relations().read().unwrap();
    let file = relations.iter().find_map(|relation| match relation {
        RelationRef::Structure(link) => {
            let target = link.other().read().unwrap().clone();
            target
                .as_any()
                .downcast_ref::<File>()
                .map(|file| file.path.clone())
        }
        RelationRef::Behavior(_) => None,
    });
    assert_eq!(file, Some(std::path::PathBuf::from("notes.txt")));
}

#[test]
fn does_not_follow_symbolic_links() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("outside.txt"), "outside").unwrap();

    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), temporary_directory.path().join("linked")).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(outside.path(), temporary_directory.path().join("linked"))
        .unwrap();

    let root = hugtak_fs::local::walk(temporary_directory.path()).unwrap();
    assert!(root.relations().read().unwrap().is_empty());
}

#[test]
fn rejects_a_file_as_the_root() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let file = temporary_directory.path().join("not-a-directory");
    fs::write(&file, "content").unwrap();

    let result = hugtak_fs::local::walk(file);
    assert!(matches!(
        result,
        Err(hugtak_fs::WalkError::Io(ref error))
            if error.kind() == std::io::ErrorKind::InvalidInput
    ));
}

#[test]
fn link_target_is_owned_by_the_hugtak_structure() {
    let temporary_directory = tempfile::tempdir().unwrap();
    fs::write(temporary_directory.path().join("owned.txt"), "content").unwrap();

    let root = hugtak_fs::local::walk(temporary_directory.path()).unwrap();
    let link = match &root.relations().read().unwrap()[0] {
        RelationRef::Structure(link) => Arc::clone(link),
        RelationRef::Behavior(_) => panic!("expected a filesystem link"),
    };
    let target = link.other().read().unwrap().clone();
    assert!(target.as_any().is::<File>());
}

#[test]
fn walks_a_single_java_file_without_scanning_siblings() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let source = temporary_directory.path().join("Selected.java");
    fs::write(&source, "class Selected {}").unwrap();
    fs::write(temporary_directory.path().join("Broken.java"), [0xff, 0xfe]).unwrap();

    let node = hugtak_fs::local::walk_file(&source).unwrap();
    let java = node.as_any().downcast_ref::<JavaFile>().unwrap();
    assert_eq!(java.path, std::path::PathBuf::from("Selected.java"));
    assert_eq!(&*java.content, "class Selected {}");
}

#[test]
fn rejects_a_directory_as_a_single_file_root() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let result = hugtak_fs::local::walk_file(temporary_directory.path());
    assert!(matches!(
        result,
        Err(hugtak_fs::WalkError::Io(ref error))
            if error.kind() == std::io::ErrorKind::InvalidInput
    ));
}

fn child_paths(directory: &Directory) -> Vec<std::path::PathBuf> {
    directory
        .relations()
        .read()
        .unwrap()
        .iter()
        .filter_map(|relation| match relation {
            RelationRef::Structure(link) => Some(link_target_path(Arc::clone(link))),
            RelationRef::Behavior(_) => None,
        })
        .collect()
}

#[test]
fn respects_gitignore_files_by_default() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/Generated.java"), "class Generated {}").unwrap();
    fs::write(root.join("debug.log"), "noise").unwrap();
    fs::write(root.join("Main.java"), "class Main {}").unwrap();

    let graph = hugtak_fs::local::walk(root).unwrap();

    assert_eq!(
        child_paths(&graph),
        vec![
            std::path::PathBuf::from(".gitignore"),
            std::path::PathBuf::from("Main.java"),
        ]
    );
}

#[test]
fn respects_nested_gitignore_files() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::create_dir(root.join("module")).unwrap();
    fs::write(root.join("module/.gitignore"), "build/\n").unwrap();
    fs::create_dir(root.join("module/build")).unwrap();
    fs::write(root.join("module/build/Out.java"), "class Out {}").unwrap();
    fs::write(root.join("module/Kept.java"), "class Kept {}").unwrap();

    let graph = hugtak_fs::local::walk(root).unwrap();
    let module = graph.relations().read().unwrap()[0].clone();
    let RelationRef::Structure(module) = module else {
        panic!("expected a directory link");
    };
    let module = module.other().read().unwrap().clone();
    let module = module.as_any().downcast_ref::<Directory>().unwrap();

    assert_eq!(
        child_paths(module),
        vec![
            std::path::PathBuf::from("module/.gitignore"),
            std::path::PathBuf::from("module/Kept.java"),
        ]
    );
}

#[test]
fn can_disable_ignore_files() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.join("debug.log"), "noise").unwrap();

    let options = hugtak_fs::WalkOptions {
        respect_ignore_files: false,
    };
    let graph = hugtak_fs::local::walk_with_options(root, &options).unwrap();

    assert_eq!(
        child_paths(&graph),
        vec![
            std::path::PathBuf::from(".gitignore"),
            std::path::PathBuf::from("debug.log"),
        ]
    );
}

#[test]
fn always_skips_git_metadata() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(root.join("Main.java"), "class Main {}").unwrap();

    let options = hugtak_fs::WalkOptions {
        respect_ignore_files: false,
    };
    let graph = hugtak_fs::local::walk_with_options(root, &options).unwrap();

    assert_eq!(
        child_paths(&graph),
        vec![std::path::PathBuf::from("Main.java")]
    );
}

#[test]
fn filesystem_graphs_can_be_printed() {
    let temporary_directory = tempfile::tempdir().unwrap();
    let root = temporary_directory.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/Main.java"), "class Main {}").unwrap();
    fs::write(root.join("notes.txt"), "hello").unwrap();

    let graph = hugtak_fs::local::walk(root).unwrap();
    let graph: hugtak_core::NodeRef = graph;

    assert_eq!(
        hugtak_core::print_graph(&graph),
        "\
Directory(\"\")
├── Link → File(\"notes.txt\", 5 bytes)
└── Link → Directory(\"src\")
    └── Link → JavaFile(\"src/Main.java\", 13 bytes)
"
    );
}
