use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hugtak_lang::java::{print_java_ast, JavaAstPrinterOptions};
use hugtak_lang::utils::{parse_source, resolve_language, ParsedUnit};

#[derive(Debug, Parser)]
#[command(name = "hugtak", version, about = "Inspect language ASTs")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Parse source and print its structural AST.
    Ast {
        /// Source language. Inferred from each file extension when possible.
        #[arg(long, short)]
        lang: Option<String>,

        /// Include source byte spans in the AST output.
        #[arg(long)]
        spans: bool,

        /// Include source text for opaque AST regions.
        #[arg(long = "source-fragments")]
        source_fragments: bool,

        /// Input source files. Use '-' for standard input; stdin is used when omitted.
        #[arg(value_name = "FILE", num_args = 0..)]
        files: Vec<PathBuf>,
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
        Command::Ast {
            lang,
            spans,
            source_fragments,
            files,
        } => run_ast(lang.as_deref(), spans, source_fragments, files),
    }
}

fn run_ast(
    explicit_language: Option<&str>,
    spans: bool,
    source_fragments: bool,
    files: Vec<PathBuf>,
) -> Result<(), String> {
    let inputs = if files.is_empty() {
        vec![PathBuf::from("-")]
    } else {
        files
    };

    if inputs.iter().filter(|path| *path == Path::new("-")).count() > 1 {
        return Err("error: standard input ('-') may be specified only once".to_owned());
    }

    let multiple_inputs = inputs.len() > 1;
    let mut failures = Vec::new();

    for input in inputs {
        let language = match resolve_language(
            explicit_language,
            if input == Path::new("-") {
                None
            } else {
                Some(&input)
            },
        ) {
            Ok(language) => language,
            Err(error) => {
                failures.push(format!("{}: error: {error}", input.display()));
                continue;
            }
        };

        let (source_name, source) = match read_source(&input) {
            Ok(source) => source,
            Err(error) => {
                failures.push(error);
                continue;
            }
        };

        let parsed = match parse_source(language, &source) {
            Ok(parsed) => parsed,
            Err(error) => {
                let location = match &error {
                    hugtak_lang::utils::ParseSourceError::Java(error) => {
                        let (line, column) = error.line_column();
                        format!("{}:{line}:{column}", source_name.display())
                    }
                };
                failures.push(format!("{location}: error: {error}"));
                continue;
            }
        };

        if multiple_inputs {
            println!("== {} ==", source_name.display());
        }

        let options = JavaAstPrinterOptions {
            show_spans: spans,
            show_source_fragments: source_fragments,
        };
        match parsed {
            ParsedUnit::Java(unit) => print!("{}", print_java_ast(&unit, options)),
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn read_source(input: &Path) -> Result<(PathBuf, String), String> {
    if input != Path::new("-") {
        let source = fs::read_to_string(input)
            .map_err(|error| format!("{}: error: {error}", input.display()))?;
        return Ok((input.to_owned(), source));
    }

    let mut source = String::new();
    io::stdin()
        .read_to_string(&mut source)
        .map_err(|error| format!("<stdin>: error: {error}"))?;
    Ok((PathBuf::from("<stdin>"), source))
}
