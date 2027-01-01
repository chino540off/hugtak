use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Args, Parser, Subcommand};
use hugtak_core::{Node, RelationRef};
use hugtak_fs::{Directory, JavaFile};
use hugtak_lang::graph::{add, new_project};
use hugtak_lang::java::{CompilationUnit, JavaAstPrinterOptions, print_java_ast};
use hugtak_lang::utils::{Language, ParseSourceError, ParsedUnit, parse_source};

#[derive(Debug, Parser)]
#[command(name = "hugtak", version, about = "Inspect and parse source projects")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Discover and parse all supported source files in a directory or Git repository.
    Parse(SourceArgs),

    /// Build and inspect the Hugtak model of a project.
    Model {
        #[command(subcommand)]
        command: ModelCommand,
    },
}

#[derive(Debug, Subcommand)]
enum ModelCommand {
    /// Parse all supported source files and print their merged declaration graph.
    Print(SourceArgs),
}

/// The sources to read, shared by every command.
#[derive(Debug, Args)]
struct SourceArgs {
    /// Local directory, source file, or Git repository URL.
    source: String,

    /// Git revision (commit, branch, or tag); only valid for Git URLs.
    #[arg(long)]
    revision: Option<String>,

    /// Also parse files excluded by .gitignore / .ignore files (local directories only).
    #[arg(long)]
    no_ignore: bool,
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
        Command::Parse(sources) => run_parse(&sources),
        Command::Model {
            command: ModelCommand::Print(sources),
        } => run_model_print(&sources),
    }
}

/// Prints the structural AST of every source file, then a summary.
fn run_parse(sources: &SourceArgs) -> Result<(), String> {
    let files = discover_sources(sources)?;
    let parsed = parse_sources(&files);
    for (path, unit) in &parsed.units {
        println!("== {} ==", path.display());
        print!(
            "{}",
            print_java_ast(
                unit,
                JavaAstPrinterOptions {
                    show_spans: false,
                    show_source_fragments: false,
                },
            )
        );
    }
    println!(
        "Parsed {}/{} source file(s).",
        parsed.units.len(),
        files.len()
    );
    parsed.result()
}

/// Prints only the declaration graph of every parsed file, merged into one
/// project. Parse errors are reported on stderr and make the command fail,
/// but the graph of the other files is still printed.
fn run_model_print(sources: &SourceArgs) -> Result<(), String> {
    let files = discover_sources(sources)?;
    let parsed = parse_sources(&files);

    // Freed, cycles included, when `graph` is dropped.
    let graph = new_project();
    for (_, unit) in &parsed.units {
        add(&graph, unit)
            .map_err(|error| format!("cannot build the declaration graph: {error}"))?;
    }
    print!("{}", graph.print());
    parsed.result()
}

/// Source files parsed successfully, and the errors of the others.
struct ParsedSources {
    units: Vec<(PathBuf, CompilationUnit)>,
    failures: Vec<String>,
}

impl ParsedSources {
    /// `Err` with every parse error, one per line, if any file failed.
    fn result(&self) -> Result<(), String> {
        if self.failures.is_empty() {
            Ok(())
        } else {
            Err(self.failures.join("\n"))
        }
    }
}

/// Parses every file, collecting units and `path:line:column` errors.
fn parse_sources(files: &[(PathBuf, Arc<str>)]) -> ParsedSources {
    let mut parsed = ParsedSources {
        units: Vec::new(),
        failures: Vec::new(),
    };
    for (path, content) in files {
        match parse_source(Language::Java, content) {
            Ok(ParsedUnit::Java(unit)) => parsed.units.push((path.clone(), unit)),
            Err(error) => {
                let location = match &error {
                    ParseSourceError::Java(error) => {
                        let (line, column) = error.line_column();
                        format!("{}:{line}:{column}", path.display())
                    }
                };
                parsed.failures.push(format!("{location}: error: {error}"));
            }
        }
    }
    parsed
}

/// Finds the supported source files of a local directory, a single local
/// file or a Git repository, sorted by path.
fn discover_sources(sources: &SourceArgs) -> Result<Vec<(PathBuf, Arc<str>)>, String> {
    let source = sources.source.as_str();
    let revision = sources.revision.as_deref();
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
                respect_ignore_files: !sources.no_ignore,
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
    Ok(java_files)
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
