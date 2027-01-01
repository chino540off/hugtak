//! Type references, type arguments and type parameters.

use super::annotations::*;
use super::*;

pub(super) fn parse_java_type(pair: Pair<Rule>) -> JavaType {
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

pub(super) fn parse_type_argument(pair: Pair<Rule>) -> TypeArgument {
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

pub(super) fn parse_type_parameters(pair: Pair<Rule>) -> Vec<TypeParameter> {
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
