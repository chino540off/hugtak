use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hugtak"))
}

#[test]
fn parse_discovers_and_parses_java_files_in_a_directory() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-parse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("nested")).unwrap();
    std::fs::write(root.join("Main.java"), "class Main {}").unwrap();
    std::fs::write(root.join("nested/Helper.java"), "class Helper {}").unwrap();
    std::fs::write(root.join("README.md"), "# ignored").unwrap();

    let output = cli()
        .arg("parse")
        .arg(&root)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Class Main"));
    assert!(stdout.contains("Class Helper"));
    assert!(stdout.contains("Parsed 2/2 source file(s)."));
}

#[test]
fn parse_accepts_a_single_java_file_without_scanning_siblings() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-single-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("Single.java");
    std::fs::write(&path, "class SingleFile {}").unwrap();
    std::fs::write(root.join("Broken.java"), [0xff, 0xfe]).unwrap();

    let output = cli()
        .arg("parse")
        .arg(&path)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Class SingleFile")
    );
}

#[test]
fn parse_reports_invalid_sources_and_continues() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-invalid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Broken.java"), "class Broken {").unwrap();
    std::fs::write(root.join("Valid.java"), "class Valid {}").unwrap();

    let output = cli()
        .arg("parse")
        .arg(&root)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(!output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stdout.contains("Class Valid"));
    assert!(stdout.contains("Parsed 1/2 source file(s)."));
    assert!(stderr.contains("Broken.java:1:"));
}

#[test]
fn parse_rejects_revision_for_local_sources() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-revision-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    let output = cli()
        .args(["parse", root.to_str().unwrap(), "--revision", "main"])
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("--revision can only be used")
    );
}

#[test]
fn parse_skips_gitignored_files_unless_no_ignore_is_given() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-ignore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("generated")).unwrap();
    std::fs::write(root.join(".gitignore"), "generated/\n").unwrap();
    std::fs::write(root.join("Main.java"), "class Main {}").unwrap();
    std::fs::write(root.join("generated/Stub.java"), "class Stub {}").unwrap();

    let default_output = cli()
        .arg("parse")
        .arg(&root)
        .output()
        .expect("CLI should start");
    let no_ignore_output = cli()
        .arg("parse")
        .arg(&root)
        .arg("--no-ignore")
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(default_output.status.success());
    let stdout = String::from_utf8(default_output.stdout).unwrap();
    assert!(stdout.contains("Class Main"));
    assert!(!stdout.contains("Class Stub"));
    assert!(stdout.contains("Parsed 1/1 source file(s)."));

    assert!(no_ignore_output.status.success());
    let stdout = String::from_utf8(no_ignore_output.stdout).unwrap();
    assert!(stdout.contains("Class Stub"));
    assert!(stdout.contains("Parsed 2/2 source file(s)."));
}

/// Two files of package `demo`, in a directory unique to `name` (tests run
/// in parallel).
fn graph_project(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("hugtak-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(
        root.join("a/First.java"),
        "package demo; class First { int x; }",
    )
    .unwrap();
    std::fs::write(root.join("Second.java"), "package demo; class Second {}").unwrap();
    root
}

#[test]
fn model_print_prints_only_the_merged_declaration_graph() {
    let root = graph_project("model-print");

    let output = cli()
        .args(["model", "print"])
        .arg(&root)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "\
Global
└── Encapsulate → Namespace(demo)
    ├── Encapsulate → Class(Second)
    └── Encapsulate → Class(First)
        └── Attribute(x): int → Undefined
"
    );
}

#[test]
fn model_print_reports_parse_errors_and_prints_the_other_files() {
    let root = std::env::temp_dir().join(format!("hugtak-cli-graph-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Broken.java"), "class Broken {").unwrap();
    std::fs::write(root.join("Valid.java"), "class Valid {}").unwrap();

    let output = cli()
        .args(["model", "print"])
        .arg(&root)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Global\n└── Encapsulate → Class(Valid)\n"
    );
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("Broken.java:1:")
    );
}

#[test]
fn parse_prints_asts_but_not_the_graph() {
    let root = graph_project("parse-no-graph");

    let output = cli()
        .arg("parse")
        .arg(&root)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_dir_all(&root);

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Class First"));
    assert!(!stdout.contains("Encapsulate"));
    assert!(stdout.ends_with("Parsed 2/2 source file(s).\n"));
}
