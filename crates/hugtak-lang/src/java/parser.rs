use pest::error::{InputLocation, LineColLocation};
use pest::iterators::Pair;
use pest::Parser;
use pest_derive::Parser;

use super::ast::*;
use super::options::JavaParserOptions;

#[derive(Parser)]
#[grammar = "src/java/grammar.pest"]
struct JavaGrammar;

/// A syntax error reported while parsing Java source.
#[derive(Debug)]
pub struct JavaParseError(pest::error::Error<Rule>);

impl JavaParseError {
    /// Return the half-open byte range associated with the parse failure.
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

    /// Return the one-based line and column of the parse failure.
    pub fn line_column(&self) -> (usize, usize) {
        match &self.0.line_col {
            LineColLocation::Pos(position) => *position,
            LineColLocation::Span(start, _) => *start,
        }
    }

    /// Return the human-readable parser diagnostic.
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

/// Parse the initial Java subset supported by Hugtak using default options.
///
/// The default source level is Java 25 and preview features are disabled.
pub fn parse(source: &str) -> Result<CompilationUnit, JavaParseError> {
    parse_with_options(source, &JavaParserOptions::default())
}

/// Parse Java source with an explicit language configuration.
///
/// The selected options are retained on the resulting compilation unit.
/// Syntax added in later milestones will be gated by the source level and
/// preview setting; the current grammar still accepts only its implemented
/// Java subset.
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
    let mut types = Vec::new();

    for pair in root.into_inner() {
        match pair.as_rule() {
            Rule::package_decl => package = Some(parse_package(pair)),
            Rule::import_decl => imports.push(parse_import(pair)),
            Rule::class_decl => types.push(TypeDeclaration::Class(parse_class(pair))),
            _ => {}
        }
    }

    Ok(CompilationUnit {
        source: SourceFile::new(std::sync::Arc::<str>::from(source)),
        options: *options,
        package,
        imports,
        types,
    })
}

fn span(pair: &Pair<Rule>) -> SourceSpan {
    SourceSpan {
        start: pair.as_span().start(),
        end: pair.as_span().end(),
    }
}

fn parse_package(pair: Pair<Rule>) -> PackageDeclaration {
    let source_span = span(&pair);
    let name = pair
        .into_inner()
        .find(|p| p.as_rule() == Rule::qualified_name)
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default();
    PackageDeclaration {
        name,
        span: source_span,
    }
}

fn parse_import(pair: Pair<Rule>) -> ImportDeclaration {
    let source_span = span(&pair);
    let text = pair.as_str();
    let is_static = text.trim_start().starts_with("import static ");
    let body = text.trim().trim_start_matches("import").trim();
    let body = if is_static {
        body.trim_start_matches("static").trim()
    } else {
        body
    };
    let body = body.trim_end_matches(';').trim();
    ImportDeclaration {
        name: body.trim_end_matches(".*").to_owned(),
        is_static,
        is_wildcard: body.ends_with(".*"),
        span: source_span,
    }
}

fn parse_class(pair: Pair<Rule>) -> ClassDeclaration {
    let source_span = span(&pair);
    let mut name = String::new();
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    let mut members = Vec::new();

    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::modifiers => (visibility, modifiers) = parse_modifiers(child),
            Rule::identifier => name = child.as_str().to_owned(),
            Rule::class_body => {
                for member in child.into_inner() {
                    if member.as_rule() == Rule::class_member {
                        if let Some(parsed) = parse_member(member) {
                            members.extend(parsed);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    ClassDeclaration {
        name,
        visibility,
        modifiers,
        members,
        span: source_span,
    }
}

fn parse_member(pair: Pair<Rule>) -> Option<Vec<ClassMember>> {
    let source_span = span(&pair);
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    let mut declaration = None;

    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::modifiers => (visibility, modifiers) = parse_modifiers(child),
            Rule::field_decl | Rule::method_decl | Rule::constructor_decl => {
                declaration = Some(child)
            }
            _ => {}
        }
    }

    let declaration = declaration?;
    match declaration.as_rule() {
        Rule::field_decl => {
            let mut type_name = String::new();
            let mut fields = Vec::new();
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_name => type_name = child.as_str().trim().to_owned(),
                    Rule::variable_declarator => {
                        let name = child
                            .into_inner()
                            .find(|p| p.as_rule() == Rule::identifier)
                            .map(|p| p.as_str().to_owned())?;
                        fields.push(ClassMember::Field(FieldDeclaration {
                            name,
                            type_name: type_name.clone(),
                            visibility,
                            modifiers: modifiers.clone(),
                            span: source_span,
                        }));
                    }
                    _ => {}
                }
            }
            Some(fields)
        }
        Rule::method_decl => {
            let mut return_type = String::new();
            let mut method_name = String::new();
            let mut parameters = Vec::new();
            let mut body = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_name => return_type = child.as_str().trim().to_owned(),
                    Rule::identifier => method_name = child.as_str().to_owned(),
                    Rule::formal_parameters => parameters = parse_parameters(child),
                    Rule::block => body = Some(span(&child)),
                    _ => {}
                }
            }
            Some(vec![ClassMember::Method(MethodDeclaration {
                name: method_name,
                return_type,
                parameters,
                visibility,
                modifiers,
                body,
                span: source_span,
            })])
        }
        Rule::constructor_decl => {
            let mut constructor_name = String::new();
            let mut parameters = Vec::new();
            let mut body = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::identifier => constructor_name = child.as_str().to_owned(),
                    Rule::formal_parameters => parameters = parse_parameters(child),
                    Rule::block => body = Some(span(&child)),
                    _ => {}
                }
            }
            Some(vec![ClassMember::Constructor(ConstructorDeclaration {
                name: constructor_name,
                parameters,
                visibility,
                modifiers,
                body,
                span: source_span,
            })])
        }
        _ => None,
    }
}

fn parse_parameters(pair: Pair<Rule>) -> Vec<Parameter> {
    pair.into_inner()
        .filter(|p| p.as_rule() == Rule::formal_parameter)
        .map(|param| {
            let parameter_span = span(&param);
            let mut type_name = String::new();
            let mut name = String::new();
            for child in param.into_inner() {
                match child.as_rule() {
                    Rule::type_name => type_name = child.as_str().to_owned(),
                    Rule::identifier => name = child.as_str().to_owned(),
                    _ => {}
                }
            }
            Parameter {
                name,
                type_name,
                span: parameter_span,
            }
        })
        .collect()
}

fn parse_modifiers(pair: Pair<Rule>) -> (Visibility, Vec<Modifier>) {
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    for modifier in pair.into_inner() {
        match modifier.as_str() {
            "public" => visibility = Visibility::Public,
            "protected" => visibility = Visibility::Protected,
            "private" => visibility = Visibility::Private,
            "static" => modifiers.push(Modifier::Static),
            "final" => modifiers.push(Modifier::Final),
            "abstract" => modifiers.push(Modifier::Abstract),
            "synchronized" => modifiers.push(Modifier::Synchronized),
            "native" => modifiers.push(Modifier::Native),
            "transient" => modifiers.push(Modifier::Transient),
            "volatile" => modifiers.push(Modifier::Volatile),
            "strictfp" => modifiers.push(Modifier::Strictfp),
            _ => {}
        }
    }
    (visibility, modifiers)
}
