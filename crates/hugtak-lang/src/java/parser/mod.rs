//! Java parser: runs the pest grammar and turns its parse tree into the AST.
//!
//! The conversion is split by syntax area; each submodule exposes its
//! `parse_*` functions to the others with `pub(super)` visibility.

mod annotations;
mod compilation_unit;
mod expressions;
mod members;
mod parameters;
mod statements;
mod type_declarations;
mod types;

use pest::error::{InputLocation, LineColLocation};
use pest::iterators::Pair;
use pest::Parser;
use pest_derive::Parser;

use super::ast::*;
use super::options::JavaParserOptions;
use compilation_unit::{parse_import, parse_module, parse_package};
use expressions::parse_expression_node;
use type_declarations::parse_type_declaration;

#[derive(Parser)]
#[grammar = "src/java/grammar.pest"]
struct JavaGrammar;

/// A syntax error reported while parsing Java source.
#[derive(Debug)]
pub struct JavaParseError(pest::error::Error<Rule>);

impl JavaParseError {
    pub fn span(&self) -> SourceSpan {
        match &self.0.location {
            InputLocation::Pos(position) => SourceSpan {
                start: *position,
                end: *position,
            },
            InputLocation::Span((start, end)) => SourceSpan {
                start: *start,
                end: *end,
            },
        }
    }

    pub fn line_column(&self) -> (usize, usize) {
        match &self.0.line_col {
            LineColLocation::Pos(position) => *position,
            LineColLocation::Span(start, _) => *start,
        }
    }

    pub fn message(&self) -> String {
        self.0.to_string()
    }
}

impl std::fmt::Display for JavaParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for JavaParseError {}

/// Parse one Java expression and retain its original source spans.
pub fn parse_expression(source: &str) -> Result<Expression, JavaParseError> {
    let mut pairs = JavaGrammar::parse(Rule::expression, source).map_err(JavaParseError)?;
    let root = pairs
        .next()
        .expect("a successful expression has a root pair");
    let child = root.into_inner().next().expect("expression has a child");
    Ok(parse_expression_node(child))
}

pub fn parse(source: &str) -> Result<CompilationUnit, JavaParseError> {
    parse_with_options(source, &JavaParserOptions::default())
}

pub fn parse_with_options(
    source: &str,
    options: &JavaParserOptions,
) -> Result<CompilationUnit, JavaParseError> {
    let mut pairs = JavaGrammar::parse(Rule::compilation_unit, source).map_err(JavaParseError)?;
    let root = pairs
        .next()
        .expect("a successful compilation unit has a root pair");
    let mut package = None;
    let mut imports = Vec::new();
    let mut module = None;
    let mut types = Vec::new();

    for pair in root.into_inner() {
        match pair.as_rule() {
            Rule::package_decl => package = Some(parse_package(pair)),
            Rule::module_decl => module = Some(parse_module(pair)),
            Rule::import_decl => imports.push(parse_import(pair)),
            Rule::class_decl
            | Rule::interface_decl
            | Rule::enum_decl
            | Rule::record_decl
            | Rule::annotation_decl => {
                types.push(parse_type_declaration(pair));
            }
            _ => {}
        }
    }

    Ok(CompilationUnit {
        source: SourceFile::new(std::sync::Arc::<str>::from(source)),
        options: *options,
        package,
        imports,
        module,
        types,
    })
}

fn span(pair: &Pair<Rule>) -> SourceSpan {
    SourceSpan {
        start: pair.as_span().start(),
        end: pair.as_span().end(),
    }
}

fn expression_span(pair: &Pair<Rule>) -> SourceSpan {
    let text = pair.as_str();
    let trimmed = text.trim();
    let leading = text.len() - text.trim_start().len();
    let start = pair.as_span().start() + leading;
    SourceSpan {
        start,
        end: start + trimmed.len(),
    }
}
