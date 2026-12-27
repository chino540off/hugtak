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
