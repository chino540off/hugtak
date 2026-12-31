use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use hugtak_core::{Node, RelationRef};
use hugtak_fs::{Directory, JavaFile};
use hugtak_lang::java::{print_java_ast, JavaAstPrinterOptions};
use hugtak_lang::utils::{parse_source, Language, ParsedUnit};

#[derive(Debug, Parser)]
#[command(name = "hugtak", version, about = "Inspect and parse source projects")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Discover and parse all supported source files in a directory or Git repository.
    Parse {
        /// Local directory, source file, or Git repository URL.
        source: String,

        /// Git revision (commit, branch, or tag); only valid for Git URLs.
        #[arg(long)]
        revision: Option<String>,

        /// Also parse files excluded by .gitignore / .ignore files (local directories only).
        #[arg(long)]
        no_ignore: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Parse {
            source,
            revision,
            no_ignore,
        } => run_parse(&source, revision.as_deref(), no_ignore),
    }
}

fn run_parse(source: &str, revision: Option<&str>, no_ignore: bool) -> Result<(), String> {
    let mut java_files = Vec::new();

    if is_git_remote(source) {
        let root = hugtak_fs::git::walk(source, revision)
            .map_err(|error| format!("cannot walk Git repository '{source}': {error}"))?;
        collect_java_files(&root, &mut java_files)?;
    } else {
        if revision.is_some() {
            return Err("--revision can only be used with a Git repository URL".to_owned());
        }

        let path = Path::new(source);
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("cannot access '{}': {error}", path.display()))?;
        if canonical.is_dir() {
            let options = hugtak_fs::WalkOptions {
                respect_ignore_files: !no_ignore,
            };
            let root = hugtak_fs::local::walk_with_options(&canonical, &options)
                .map_err(|error| error.to_string())?;
            collect_java_files(&root, &mut java_files)?;
        } else if canonical.is_file() {
            let node =
                hugtak_fs::local::walk_file(&canonical).map_err(|error| error.to_string())?;
            if let Some(file) = node.as_any().downcast_ref::<JavaFile>() {
                java_files.push((file.path.clone(), Arc::clone(&file.content)));
            }
        } else {
            return Err(format!(
                "'{}' is not a file or directory",
                canonical.display()
            ));
        }
    }

    java_files.sort_by(|left, right| left.0.cmp(&right.0));
    if java_files.is_empty() {
        return Err(format!("no supported source files found in '{source}'"));
    }

    let mut failures = Vec::new();
    let mut parsed_count = 0usize;
    for (path, content) in &java_files {
        match parse_source(Language::Java, content) {
            Ok(ParsedUnit::Java(unit)) => {
                println!("== {} ==", path.display());
                print!(
                    "{}",
                    print_java_ast(
                        &unit,
                        JavaAstPrinterOptions {
                            show_spans: false,
                            show_source_fragments: false,
                        },
                    )
                );
                parsed_count += 1;
            }
            Err(error) => {
                let location = match &error {
                    hugtak_lang::utils::ParseSourceError::Java(error) => {
                        let (line, column) = error.line_column();
                        format!("{}:{line}:{column}", path.display())
                    }
                };
                failures.push(format!("{location}: error: {error}"));
            }
        }
    }

    println!("Parsed {parsed_count}/{} source file(s).", java_files.len());
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn collect_java_files(
    directory: &Directory,
    files: &mut Vec<(PathBuf, Arc<str>)>,
) -> Result<(), String> {
    let relations = directory
        .relations()
        .read()
        .map_err(|_| {
            format!(
                "filesystem graph lock poisoned at '{}'",
                directory.path.display()
            )
        })?
        .clone();

    for relation in relations {
        let RelationRef::Structure(link) = relation else {
            continue;
        };
        let target = link
            .other()
            .read()
            .map_err(|_| {
                format!(
                    "filesystem link lock poisoned at '{}'",
                    directory.path.display()
                )
            })?
            .clone();

        if let Some(file) = target.as_any().downcast_ref::<JavaFile>() {
            files.push((file.path.clone(), Arc::clone(&file.content)));
        } else if let Some(child) = target.as_any().downcast_ref::<Directory>() {
            collect_java_files(child, files)?;
        }
    }

    Ok(())
}

fn is_git_remote(source: &str) -> bool {
    source.starts_with("https://")
        || source.starts_with("http://")
        || source.starts_with("ssh://")
        || source.starts_with("git://")
        || source.starts_with("git@")
}
