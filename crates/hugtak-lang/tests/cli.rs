use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_FILE: AtomicUsize = AtomicUsize::new(0);

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hugtak"))
}

fn run_with_stdin(args: &[&str], source: &str) -> Output {
    let mut child = cli()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI should start");
    child
        .stdin
        .take()
        .expect("stdin should be piped")
        .write_all(source.as_bytes())
        .expect("source should be written");
    child.wait_with_output().expect("CLI should finish")
}

fn temporary_source_file(extension: &str, source: &str) -> PathBuf {
    let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "hugtak-cli-{}-{id}.{extension}",
        std::process::id()
    ));
    std::fs::write(&path, source).expect("temporary source should be written");
    path
}

#[test]
fn parses_source_from_stdin_with_explicit_language() {
    let output = run_with_stdin(&["ast", "--lang", "java"], "class FromStdin {}");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Class FromStdin"));
    assert!(output.stderr.is_empty());
}

#[test]
fn parses_java_file_with_language_inferred_from_extension() {
    let path = temporary_source_file("java", "record Point(int x, int y) {}");
    let output = cli()
        .args(["ast"])
        .arg(&path)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_file(&path);

    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("Record Point"));
}

#[test]
fn explicit_language_can_be_used_for_files_without_known_extensions() {
    let path = temporary_source_file("src", "class ExplicitLanguage {}");
    let output = cli()
        .args(["ast", "--lang", "java"])
        .arg(&path)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_file(&path);

    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("Class ExplicitLanguage"));
}

#[test]
fn requires_explicit_language_when_reading_stdin() {
    let output = run_with_stdin(&["ast"], "class MissingLanguage {}");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("cannot infer language from standard input"));
}

#[test]
fn reports_parse_errors_with_source_locations_and_nonzero_status() {
    let output = run_with_stdin(&["ast", "--lang", "java"], "class Broken {");
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("<stdin>:1:"));
    assert!(stderr.contains("error:"));
}

#[test]
fn rejects_unsupported_language() {
    let output = run_with_stdin(&["ast", "--lang", "kotlin"], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("unsupported language 'kotlin'"));
}

#[test]
fn clap_reports_invalid_arguments_with_usage_status() {
    let output = cli()
        .args(["ast", "--unknown"])
        .output()
        .expect("CLI should start");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("Usage:"));
}

#[test]
fn printer_options_are_forwarded_to_the_ast_printer() {
    let output = run_with_stdin(
        &["ast", "--lang", "java", "--spans", "--source-fragments"],
        "class C { void f() { return; } }",
    );
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(" @0.."));
    assert!(stdout.contains("source="));
}

#[test]
fn output_is_stable_for_snapshot_testing() {
    let first = run_with_stdin(&["ast", "--lang", "java"], "class Stable {}");
    let second = run_with_stdin(&["ast", "--lang", "java"], "class Stable {}");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn parses_multiple_files_and_labels_each_ast() {
    let first = temporary_source_file("java", "class First {}");
    let second = temporary_source_file("java", "class Second {}");
    let output = cli()
        .args(["ast"])
        .arg(&first)
        .arg(&second)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_file(&first);
    let _ = std::fs::remove_file(&second);

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(&format!("== {} ==", first.display())));
    assert!(stdout.contains("Class First"));
    assert!(stdout.contains(&format!("== {} ==", second.display())));
    assert!(stdout.contains("Class Second"));
}

#[test]
fn continues_after_a_bad_file_and_returns_failure() {
    let invalid = temporary_source_file("java", "class Broken {");
    let valid = temporary_source_file("java", "class StillParsed {}");
    let output = cli()
        .args(["ast"])
        .arg(&invalid)
        .arg(&valid)
        .output()
        .expect("CLI should start");
    let _ = std::fs::remove_file(&invalid);
    let _ = std::fs::remove_file(&valid);

    assert!(!output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("Class StillParsed"));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains(&format!("{}:", invalid.display())));
}

#[test]
fn rejects_repeated_stdin_input() {
    let output = cli()
        .args(["ast", "--lang", "java", "-", "-"])
        .output()
        .expect("CLI should start");
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("standard input ('-') may be specified only once"));
}
