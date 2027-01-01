//! Type declarations: classes, interfaces, enums, records and annotation
//! types, with their headers.

use super::*;
use super::{annotations::*, members::*, types::*};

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
