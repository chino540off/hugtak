#![cfg(feature = "java")]

use hugtak_lang::java::{parse_expression, ExpressionKind};

#[test]
fn parses_literal_expressions_with_source_spans() {
    for source in ["42", "'x'", "\"hello\"", "true", "false", "null"] {
        let expression = parse_expression(source).unwrap();
        assert_eq!(expression.span.as_str(source), source);
        assert!(matches!(expression.kind, ExpressionKind::Literal(_)));
    }
}

#[test]
fn parses_qualified_names_with_source_spans() {
    for source in ["value", "thisValue", "java.lang.String"] {
        let expression = parse_expression(source).unwrap();
        assert_eq!(expression.span.as_str(source), source);
        assert!(matches!(expression.kind, ExpressionKind::Name(_)));
    }
}

#[test]
fn rejects_empty_or_trailing_expression_input() {
    for source in ["", "value extra", "42;"] {
        assert!(parse_expression(source).is_err(), "accepted {source:?}");
    }
}

#[test]
fn parses_parenthesized_expressions_and_preserves_nested_spans() {
    let source = "(value)";
    let expression = parse_expression(source).unwrap();
    assert_eq!(expression.span.as_str(source), source);
    let ExpressionKind::Parenthesized(inner) = expression.kind else {
        panic!("expected parenthesized expression");
    };
    assert_eq!(inner.span.as_str(source), "value");
    assert!(matches!(inner.kind, ExpressionKind::Name(_)));
}

#[test]
fn parses_unary_binary_and_conditional_expressions() {
    let unary = parse_expression("-value").unwrap();
    assert!(matches!(unary.kind, ExpressionKind::Unary { .. }));

    let binary = parse_expression("left + right").unwrap();
    assert!(matches!(binary.kind, ExpressionKind::Binary { .. }));

    let conditional = parse_expression("ready ? left : right").unwrap();
    assert!(matches!(
        conditional.kind,
        ExpressionKind::Conditional { .. }
    ));
}

#[test]
fn preserves_operator_precedence_and_associativity() {
    let expression = parse_expression("1 + 2 * 3").unwrap();
    let ExpressionKind::Binary {
        operator, right, ..
    } = expression.kind
    else {
        panic!("expected addition expression");
    };
    assert_eq!(operator, "+");
    assert!(matches!(
        right.kind,
        ExpressionKind::Binary { ref operator, .. } if operator == "*"
    ));

    let expression = parse_expression("a - b - c").unwrap();
    let ExpressionKind::Binary { operator, left, .. } = expression.kind else {
        panic!("expected subtraction expression");
    };
    assert_eq!(operator, "-");
    assert!(matches!(
        left.kind,
        ExpressionKind::Binary { ref operator, .. } if operator == "-"
    ));
}

#[test]
fn expression_spans_cover_nested_operator_nodes() {
    let source = "alpha + (beta * gamma)";
    let expression = parse_expression(source).unwrap();
    assert_eq!(expression.span.as_str(source), source);
    let ExpressionKind::Binary { right, .. } = expression.kind else {
        panic!("expected binary expression");
    };
    assert_eq!(right.span.as_str(source), "(beta * gamma)");
}
