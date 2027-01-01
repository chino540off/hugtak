//! Annotations: `@Name`, `@Name(value)` and `@Name(key = value, ...)`.

use super::expressions::*;
use super::*;

pub(super) fn parse_annotation(pair: Pair<Rule>) -> Annotation {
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

pub(super) fn parse_annotation_argument(pair: Pair<Rule>) -> AnnotationArgument {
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

pub(super) fn parse_annotation_value(pair: Pair<Rule>) -> AnnotationValue {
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
