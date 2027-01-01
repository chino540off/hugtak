//! Class and interface members: fields, methods, constructors, initializers
//! and nested types, and their modifiers.

use super::*;
use super::{annotations::*, parameters::*, statements::*, type_declarations::*, types::*};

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
