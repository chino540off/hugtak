//! Formal parameters, receiver parameters and varargs.

use super::*;
use super::{annotations::*, types::*};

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
