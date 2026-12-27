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

fn parse_package(pair: Pair<Rule>) -> PackageDeclaration {
    let source_span = span(&pair);
    let mut name = String::new();
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualified_name => name = child.as_str().to_owned(),
            Rule::annotation => annotations.push(parse_annotation(child)),
            _ => {}
        }
    }
    PackageDeclaration {
        name,
        annotations,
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

fn parse_module(pair: Pair<Rule>) -> ModuleDeclaration {
    let source_span = span(&pair);
    let raw_source = pair.as_str();
    let module_keyword = raw_source.rfind("module").unwrap_or(0);
    let is_open = raw_source[..module_keyword].split_whitespace().last() == Some("open");
    let mut name = String::new();
    let mut annotations = Vec::new();
    let mut directives = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualified_name if name.is_empty() => name = child.as_str().to_owned(),
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::module_directive => {
                let directive_span = span(&child);
                let raw = child.as_str().to_owned();
                let directive_pair = child.into_inner().next();
                let kind = directive_pair.as_ref().map(|p| p.as_rule());
                let names: Vec<String> = directive_pair
                    .map(|directive| {
                        directive
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::qualified_name)
                            .map(|p| p.as_str().to_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                let directive = match kind {
                    Some(Rule::requires_directive) => ModuleDirective::Requires {
                        module: names.first().cloned().unwrap_or_default(),
                        is_static: raw.split_whitespace().any(|v| v == "static"),
                        is_transitive: raw.split_whitespace().any(|v| v == "transitive"),
                        span: directive_span,
                    },
                    Some(Rule::exports_directive) => ModuleDirective::Exports {
                        package: names.first().cloned().unwrap_or_default(),
                        targets: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    Some(Rule::opens_directive) => ModuleDirective::Opens {
                        package: names.first().cloned().unwrap_or_default(),
                        targets: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    Some(Rule::uses_directive) => ModuleDirective::Uses {
                        service: names.first().cloned().unwrap_or_default(),
                        span: directive_span,
                    },
                    Some(Rule::provides_directive) => ModuleDirective::Provides {
                        service: names.first().cloned().unwrap_or_default(),
                        implementations: names.into_iter().skip(1).collect(),
                        span: directive_span,
                    },
                    _ => continue,
                };
                directives.push(directive);
            }
            _ => {}
        }
    }
    ModuleDeclaration {
        name,
        is_open,
        annotations,
        directives,
        span: source_span,
    }
}
fn parse_type_declaration(pair: Pair<Rule>) -> TypeDeclaration {
    match pair.as_rule() {
        Rule::class_decl => TypeDeclaration::Class(parse_class(pair)),
        Rule::interface_decl => {
            let header = parse_type_header(&pair);
            let members = pair
                .clone()
                .into_inner()
                .find(|p| p.as_rule() == Rule::interface_body)
                .map(|body| {
                    body.into_inner()
                        .filter(|p| p.as_rule() == Rule::interface_member)
                        .flat_map(parse_interface_member)
                        .collect()
                })
                .unwrap_or_default();
            TypeDeclaration::Interface(InterfaceDeclaration { header, members })
        }
        Rule::enum_decl => {
            let header = parse_type_header(&pair);
            let mut constants = Vec::new();
            let mut members = Vec::new();
            if let Some(body) = pair
                .clone()
                .into_inner()
                .find(|p| p.as_rule() == Rule::enum_body)
            {
                for child in body.into_inner() {
                    match child.as_rule() {
                        Rule::enum_constants => {
                            for item in child
                                .into_inner()
                                .filter(|p| p.as_rule() == Rule::enum_constant)
                            {
                                let item_span = span(&item);
                                let mut name = String::new();
                                let mut annotations = Vec::new();
                                let mut arguments = None;
                                let mut constant_members = Vec::new();
                                for part in item.into_inner() {
                                    match part.as_rule() {
                                        Rule::identifier => name = part.as_str().to_owned(),
                                        Rule::annotation => {
                                            annotations.push(parse_annotation(part))
                                        }
                                        Rule::enum_arguments => arguments = Some(span(&part)),
                                        Rule::class_body => {
                                            constant_members = part
                                                .into_inner()
                                                .filter(|p| p.as_rule() == Rule::class_member)
                                                .flat_map(|p| parse_member(p).unwrap_or_default())
                                                .collect();
                                        }
                                        _ => {}
                                    }
                                }
                                constants.push(EnumConstant {
                                    name,
                                    annotations,
                                    arguments,
                                    members: constant_members,
                                    span: item_span,
                                });
                            }
                        }
                        Rule::class_member => {
                            if let Some(parsed) = parse_member(child) {
                                members.extend(parsed);
                            }
                        }
                        _ => {}
                    }
                }
            }
            TypeDeclaration::Enum(EnumDeclaration {
                header,
                constants,
                members,
            })
        }
        Rule::record_decl => {
            let header = parse_type_header(&pair);
            let mut components = Vec::new();
            let mut members = Vec::new();
            for child in pair.clone().into_inner() {
                match child.as_rule() {
                    Rule::record_components => {
                        components = child
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::record_component)
                            .map(parse_record_component)
                            .collect()
                    }
                    Rule::record_body => {
                        members = child
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::record_member)
                            .flat_map(|p| parse_member(p).unwrap_or_default())
                            .collect();
                    }
                    _ => {}
                }
            }
            TypeDeclaration::Record(RecordDeclaration {
                header,
                components,
                members,
            })
        }
        Rule::annotation_decl => {
            let header = parse_type_header(&pair);
            let members = pair
                .clone()
                .into_inner()
                .find(|p| p.as_rule() == Rule::annotation_body)
                .map(|body| {
                    body.into_inner()
                        .filter(|p| p.as_rule() == Rule::annotation_member)
                        .map(parse_annotation_member)
                        .collect()
                })
                .unwrap_or_default();
            TypeDeclaration::Annotation(AnnotationDeclaration { header, members })
        }
        _ => unreachable!("only type declaration rules are passed here"),
    }
}

fn parse_type_header(pair: &Pair<Rule>) -> TypeHeader {
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    let mut name = String::new();
    let mut type_parameters = Vec::new();
    let mut extends = Vec::new();
    let mut implements = Vec::new();
    let mut permits = Vec::new();
    let mut annotations = Vec::new();

    for child in pair.clone().into_inner() {
        match child.as_rule() {
            Rule::modifiers => (visibility, modifiers) = parse_modifiers(child),
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::identifier => name = child.as_str().to_owned(),
            Rule::type_parameters => type_parameters = parse_type_parameters(child),
            Rule::class_extends | Rule::interface_extends => {
                extends.extend(
                    child
                        .into_inner()
                        .filter(|p| p.as_rule() == Rule::type_name)
                        .map(parse_java_type),
                );
            }
            Rule::class_implements | Rule::enum_implements | Rule::record_implements => {
                implements.extend(
                    child
                        .into_inner()
                        .filter(|p| p.as_rule() == Rule::type_list)
                        .flat_map(|list| list.into_inner())
                        .filter(|p| p.as_rule() == Rule::type_name)
                        .map(parse_java_type),
                );
            }
            Rule::class_permits => {
                permits.extend(
                    child
                        .into_inner()
                        .filter(|p| p.as_rule() == Rule::type_list)
                        .flat_map(|list| list.into_inner())
                        .filter(|p| p.as_rule() == Rule::type_name)
                        .map(parse_java_type),
                );
            }
            _ => {}
        }
    }

    TypeHeader {
        name,
        visibility,
        modifiers,
        type_parameters,
        extends,
        implements,
        permits,
        annotations,
        span: span(pair),
    }
}

fn parse_interface_member(pair: Pair<Rule>) -> Vec<InterfaceMember> {
    let source_span = span(&pair);
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    let mut annotations = Vec::new();
    let mut declaration = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::modifiers => (visibility, modifiers) = parse_modifiers(child),
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::field_decl
            | Rule::method_decl
            | Rule::class_decl
            | Rule::interface_decl
            | Rule::enum_decl
            | Rule::record_decl
            | Rule::annotation_decl => declaration = Some(child),
            _ => {}
        }
    }
    let Some(declaration) = declaration else {
        return Vec::new();
    };
    match declaration.as_rule() {
        Rule::class_decl
        | Rule::interface_decl
        | Rule::enum_decl
        | Rule::record_decl
        | Rule::annotation_decl => {
            let mut ty = parse_type_declaration(declaration);
            prepend_type_annotations(&mut ty, annotations);
            vec![InterfaceMember::NestedType(Box::new(ty))]
        }
        Rule::method_decl => {
            let mut return_type = String::new();
            let mut return_ty = None;
            let mut name = String::new();
            let mut type_parameters = Vec::new();
            let mut parameters = Vec::new();
            let mut receiver = None;
            let mut throws = Vec::new();
            let mut body = None;
            let mut body_ast = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_parameters => type_parameters = parse_type_parameters(child),
                    Rule::type_name => {
                        return_type = child.as_str().trim().to_owned();
                        return_ty = Some(parse_java_type(child));
                    }
                    Rule::identifier => name = child.as_str().to_owned(),
                    Rule::formal_parameters => {
                        (receiver, parameters) = parse_formal_parameters(child);
                    }
                    Rule::type_list => {
                        throws = child
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::type_name)
                            .map(parse_java_type)
                            .collect();
                    }
                    Rule::block => {
                        body = Some(span(&child));
                        body_ast = Some(parse_block(child));
                    }
                    _ => {}
                }
            }
            vec![InterfaceMember::Method(MethodDeclaration {
                name,
                annotations: annotations.clone(),
                type_parameters,
                return_type,
                return_ty: return_ty.expect("interface method has a return type"),
                parameters,
                receiver,
                throws,
                visibility,
                modifiers,
                body,
                body_ast,
                span: source_span,
            })]
        }
        Rule::field_decl => {
            let mut ty = None;
            let mut type_name = String::new();
            let mut fields = Vec::new();
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_name => {
                        type_name = child.as_str().trim().to_owned();
                        ty = Some(parse_java_type(child));
                    }
                    Rule::variable_declarator => {
                        if let Some(name) = child
                            .into_inner()
                            .find(|p| p.as_rule() == Rule::identifier)
                            .map(|p| p.as_str().to_owned())
                        {
                            fields.push(InterfaceMember::Field(FieldDeclaration {
                                name,
                                type_name: type_name.clone(),
                                ty: ty.clone().unwrap(),
                                annotations: annotations.clone(),
                                visibility,
                                modifiers: modifiers.clone(),
                                span: source_span,
                            }));
                        }
                    }
                    _ => {}
                }
            }
            fields
        }
        _ => Vec::new(),
    }
}
fn prepend_type_annotations(ty: &mut TypeDeclaration, annotations: Vec<Annotation>) {
    match ty {
        TypeDeclaration::Class(value) => value.annotations.splice(0..0, annotations),
        TypeDeclaration::Interface(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Enum(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Record(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Annotation(value) => value.header.annotations.splice(0..0, annotations),
    };
}

fn parse_class(pair: Pair<Rule>) -> ClassDeclaration {
    let header = parse_type_header(&pair);
    let mut members = Vec::new();
    if let Some(body) = pair.into_inner().find(|p| p.as_rule() == Rule::class_body) {
        for member in body
            .into_inner()
            .filter(|p| p.as_rule() == Rule::class_member)
        {
            if let Some(parsed) = parse_member(member) {
                members.extend(parsed);
            }
        }
    }
    ClassDeclaration {
        name: header.name,
        visibility: header.visibility,
        modifiers: header.modifiers,
        type_parameters: header.type_parameters,
        extends: header.extends,
        implements: header.implements,
        permits: header.permits,
        annotations: header.annotations,
        members,
        span: header.span,
    }
}

fn parse_member(pair: Pair<Rule>) -> Option<Vec<ClassMember>> {
    let source_span = span(&pair);
    let mut visibility = Visibility::PackagePrivate;
    let mut modifiers = Vec::new();
    let mut annotations = Vec::new();
    let mut declaration = None;

    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::modifiers => (visibility, modifiers) = parse_modifiers(child),
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::field_decl
            | Rule::method_decl
            | Rule::constructor_decl
            | Rule::compact_constructor_decl
            | Rule::static_initializer
            | Rule::instance_initializer
            | Rule::class_decl
            | Rule::interface_decl
            | Rule::enum_decl
            | Rule::record_decl
            | Rule::annotation_decl => declaration = Some(child),
            _ => {}
        }
    }

    let declaration = declaration?;
    match declaration.as_rule() {
        Rule::static_initializer => {
            let body = declaration
                .into_inner()
                .find(|child| child.as_rule() == Rule::block)
                .expect("static initializer has a block");
            let body_span = span(&body);
            let block = parse_block(body);
            Some(vec![ClassMember::StaticInitializer(
                StaticInitializerBlock {
                    body: body_span,
                    block,
                    span: source_span,
                },
            )])
        }
        Rule::instance_initializer => {
            let body = declaration
                .into_inner()
                .find(|child| child.as_rule() == Rule::block)
                .expect("instance initializer has a block");
            let body_span = span(&body);
            let block = parse_block(body);
            Some(vec![ClassMember::InstanceInitializer(
                InstanceInitializerBlock {
                    body: body_span,
                    block,
                    span: source_span,
                },
            )])
        }
        Rule::class_decl
        | Rule::interface_decl
        | Rule::enum_decl
        | Rule::record_decl
        | Rule::annotation_decl => {
            let mut ty = parse_type_declaration(declaration);
            prepend_type_annotations(&mut ty, annotations);
            Some(vec![ClassMember::NestedType(Box::new(ty))])
        }
        Rule::field_decl => {
            let mut type_name = String::new();
            let mut field_type = None;
            let mut fields = Vec::new();
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_name => {
                        type_name = child.as_str().trim().to_owned();
                        field_type = Some(parse_java_type(child));
                    }
                    Rule::variable_declarator => {
                        let name = child
                            .into_inner()
                            .find(|p| p.as_rule() == Rule::identifier)
                            .map(|p| p.as_str().to_owned())?;
                        fields.push(ClassMember::Field(FieldDeclaration {
                            name,
                            type_name: type_name.clone(),
                            ty: field_type.clone().expect("field declaration has a type"),
                            annotations: annotations.clone(),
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
            let mut return_ty = None;
            let mut method_name = String::new();
            let mut type_parameters = Vec::new();
            let mut parameters = Vec::new();
            let mut receiver = None;
            let mut throws = Vec::new();
            let mut body = None;
            let mut body_ast = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_parameters => type_parameters = parse_type_parameters(child),
                    Rule::type_name => {
                        return_type = child.as_str().trim().to_owned();
                        return_ty = Some(parse_java_type(child));
                    }
                    Rule::identifier => method_name = child.as_str().to_owned(),
                    Rule::formal_parameters => {
                        (receiver, parameters) = parse_formal_parameters(child);
                    }
                    Rule::type_list => {
                        throws = child
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::type_name)
                            .map(parse_java_type)
                            .collect();
                    }
                    Rule::block => {
                        body = Some(span(&child));
                        body_ast = Some(parse_block(child));
                    }
                    _ => {}
                }
            }
            Some(vec![ClassMember::Method(MethodDeclaration {
                name: method_name,
                annotations: annotations.clone(),
                type_parameters,
                return_type,
                return_ty: return_ty.expect("method has a return type"),
                parameters,
                receiver,
                throws,
                visibility,
                modifiers,
                body,
                body_ast,
                span: source_span,
            })])
        }
        Rule::compact_constructor_decl => {
            let mut constructor_name = String::new();
            let mut body = None;
            let mut body_ast = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::identifier => constructor_name = child.as_str().to_owned(),
                    Rule::block => {
                        body = Some(span(&child));
                        body_ast = Some(parse_block(child));
                    }
                    _ => {}
                }
            }
            Some(vec![ClassMember::Constructor(ConstructorDeclaration {
                name: constructor_name,
                annotations: annotations.clone(),
                type_parameters: Vec::new(),
                parameters: Vec::new(),
                receiver: None,
                throws: Vec::new(),
                visibility,
                modifiers,
                body,
                body_ast,
                span: source_span,
            })])
        }
        Rule::constructor_decl => {
            let mut constructor_name = String::new();
            let mut type_parameters = Vec::new();
            let mut parameters = Vec::new();
            let mut receiver = None;
            let mut throws = Vec::new();
            let mut body = None;
            let mut body_ast = None;
            for child in declaration.into_inner() {
                match child.as_rule() {
                    Rule::type_parameters => type_parameters = parse_type_parameters(child),
                    Rule::identifier => constructor_name = child.as_str().to_owned(),
                    Rule::formal_parameters => {
                        (receiver, parameters) = parse_formal_parameters(child);
                    }
                    Rule::type_list => {
                        throws = child
                            .into_inner()
                            .filter(|p| p.as_rule() == Rule::type_name)
                            .map(parse_java_type)
                            .collect();
                    }
                    Rule::block => {
                        body = Some(span(&child));
                        body_ast = Some(parse_block(child));
                    }
                    _ => {}
                }
            }
            Some(vec![ClassMember::Constructor(ConstructorDeclaration {
                name: constructor_name,
                annotations: annotations.clone(),
                type_parameters,
                parameters,
                receiver,
                throws,
                visibility,
                modifiers,
                body,
                body_ast,
                span: source_span,
            })])
        }
        _ => None,
    }
}

fn parse_block(pair: Pair<Rule>) -> BlockStatement {
    let source_span = span(&pair);
    let mut statements = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::block
            | Rule::local_variable_declaration
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::yield_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => statements.push(parse_statement(child)),
            _ => {}
        }
    }
    BlockStatement {
        statements,
        span: source_span,
    }
}

fn parse_statement(pair: Pair<Rule>) -> Statement {
    match pair.as_rule() {
        Rule::block => Statement::Block(parse_block(pair)),
        Rule::local_variable_declaration => {
            Statement::LocalVariableDeclaration(parse_local_variable_declaration(pair))
        }
        Rule::empty_statement => Statement::Empty(EmptyStatement { span: span(&pair) }),
        Rule::expression_statement => {
            let statement_span = span(&pair);
            let expression_pair = pair
                .into_inner()
                .find(|part| part.as_rule() == Rule::statement_expression)
                .expect("expression statement has an expression");
            let expression = span(&expression_pair);
            let expression_ast = expression_pair
                .into_inner()
                .next()
                .map(parse_expression_node);
            Statement::Expression(ExpressionStatement {
                expression,
                expression_ast,
                span: statement_span,
            })
        }
        Rule::if_statement => Statement::If(parse_if_statement(pair)),
        Rule::while_statement => Statement::While(parse_while_statement(pair)),
        Rule::do_while_statement => Statement::DoWhile(parse_do_while_statement(pair)),
        Rule::for_statement => Statement::For(parse_for_statement(pair)),
        Rule::enhanced_for_statement => Statement::EnhancedFor(parse_enhanced_for_statement(pair)),
        Rule::break_statement => Statement::Break(parse_jump_statement(pair)),
        Rule::continue_statement => Statement::Continue(parse_jump_statement(pair)),
        Rule::labeled_statement => Statement::Labeled(parse_labeled_statement(pair)),
        Rule::return_statement => Statement::Return(parse_return_statement(pair)),
        Rule::throw_statement => Statement::Throw(parse_throw_statement(pair)),
        Rule::yield_statement => Statement::Yield(parse_yield_statement(pair)),
        Rule::assert_statement => Statement::Assert(parse_assert_statement(pair)),
        Rule::try_statement | Rule::try_with_resources_statement => {
            Statement::Try(parse_try_statement(pair))
        }
        Rule::synchronized_statement => Statement::Synchronized(parse_synchronized_statement(pair)),
        Rule::switch_statement => Statement::Switch(parse_switch_statement(pair)),
        _ => unreachable!("only supported statement rules are passed here"),
    }
}

fn parse_switch_statement(pair: Pair<Rule>) -> SwitchStatement {
    let source_span = span(&pair);
    let mut selector = None;
    let mut selector_ast = None;
    let mut cases = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                selector = Some(span(&child));
                selector_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::switch_block => {
                for group in child.into_inner() {
                    if group.as_rule() == Rule::switch_group {
                        cases.push(parse_switch_case(group));
                    }
                }
            }
            _ => {}
        }
    }
    SwitchStatement {
        selector: selector.expect("switch statement has a selector"),
        selector_ast,
        cases,
        span: source_span,
    }
}

fn parse_switch_case(pair: Pair<Rule>) -> SwitchCase {
    let source_span = span(&pair);
    let mut labels = Vec::new();
    let mut statements = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::switch_label_rule | Rule::switch_label_colon => {
                labels.push(parse_switch_label(child));
            }
            Rule::local_variable_declaration
            | Rule::block
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::empty_statement
            | Rule::expression_statement => statements.push(parse_statement(child)),
            _ => {}
        }
    }
    SwitchCase {
        labels,
        statements,
        span: source_span,
    }
}

fn parse_switch_label(pair: Pair<Rule>) -> SwitchLabel {
    let source_span = span(&pair);
    let is_default = pair.as_str().trim_start().starts_with("default");
    let is_rule = pair.as_str().contains("->");
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::switch_label_text);
    let expression = expression_pair.as_ref().map(span);
    let expression_ast = expression_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    SwitchLabel {
        expression,
        expression_ast,
        is_default,
        is_rule,
        span: source_span,
    }
}

fn parse_synchronized_statement(pair: Pair<Rule>) -> SynchronizedStatement {
    let source_span = span(&pair);
    let mut expression = None;
    let mut expression_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                expression = Some(span(&child));
                expression_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block => body = Some(parse_block(child)),
            _ => {}
        }
    }
    SynchronizedStatement {
        expression: expression.expect("synchronized statement has an expression"),
        expression_ast,
        body: body.expect("synchronized statement has a block"),
        span: source_span,
    }
}

fn parse_try_statement(pair: Pair<Rule>) -> TryStatement {
    let source_span = span(&pair);
    let mut resources = Vec::new();
    let mut body = None;
    let mut catches = Vec::new();
    let mut finally_block = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::resource_list => {
                resources = child
                    .into_inner()
                    .filter(|part| part.as_rule() == Rule::resource)
                    .map(|part| span(&part))
                    .collect();
            }
            Rule::block if body.is_none() => body = Some(parse_block(child)),
            Rule::catch_clause => {
                let catch_span = span(&child);
                let mut parameter = None;
                let mut catch_body = None;
                for part in child.into_inner() {
                    match part.as_rule() {
                        Rule::catch_parameter => parameter = Some(span(&part)),
                        Rule::block => catch_body = Some(parse_block(part)),
                        _ => {}
                    }
                }
                catches.push(CatchClause {
                    parameter: parameter.expect("catch clause has a parameter"),
                    body: catch_body.expect("catch clause has a body"),
                    span: catch_span,
                });
            }
            Rule::finally_clause => {
                finally_block = child
                    .into_inner()
                    .find(|part| part.as_rule() == Rule::block)
                    .map(parse_block);
            }
            _ => {}
        }
    }
    TryStatement {
        resources,
        body: body.expect("try statement has a body"),
        catches,
        finally_block,
        span: source_span,
    }
}

fn parse_return_statement(pair: Pair<Rule>) -> ReturnStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::statement_expression);
    let expression = expression_pair.as_ref().map(span);
    let expression_ast = expression_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    ReturnStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}

fn parse_throw_statement(pair: Pair<Rule>) -> ThrowStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::statement_expression)
        .expect("throw statement has an expression");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    ThrowStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}

fn parse_assert_statement(pair: Pair<Rule>) -> AssertStatement {
    let source_span = span(&pair);
    let mut expressions = pair
        .into_inner()
        .filter(|child| child.as_rule() == Rule::statement_expression);
    let expression_pair = expressions
        .next()
        .expect("assert statement has a condition");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    let detail_pair = expressions.next();
    let detail = detail_pair.as_ref().map(span);
    let expression = detail
        .map(|detail| SourceSpan {
            start: expression.start,
            end: detail.end,
        })
        .unwrap_or(expression);
    let detail_ast = detail_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    AssertStatement {
        expression,
        expression_ast,
        detail,
        detail_ast,
        span: source_span,
    }
}

fn parse_jump_statement(pair: Pair<Rule>) -> JumpStatement {
    let source_span = span(&pair);
    let label = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::identifier)
        .map(|child| child.as_str().to_owned());
    JumpStatement {
        label,
        span: source_span,
    }
}

fn parse_labeled_statement(pair: Pair<Rule>) -> LabeledStatement {
    let source_span = span(&pair);
    let mut label = String::new();
    let mut statement = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::identifier => label = child.as_str().to_owned(),
            Rule::block
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => statement = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    LabeledStatement {
        label,
        statement: statement.expect("labeled statement has a body"),
        span: source_span,
    }
}

fn parse_for_statement(pair: Pair<Rule>) -> ForStatement {
    let source_span = span(&pair);
    let mut initializer = None;
    let mut initializer_declaration = None;
    let mut initializer_asts = Vec::new();
    let mut condition = None;
    let mut condition_ast = None;
    let mut update = None;
    let mut update_asts = Vec::new();
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::for_init if !child.as_str().trim().is_empty() => {
                initializer = Some(span(&child));
                if let Some(initializer_pair) = child.into_inner().next() {
                    match initializer_pair.as_rule() {
                        Rule::local_variable_declaration_for => {
                            initializer_declaration =
                                Some(parse_local_variable_declaration_inner(initializer_pair));
                        }
                        Rule::for_init_expression => {
                            initializer_asts = initializer_pair
                                .into_inner()
                                .map(parse_expression_node)
                                .collect();
                        }
                        _ => {}
                    }
                }
            }
            Rule::for_condition if !child.as_str().trim().is_empty() => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::for_update if !child.as_str().trim().is_empty() => {
                update = Some(span(&child));
                update_asts = child.into_inner().map(parse_expression_node).collect();
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    ForStatement {
        initializer,
        initializer_declaration,
        initializer_asts,
        condition,
        condition_ast,
        update,
        update_asts,
        body: body.expect("for statement has a body"),
        span: source_span,
    }
}

fn parse_enhanced_for_statement(pair: Pair<Rule>) -> EnhancedForStatement {
    let source_span = span(&pair);
    let mut variable = None;
    let mut iterable = None;
    let mut iterable_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::enhanced_for_variable => variable = Some(span(&child)),
            Rule::condition_text => {
                iterable = Some(span(&child));
                iterable_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    EnhancedForStatement {
        variable: variable.expect("enhanced for statement has a variable"),
        iterable: iterable.expect("enhanced for statement has an iterable"),
        iterable_ast,
        body: body.expect("enhanced for statement has a body"),
        span: source_span,
    }
}

fn parse_while_statement(pair: Pair<Rule>) -> WhileStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    WhileStatement {
        condition: condition.expect("while statement has a condition"),
        condition_ast,
        body: body.expect("while statement has a body"),
        span: source_span,
    }
}

fn parse_do_while_statement(pair: Pair<Rule>) -> DoWhileStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    DoWhileStatement {
        body: body.expect("do-while statement has a body"),
        condition: condition.expect("do-while statement has a condition"),
        condition_ast,
        span: source_span,
    }
}

fn parse_if_statement(pair: Pair<Rule>) -> IfStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut branches = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => branches.push(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    let mut branches = branches.into_iter();
    IfStatement {
        condition: condition.expect("if statement has a condition"),
        condition_ast,
        then_branch: branches.next().expect("if statement has a then branch"),
        else_branch: branches.next(),
        span: source_span,
    }
}

fn parse_local_variable_declaration(pair: Pair<Rule>) -> LocalVariableDeclaration {
    parse_local_variable_declaration_inner(pair)
}

fn parse_local_variable_declaration_inner(pair: Pair<Rule>) -> LocalVariableDeclaration {
    let source_span = span(&pair);
    let mut type_name = String::new();
    let mut ty = None;
    let mut annotations = Vec::new();
    let mut modifiers = Vec::new();
    let mut declarators = Vec::new();

    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::variable_modifiers => {
                for modifier in child.into_inner() {
                    match modifier.as_rule() {
                        Rule::annotation => annotations.push(parse_annotation(modifier)),
                        Rule::parameter_modifier if modifier.as_str() == "final" => {
                            modifiers.push(Modifier::Final);
                        }
                        _ => {}
                    }
                }
            }
            Rule::type_name => {
                type_name = child.as_str().trim().to_owned();
                ty = Some(parse_java_type(child));
            }
            Rule::local_variable_declarator => {
                let declarator_span = span(&child);
                let mut name = String::new();
                let mut initializer = None;
                let mut initializer_ast = None;
                for part in child.into_inner() {
                    match part.as_rule() {
                        Rule::identifier => name = part.as_str().to_owned(),
                        Rule::local_variable_initializer => {
                            let expression =
                                part.into_inner().next().expect("initializer expression");
                            initializer = Some(span(&expression));
                            initializer_ast = Some(parse_expression_node(expression));
                        }
                        _ => {}
                    }
                }
                declarators.push(VariableDeclarator {
                    name,
                    initializer,
                    initializer_ast,
                    span: declarator_span,
                });
            }
            _ => {}
        }
    }

    LocalVariableDeclaration {
        is_var: type_name == "var",
        type_name,
        ty: ty.expect("local variable declaration has a type"),
        annotations,
        modifiers,
        declarators,
        span: source_span,
    }
}

fn parse_java_type(pair: Pair<Rule>) -> JavaType {
    let raw = pair.as_str();
    let leading = raw.len() - raw.trim_start().len();
    let trimmed = raw.trim();
    let source_span = SourceSpan {
        start: pair.as_span().start() + leading,
        end: pair.as_span().start() + leading + trimmed.len(),
    };
    let mut name = String::new();
    let mut arguments = Vec::new();
    let mut array_dimensions = 0;
    let mut array_annotations = Vec::new();
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::primitive_type | Rule::qualified_name => name = child.as_str().trim().to_owned(),
            Rule::type_arguments => {
                arguments = child
                    .into_inner()
                    .filter(|p| p.as_rule() == Rule::type_argument)
                    .map(parse_type_argument)
                    .collect();
            }
            Rule::array_suffix => {
                array_dimensions += 1;
                array_annotations.push(
                    child
                        .into_inner()
                        .filter(|p| p.as_rule() == Rule::annotation)
                        .map(parse_annotation)
                        .collect(),
                );
            }
            _ => {}
        }
    }
    JavaType {
        name,
        arguments,
        array_dimensions,
        array_annotations,
        annotations,
        span: source_span,
    }
}

fn parse_type_argument(pair: Pair<Rule>) -> TypeArgument {
    let source_span = span(&pair);
    let raw = pair.as_str().trim().to_owned();
    let mut child_type = None;
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::type_name => child_type = Some(Box::new(parse_java_type(child))),
            Rule::annotation => annotations.push(parse_annotation(child)),
            _ => {}
        }
    }
    if raw.starts_with('?') {
        let (upper_bound, lower_bound) = if raw.contains("extends") {
            (child_type, None)
        } else if raw.contains("super") {
            (None, child_type)
        } else {
            (None, None)
        };
        TypeArgument::Wildcard {
            upper_bound,
            lower_bound,
            annotations,
            span: source_span,
        }
    } else {
        let mut ty = *child_type.expect("a concrete type argument has a type");
        ty.annotations.splice(0..0, annotations);
        TypeArgument::Type(ty)
    }
}

fn parse_type_parameters(pair: Pair<Rule>) -> Vec<TypeParameter> {
    pair.into_inner()
        .filter(|p| p.as_rule() == Rule::type_parameter)
        .map(|param| {
            let source_span = span(&param);
            let mut name = String::new();
            let mut bounds = Vec::new();
            let mut annotations = Vec::new();
            for child in param.into_inner() {
                match child.as_rule() {
                    Rule::identifier => name = child.as_str().to_owned(),
                    Rule::type_name => bounds.push(parse_java_type(child)),
                    Rule::annotation => annotations.push(parse_annotation(child)),
                    _ => {}
                }
            }
            TypeParameter {
                name,
                bounds,
                annotations,
                span: source_span,
            }
        })
        .collect()
}

fn parse_annotation(pair: Pair<Rule>) -> Annotation {
    let raw = pair.as_str();
    let leading = raw.len() - raw.trim_start().len();
    let trimmed = raw.trim();
    let source_span = SourceSpan {
        start: pair.as_span().start() + leading,
        end: pair.as_span().start() + leading + trimmed.len(),
    };
    let mut name = String::new();
    let mut values = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualified_name => name = child.as_str().trim().to_owned(),
            Rule::annotation_arguments => {
                values = child
                    .into_inner()
                    .filter(|p| p.as_rule() == Rule::annotation_argument)
                    .map(parse_annotation_argument)
                    .collect();
            }
            _ => {}
        }
    }
    let arguments = raw
        .find('(')
        .and_then(|start| raw.rfind(')').map(|end| raw[start + 1..end].to_owned()));
    Annotation {
        name,
        arguments,
        values,
        span: source_span,
    }
}

fn parse_annotation_argument(pair: Pair<Rule>) -> AnnotationArgument {
    let source_span = span(&pair);
    let mut name = None;
    let mut value = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::identifier if name.is_none() => name = Some(child.as_str().to_owned()),
            Rule::annotation_value => value = Some(parse_annotation_value(child)),
            _ => {}
        }
    }
    AnnotationArgument {
        name,
        value: value.expect("annotation argument has a value"),
        span: source_span,
    }
}

fn parse_annotation_value(pair: Pair<Rule>) -> AnnotationValue {
    let child = pair
        .into_inner()
        .next()
        .expect("an annotation value has a child node");
    match child.as_rule() {
        Rule::annotation => AnnotationValue::Annotation(Box::new(parse_annotation(child))),
        Rule::annotation_array => AnnotationValue::Array(
            child
                .into_inner()
                .filter(|p| p.as_rule() == Rule::annotation_value)
                .map(parse_annotation_value)
                .collect(),
        ),
        Rule::annotation_expression => {
            AnnotationValue::Expression(parse_annotation_expression(child))
        }
        _ => unreachable!("the grammar restricts annotation values to supported forms"),
    }
}

fn parse_annotation_expression(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = span(&pair);
    let child = pair
        .into_inner()
        .next()
        .expect("an annotation expression has a root expression");
    let mut expression = parse_expression_node(child);
    expression.span = source_span;
    expression
}

fn parse_expression_node(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    match pair.as_rule() {
        Rule::expression => {
            let child = pair.into_inner().next().expect("expression has a child");
            parse_expression_node(child)
        }
        Rule::lambda_expression => parse_lambda_expression(pair),
        Rule::method_reference_expression => {
            let source_span = expression_span(&pair);
            let mut children = pair.into_inner();
            let qualifier =
                parse_expression_node(children.next().expect("method reference has a qualifier"));
            let member = children
                .next()
                .expect("method reference has a member")
                .as_str()
                .to_owned();
            AnnotationExpression {
                kind: AnnotationExpressionKind::MethodReference {
                    qualifier: Box::new(qualifier),
                    member,
                },
                span: source_span,
            }
        }
        Rule::assignment_expression => {
            let mut children = pair.into_inner();
            let target =
                parse_expression_node(children.next().expect("assignment has a target expression"));
            let Some(operator) = children.next() else {
                return target;
            };
            let value =
                parse_expression_node(children.next().expect("assignment has a value expression"));
            AnnotationExpression {
                kind: AnnotationExpressionKind::Assignment {
                    operator: operator.as_str().to_owned(),
                    target: Box::new(target),
                    value: Box::new(value),
                },
                span: source_span,
            }
        }
        Rule::literal => AnnotationExpression {
            kind: AnnotationExpressionKind::Literal(pair.as_str().trim().to_owned()),
            span: source_span,
        },
        Rule::qualified_name => AnnotationExpression {
            kind: AnnotationExpressionKind::Name(pair.as_str().trim().to_owned()),
            span: source_span,
        },
        Rule::annotation_expression => parse_annotation_expression(pair),
        Rule::conditional_expression | Rule::java_conditional_expression => {
            let mut children = pair.into_inner();
            let condition = parse_expression_node(
                children
                    .next()
                    .expect("conditional expression has a condition"),
            );
            let Some(_) = children.next() else {
                return condition;
            };
            let when_true = parse_expression_node(
                children
                    .next()
                    .expect("conditional expression has a true branch"),
            );
            let _colon = children.next().expect("conditional expression has a colon");
            let when_false = parse_expression_node(
                children
                    .next()
                    .expect("conditional expression has a false branch"),
            );
            AnnotationExpression {
                kind: AnnotationExpressionKind::Conditional {
                    condition: Box::new(condition),
                    when_true: Box::new(when_true),
                    when_false: Box::new(when_false),
                },
                span: source_span,
            }
        }
        Rule::logical_or_expression
        | Rule::logical_and_expression
        | Rule::bitwise_or_expression
        | Rule::bitwise_xor_expression
        | Rule::bitwise_and_expression
        | Rule::equality_expression
        | Rule::relational_expression
        | Rule::shift_expression
        | Rule::additive_expression
        | Rule::multiplicative_expression
        | Rule::java_logical_or_expression
        | Rule::java_logical_and_expression
        | Rule::java_bitwise_or_expression
        | Rule::java_bitwise_xor_expression
        | Rule::java_bitwise_and_expression
        | Rule::java_equality_expression
        | Rule::java_relational_expression
        | Rule::java_shift_expression
        | Rule::java_additive_expression
        | Rule::java_multiplicative_expression => parse_binary_expression(pair),
        Rule::cast_expression => {
            let mut children = pair.into_inner();
            let type_name = children
                .next()
                .expect("cast has a target type")
                .as_str()
                .trim()
                .to_owned();
            let expression =
                parse_expression_node(children.next().expect("cast has an operand expression"));
            AnnotationExpression {
                kind: AnnotationExpressionKind::Cast {
                    type_name,
                    expression: Box::new(expression),
                },
                span: source_span,
            }
        }
        Rule::unary_expression | Rule::java_unary_expression => {
            let mut operators = Vec::new();
            let mut operand = None;
            for child in pair.into_inner() {
                if child.as_rule() == Rule::unary_operator {
                    operators.push(child.as_str().to_owned());
                } else {
                    operand = Some(parse_expression_node(child));
                }
            }
            let mut expression = operand.expect("unary expression has an operand");
            for operator in operators.into_iter().rev() {
                expression = AnnotationExpression {
                    kind: AnnotationExpressionKind::Unary {
                        operator,
                        operand: Box::new(expression),
                    },
                    span: source_span,
                };
            }
            expression
        }
        Rule::java_primary_expression => {
            let mut children = pair.into_inner();
            let mut expression =
                parse_expression_node(children.next().expect("primary expression has an atom"));
            for suffix in children {
                let suffix_span = expression_span(&suffix);
                let node_span = SourceSpan {
                    start: expression.span.start,
                    end: suffix_span.end,
                };
                let suffix = suffix
                    .into_inner()
                    .next()
                    .expect("primary suffix has a concrete form");
                expression = match suffix.as_rule() {
                    Rule::field_access_suffix => {
                        let name = suffix.as_str().trim_start_matches('.').trim().to_owned();
                        AnnotationExpression {
                            kind: AnnotationExpressionKind::FieldAccess {
                                receiver: Box::new(expression),
                                name,
                            },
                            span: node_span,
                        }
                    }
                    Rule::array_access_suffix => {
                        let index = parse_expression_node(
                            suffix
                                .into_inner()
                                .next()
                                .expect("array access has an index"),
                        );
                        AnnotationExpression {
                            kind: AnnotationExpressionKind::ArrayAccess {
                                array: Box::new(expression),
                                index: Box::new(index),
                            },
                            span: node_span,
                        }
                    }
                    Rule::method_invocation_suffix => {
                        let arguments = suffix
                            .into_inner()
                            .find(|child| child.as_rule() == Rule::argument_list)
                            .map(|list| list.into_inner().map(parse_expression_node).collect())
                            .unwrap_or_default();
                        let kind = match &expression.kind {
                            AnnotationExpressionKind::Name(target)
                                if target == "this" || target == "super" =>
                            {
                                AnnotationExpressionKind::ConstructorInvocation {
                                    target: target.clone(),
                                    arguments,
                                }
                            }
                            _ => AnnotationExpressionKind::MethodInvocation {
                                callee: Box::new(expression),
                                arguments,
                            },
                        };
                        AnnotationExpression {
                            kind,
                            span: node_span,
                        }
                    }
                    Rule::postfix_operator_suffix => AnnotationExpression {
                        kind: AnnotationExpressionKind::Postfix {
                            operator: suffix.as_str().to_owned(),
                            expression: Box::new(expression),
                        },
                        span: node_span,
                    },
                    _ => unreachable!("unsupported Java primary suffix"),
                };
            }
            expression
        }
        Rule::java_primary_atom => {
            let child = pair.into_inner().next().expect("primary atom has a child");
            match child.as_rule() {
                Rule::literal => AnnotationExpression {
                    kind: AnnotationExpressionKind::Literal(child.as_str().trim().to_owned()),
                    span: expression_span(&child),
                },
                Rule::object_creation_expression => parse_object_creation(child),
                Rule::array_creation_expression => parse_array_creation(child),
                Rule::switch_expression => parse_switch_expression(child),
                Rule::identifier => AnnotationExpression {
                    kind: AnnotationExpressionKind::Name(child.as_str().to_owned()),
                    span: expression_span(&child),
                },
                Rule::parenthesized_java_expression => {
                    let child_span = expression_span(&child);
                    let inner = child
                        .into_inner()
                        .next()
                        .expect("parenthesized expression has a value");
                    AnnotationExpression {
                        kind: AnnotationExpressionKind::Parenthesized(Box::new(
                            parse_expression_node(inner),
                        )),
                        span: child_span,
                    }
                }
                _ => unreachable!("unsupported Java primary atom"),
            }
        }
        Rule::primary_expression => {
            let child = pair
                .into_inner()
                .next()
                .expect("primary expression has a child");
            match child.as_rule() {
                Rule::literal => AnnotationExpression {
                    kind: AnnotationExpressionKind::Literal(child.as_str().trim().to_owned()),
                    span: expression_span(&child),
                },
                Rule::qualified_name => AnnotationExpression {
                    kind: AnnotationExpressionKind::Name(child.as_str().trim().to_owned()),
                    span: expression_span(&child),
                },
                Rule::parenthesized_annotation_expression => {
                    let child_span = expression_span(&child);
                    let inner = child
                        .into_inner()
                        .find(|p| p.as_rule() == Rule::annotation_expression)
                        .expect("parenthesized expression has an expression");
                    AnnotationExpression {
                        kind: AnnotationExpressionKind::Parenthesized(Box::new(
                            parse_annotation_expression(inner),
                        )),
                        span: child_span,
                    }
                }
                _ => unreachable!("unsupported primary annotation expression"),
            }
        }
        _ => unreachable!("unsupported annotation expression grammar rule"),
    }
}

fn parse_yield_statement(pair: Pair<Rule>) -> YieldStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::assignment_expression)
        .expect("yield statement has an expression");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    YieldStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}

fn parse_switch_expression(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    let mut selector = None;
    let mut cases = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::assignment_expression if selector.is_none() => {
                selector = Some(parse_expression_node(child));
            }
            Rule::switch_expression_case => cases.push(parse_switch_expression_case(child)),
            _ => {}
        }
    }
    AnnotationExpression {
        kind: AnnotationExpressionKind::Switch(Box::new(SwitchExpression {
            selector: Box::new(selector.expect("switch expression has a selector")),
            cases,
            span: source_span,
        })),
        span: source_span,
    }
}

fn parse_switch_expression_case(pair: Pair<Rule>) -> SwitchExpressionCase {
    let source_span = expression_span(&pair);
    let mut labels = Vec::new();
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::switch_expression_label => {
                let label_span = expression_span(&child);
                let is_default = child.as_str().trim_start().starts_with("default");
                if is_default {
                    labels.push(SwitchExpressionLabel {
                        expression: None,
                        pattern: None,
                        is_default: true,
                        span: label_span,
                    });
                } else {
                    for item in child.into_inner() {
                        match item.as_rule() {
                            Rule::assignment_expression => {
                                let item_span = expression_span(&item);
                                labels.push(SwitchExpressionLabel {
                                    expression: Some(Box::new(parse_expression_node(item))),
                                    pattern: None,
                                    is_default: false,
                                    span: item_span,
                                });
                            }
                            Rule::switch_pattern => {
                                let pattern_span = expression_span(&item);
                                let mut type_name = String::new();
                                let mut name = String::new();
                                for part in item.into_inner() {
                                    match part.as_rule() {
                                        Rule::type_name => {
                                            type_name = part.as_str().trim().to_owned()
                                        }
                                        Rule::identifier => name = part.as_str().to_owned(),
                                        _ => {}
                                    }
                                }
                                labels.push(SwitchExpressionLabel {
                                    expression: None,
                                    pattern: Some(SwitchPattern {
                                        type_name,
                                        name,
                                        span: pattern_span,
                                    }),
                                    is_default: false,
                                    span: pattern_span,
                                });
                            }
                            _ => {}
                        }
                    }
                }
            }
            Rule::switch_expression_body => {
                let item = child.into_inner().next().expect("switch arm has a body");
                body = Some(match item.as_rule() {
                    Rule::block => SwitchExpressionBody::Block(Box::new(parse_block(item))),
                    Rule::switch_throw_expression => {
                        let value = item.into_inner().next().expect("throw arm has a value");
                        SwitchExpressionBody::Throw(Box::new(parse_expression_node(value)))
                    }
                    _ => SwitchExpressionBody::Expression(Box::new(parse_expression_node(item))),
                });
            }
            Rule::switch_expression_colon_body => {
                let item = child.into_inner().next().expect("colon arm yields a value");
                let value = item.into_inner().next().expect("yield has a value");
                body = Some(SwitchExpressionBody::Yield(Box::new(
                    parse_expression_node(value),
                )));
            }
            _ => {}
        }
    }
    SwitchExpressionCase {
        labels,
        body: body.expect("switch expression case has a body"),
        span: source_span,
    }
}

fn parse_lambda_expression(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    let mut parameters = Vec::new();
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::lambda_parameters => {
                for parameter in child.into_inner() {
                    if parameter.as_rule() == Rule::identifier {
                        parameters.push(LambdaParameter {
                            name: parameter.as_str().to_owned(),
                            type_name: None,
                            span: expression_span(&parameter),
                        });
                    } else if parameter.as_rule() == Rule::lambda_parameter {
                        let parameter_span = expression_span(&parameter);
                        let mut name = String::new();
                        let mut type_name = None;
                        for part in parameter.into_inner() {
                            match part.as_rule() {
                                Rule::type_name => {
                                    type_name = Some(part.as_str().trim().to_owned())
                                }
                                Rule::identifier => name = part.as_str().to_owned(),
                                _ => {}
                            }
                        }
                        parameters.push(LambdaParameter {
                            name,
                            type_name,
                            span: parameter_span,
                        });
                    }
                }
            }
            Rule::lambda_body => {
                let child = child.into_inner().next().expect("lambda has a body");
                body = Some(if child.as_rule() == Rule::block {
                    LambdaBody::Block(Box::new(parse_block(child)))
                } else {
                    LambdaBody::Expression(Box::new(parse_expression_node(child)))
                });
            }
            _ => {}
        }
    }
    AnnotationExpression {
        kind: AnnotationExpressionKind::Lambda(Box::new(LambdaExpression {
            parameters,
            body: body.expect("lambda has a body"),
            span: source_span,
        })),
        span: source_span,
    }
}

fn parse_object_creation(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    let mut type_name = String::new();
    let mut arguments = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::type_name => type_name = child.as_str().trim().to_owned(),
            Rule::argument_list => {
                arguments = child.into_inner().map(parse_expression_node).collect();
            }
            _ => {}
        }
    }
    AnnotationExpression {
        kind: AnnotationExpressionKind::ObjectCreation {
            type_name,
            arguments,
        },
        span: source_span,
    }
}

fn parse_array_creation(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    let mut type_name = String::new();
    let mut dimensions = Vec::new();
    let mut initializer = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::array_base_type => type_name = child.as_str().trim().to_owned(),
            Rule::array_creation_dimension => {
                dimensions.push(child.into_inner().next().map(parse_expression_node));
            }
            Rule::array_initializer => {
                initializer = Some(Box::new(parse_array_initializer(child)));
            }
            _ => {}
        }
    }
    AnnotationExpression {
        kind: AnnotationExpressionKind::ArrayCreation {
            type_name,
            dimensions,
            initializer,
        },
        span: source_span,
    }
}

fn parse_array_initializer(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = expression_span(&pair);
    let values = pair
        .into_inner()
        .filter(|child| child.as_rule() == Rule::array_initializer_item)
        .map(|item| {
            let child = item.into_inner().next().expect("array initializer item");
            if child.as_rule() == Rule::array_initializer {
                parse_array_initializer(child)
            } else {
                parse_expression_node(child)
            }
        })
        .collect();
    AnnotationExpression {
        kind: AnnotationExpressionKind::ArrayInitializer { values },
        span: source_span,
    }
}

fn parse_binary_expression(pair: Pair<Rule>) -> AnnotationExpression {
    let mut children = pair.into_inner();
    let mut left = parse_expression_node(
        children
            .next()
            .expect("binary expression has a left operand"),
    );
    while let Some(operator) = children.next() {
        if operator.as_rule() == Rule::instanceof_operator {
            let type_pair = children.next().expect("instanceof has a target type");
            let type_name = type_pair.as_str().trim().to_owned();
            let mut end = span(&type_pair).end;
            let pattern = match children.peek() {
                Some(next) if next.as_rule() == Rule::identifier => {
                    let identifier = children.next().expect("instanceof pattern identifier");
                    end = span(&identifier).end;
                    Some(identifier.as_str().to_owned())
                }
                _ => None,
            };
            left = AnnotationExpression {
                kind: AnnotationExpressionKind::InstanceOf {
                    expression: Box::new(left.clone()),
                    type_name,
                    pattern,
                },
                span: SourceSpan {
                    start: left.span.start,
                    end,
                },
            };
        } else {
            let right = parse_expression_node(
                children
                    .next()
                    .expect("binary expression has a right operand"),
            );
            let node_span = SourceSpan {
                start: left.span.start,
                end: right.span.end,
            };
            left = AnnotationExpression {
                kind: AnnotationExpressionKind::Binary {
                    operator: operator.as_str().to_owned(),
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span: node_span,
            };
        }
    }
    left
}

fn parse_record_component(pair: Pair<Rule>) -> RecordComponent {
    let source_span = span(&pair);
    let mut ty = None;
    let mut name = String::new();
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::type_name => ty = Some(parse_java_type(child)),
            Rule::identifier => name = child.as_str().to_owned(),
            Rule::annotation => annotations.push(parse_annotation(child)),
            _ => {}
        }
    }
    RecordComponent {
        name,
        ty: ty.expect("record component has a type"),
        annotations,
        span: source_span,
    }
}

fn parse_annotation_member(pair: Pair<Rule>) -> AnnotationMember {
    let source_span = span(&pair);
    let mut return_type = None;
    let mut name = String::new();
    let mut annotations = Vec::new();
    let mut default_value = None;
    let raw = pair.as_str().to_owned();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::type_name => return_type = Some(parse_java_type(child)),
            Rule::identifier => name = child.as_str().to_owned(),
            _ => {}
        }
    }
    if let Some(index) = raw.find("default") {
        default_value = Some(SourceSpan {
            start: source_span.start + index,
            end: source_span.end - 1,
        });
    }
    AnnotationMember {
        name,
        annotations,
        return_type: return_type.expect("annotation member has a return type"),
        default_value,
        span: source_span,
    }
}

fn parse_formal_parameters(pair: Pair<Rule>) -> (Option<ReceiverParameter>, Vec<Parameter>) {
    let mut receiver = None;
    let mut parameters = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::receiver_parameter => receiver = Some(parse_receiver_parameter(child)),
            Rule::parameter_list => parameters = parse_parameters(child),
            _ => {}
        }
    }
    (receiver, parameters)
}

fn parse_receiver_parameter(pair: Pair<Rule>) -> ReceiverParameter {
    let source_span = span(&pair);
    let mut ty = None;
    let mut qualifier = None;
    let mut annotations = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::annotation => annotations.push(parse_annotation(child)),
            Rule::type_name => ty = Some(parse_java_type(child)),
            Rule::identifier => qualifier = Some(child.as_str().to_owned()),
            _ => {}
        }
    }
    ReceiverParameter {
        ty: ty.expect("receiver parameter has a type"),
        qualifier,
        annotations,
        span: source_span,
    }
}

fn parse_parameters(pair: Pair<Rule>) -> Vec<Parameter> {
    pair.into_inner()
        .filter(|p| {
            matches!(
                p.as_rule(),
                Rule::formal_parameter | Rule::varargs_parameter
            )
        })
        .map(|param| {
            let parameter_span = span(&param);
            let is_varargs = param.as_rule() == Rule::varargs_parameter;
            let mut type_name = String::new();
            let mut ty = None;
            let mut name = String::new();
            let mut annotations = Vec::new();
            let mut modifiers = Vec::new();
            let mut ellipsis_annotations = Vec::new();
            for child in param.into_inner() {
                match child.as_rule() {
                    Rule::variable_modifiers => {
                        for modifier in child.into_inner() {
                            match modifier.as_rule() {
                                Rule::annotation => annotations.push(parse_annotation(modifier)),
                                Rule::parameter_modifier if modifier.as_str() == "final" => {
                                    modifiers.push(Modifier::Final);
                                }
                                _ => {}
                            }
                        }
                    }
                    Rule::ellipsis_annotations => {
                        ellipsis_annotations = child.into_inner().map(parse_annotation).collect();
                    }
                    Rule::type_name => {
                        type_name = child.as_str().trim().to_owned();
                        ty = Some(parse_java_type(child));
                    }
                    Rule::identifier => name = child.as_str().to_owned(),
                    _ => {}
                }
            }
            Parameter {
                name,
                type_name,
                ty: ty.expect("formal parameter has a type"),
                annotations,
                is_varargs,
                modifiers,
                ellipsis_annotations,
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
            "sealed" => modifiers.push(Modifier::Sealed),
            "non-sealed" => modifiers.push(Modifier::NonSealed),
            "default" => modifiers.push(Modifier::Default),
            _ => {}
        }
    }
    (visibility, modifiers)
}
