//! Declarations: package, imports, modules, types, members and their
//! parameters and modifiers.

use super::*;
use super::{annotations::*, statements::*, types::*};

pub(super) fn parse_package(pair: Pair<Rule>) -> PackageDeclaration {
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

pub(super) fn parse_import(pair: Pair<Rule>) -> ImportDeclaration {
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

pub(super) fn parse_module(pair: Pair<Rule>) -> ModuleDeclaration {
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

pub(super) fn parse_type_declaration(pair: Pair<Rule>) -> TypeDeclaration {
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

pub(super) fn parse_type_header(pair: &Pair<Rule>) -> TypeHeader {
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

pub(super) fn parse_interface_member(pair: Pair<Rule>) -> Vec<InterfaceMember> {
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

pub(super) fn prepend_type_annotations(ty: &mut TypeDeclaration, annotations: Vec<Annotation>) {
    match ty {
        TypeDeclaration::Class(value) => value.annotations.splice(0..0, annotations),
        TypeDeclaration::Interface(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Enum(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Record(value) => value.header.annotations.splice(0..0, annotations),
        TypeDeclaration::Annotation(value) => value.header.annotations.splice(0..0, annotations),
    };
}

pub(super) fn parse_class(pair: Pair<Rule>) -> ClassDeclaration {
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

pub(super) fn parse_member(pair: Pair<Rule>) -> Option<Vec<ClassMember>> {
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

pub(super) fn parse_record_component(pair: Pair<Rule>) -> RecordComponent {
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

pub(super) fn parse_annotation_member(pair: Pair<Rule>) -> AnnotationMember {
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

pub(super) fn parse_formal_parameters(
    pair: Pair<Rule>,
) -> (Option<ReceiverParameter>, Vec<Parameter>) {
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

pub(super) fn parse_receiver_parameter(pair: Pair<Rule>) -> ReceiverParameter {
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

pub(super) fn parse_parameters(pair: Pair<Rule>) -> Vec<Parameter> {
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

pub(super) fn parse_modifiers(pair: Pair<Rule>) -> (Visibility, Vec<Modifier>) {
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
