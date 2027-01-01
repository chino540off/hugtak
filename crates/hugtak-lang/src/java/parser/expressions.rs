//! Expressions, including lambdas, switch expressions, object and array
//! creation, and binary operators.

use super::statements::*;
use super::*;

pub(super) fn parse_annotation_expression(pair: Pair<Rule>) -> AnnotationExpression {
    let source_span = span(&pair);
    let child = pair
        .into_inner()
        .next()
        .expect("an annotation expression has a root expression");
    let mut expression = parse_expression_node(child);
    expression.span = source_span;
    expression
}

pub(super) fn parse_expression_node(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_switch_expression(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_switch_pattern(pair: Pair<Rule>) -> SwitchPattern {
    let pattern_span = expression_span(&pair);
    let is_unnamed = pair.as_str() == "_";
    let is_record = pair.as_str().contains('(');
    let mut type_name = String::new();
    let mut name = String::new();
    let mut components = Vec::new();
    for part in pair.into_inner() {
        match part.as_rule() {
            Rule::type_name => type_name = part.as_str().trim().to_owned(),
            Rule::identifier => name = part.as_str().to_owned(),
            Rule::switch_pattern => components.push(parse_switch_pattern(part)),
            _ => {}
        }
    }
    SwitchPattern {
        type_name,
        name,
        components,
        is_record,
        is_unnamed,
        span: pattern_span,
    }
}

pub(super) fn parse_switch_expression_case(pair: Pair<Rule>) -> SwitchExpressionCase {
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
                                let pattern = parse_switch_pattern(item);
                                let pattern_span = pattern.span;
                                labels.push(SwitchExpressionLabel {
                                    expression: None,
                                    pattern: Some(pattern),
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

pub(super) fn parse_lambda_expression(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_object_creation(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_array_creation(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_array_initializer(pair: Pair<Rule>) -> AnnotationExpression {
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

pub(super) fn parse_binary_expression(pair: Pair<Rule>) -> AnnotationExpression {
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
