#![cfg(feature = "java")]

use std::ops::ControlFlow;

use hugtak_lang::java::{
    Expression, ExpressionKind, JavaAstPrinterOptions, JavaVisitor, parse, parse_expression,
    print_java_ast, walk_expression,
};
use rstest::rstest;

#[rstest]
#[case("42")]
#[case("'x'")]
#[case("\"hello\"")]
#[case("true")]
#[case("false")]
#[case("null")]
fn parses_literal_expressions_with_source_spans(#[case] source: &str) {
    let expression = parse_expression(source).unwrap();
    assert_eq!(expression.span.as_str(source), source);
    assert!(matches!(expression.kind, ExpressionKind::Literal(_)));
}

#[test]
fn parses_qualified_names_with_source_spans() {
    for source in ["value", "thisValue"] {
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

#[test]
fn parses_simple_and_compound_assignment_expressions() {
    for source in ["value = 1", "value += 2", "value >>>= 1"] {
        let expression = parse_expression(source).unwrap();
        let ExpressionKind::Assignment {
            operator,
            target,
            value,
        } = expression.kind
        else {
            panic!("expected assignment expression");
        };
        assert_eq!(expression.span.as_str(source), source);
        assert_eq!(operator, source.split_whitespace().nth(1).unwrap());
        assert_eq!(target.span.as_str(source), "value");
        assert_eq!(
            value.span.as_str(source),
            source.split_whitespace().last().unwrap()
        );
    }
}

#[test]
fn assignment_expressions_are_right_associative() {
    let expression = parse_expression("a = b = c").unwrap();
    let ExpressionKind::Assignment { value, .. } = expression.kind else {
        panic!("expected assignment expression");
    };
    assert!(matches!(value.kind, ExpressionKind::Assignment { .. }));
}

#[test]
fn parses_cast_expressions() {
    let source = "(int) value";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Cast {
        type_name,
        expression: operand,
    } = expression.kind
    else {
        panic!("expected cast expression");
    };
    assert_eq!(type_name, "int");
    assert_eq!(operand.span.as_str(source), "value");
}

#[test]
fn parses_instanceof_expressions_with_optional_patterns() {
    for (source, expected_pattern) in [
        ("value instanceof String", None),
        ("value instanceof String text", Some("text")),
    ] {
        let expression = parse_expression(source).unwrap();
        let ExpressionKind::InstanceOf {
            type_name,
            pattern,
            expression: operand,
        } = expression.kind
        else {
            panic!("expected instanceof expression");
        };
        assert_eq!(type_name, "String");
        assert_eq!(pattern.as_deref(), expected_pattern);
        assert_eq!(operand.span.as_str(source), "value");
    }
}

#[test]
fn parses_field_and_array_access_expressions() {
    let source = "object.field";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::FieldAccess { receiver, name } = expression.kind else {
        panic!("expected field access");
    };
    assert_eq!(name, "field");
    assert_eq!(receiver.span.as_str(source), "object");

    let source = "values[index]";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::ArrayAccess { array, index } = expression.kind else {
        panic!("expected array access");
    };
    assert_eq!(array.span.as_str(source), "values");
    assert_eq!(index.span.as_str(source), "index");
}

#[test]
fn parses_method_invocations_and_nested_arguments() {
    let source = "service.load(item, 2)";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::MethodInvocation { callee, arguments } = expression.kind else {
        panic!("expected method invocation");
    };
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0].span.as_str(source), "item");
    assert_eq!(arguments[1].span.as_str(source), "2");
    assert!(matches!(callee.kind, ExpressionKind::FieldAccess { .. }));
}

#[test]
fn parses_object_creation_and_constructor_invocation_forms() {
    let source = "new Widget(item, 3)";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::ObjectCreation {
        type_name,
        arguments,
    } = expression.kind
    else {
        panic!("expected object creation");
    };
    assert_eq!(type_name, "Widget");
    assert_eq!(arguments.len(), 2);

    let source = "this(item)";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::ConstructorInvocation { target, arguments } = expression.kind else {
        panic!("expected constructor invocation");
    };
    assert_eq!(target, "this");
    assert_eq!(arguments.len(), 1);

    let expression = parse_expression("super(item)").unwrap();
    let ExpressionKind::ConstructorInvocation { target, .. } = expression.kind else {
        panic!("expected super constructor invocation");
    };
    assert_eq!(target, "super");
}

#[test]
fn parses_array_creation_and_nested_initializers() {
    let source = "new int[3]";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::ArrayCreation {
        type_name,
        dimensions,
        initializer,
    } = expression.kind
    else {
        panic!("expected array creation");
    };
    assert_eq!(type_name, "int");
    assert_eq!(dimensions.len(), 1);
    assert!(dimensions[0].is_some());
    assert!(initializer.is_none());

    let source = "new int[] {1, 2}";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::ArrayCreation {
        dimensions,
        initializer,
        ..
    } = expression.kind
    else {
        panic!("expected array creation");
    };
    assert_eq!(dimensions.len(), 1);
    assert!(dimensions[0].is_none());
    assert!(matches!(
        initializer.map(|value| value.kind),
        Some(ExpressionKind::ArrayInitializer { .. })
    ));
}

#[test]
fn parses_lambda_expressions_with_typed_and_inferred_parameters() {
    let cases = [
        ("value -> value + 1", 1, None),
        ("(left, right) -> left + right", 2, None),
        ("(String value) -> value", 1, Some("String")),
    ];
    for (source, expected_count, expected_type) in cases {
        let expression = parse_expression(source).unwrap();
        let ExpressionKind::Lambda(lambda) = expression.kind else {
            panic!("expected lambda expression");
        };
        assert_eq!(lambda.parameters.len(), expected_count);
        assert_eq!(lambda.parameters[0].type_name.as_deref(), expected_type);
        assert!(matches!(
            lambda.body,
            hugtak_lang::java::LambdaBody::Expression(_)
        ));
    }
}

#[rstest]
#[case("(var value) -> value", vec!["value"])]
#[case("(var left, var right) -> left + right", vec!["left", "right"])]
fn parses_var_lambda_parameters(#[case] source: &str, #[case] expected_names: Vec<&str>) {
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Lambda(lambda) = expression.kind else {
        panic!("expected lambda expression");
    };

    assert_eq!(
        lambda
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect::<Vec<_>>(),
        expected_names
    );
    assert!(
        lambda
            .parameters
            .iter()
            .all(|parameter| parameter.type_name.as_deref() == Some("var"))
    );
}

#[test]
fn parses_block_lambda_bodies() {
    let source = "value -> { return value; }";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Lambda(lambda) = expression.kind else {
        panic!("expected lambda expression");
    };
    assert!(matches!(
        lambda.body,
        hugtak_lang::java::LambdaBody::Block(_)
    ));
}

#[test]
fn parses_method_references() {
    for source in ["String::valueOf", "service::load", "String::new"] {
        let expression = parse_expression(source).unwrap();
        let ExpressionKind::MethodReference { member, .. } = expression.kind else {
            panic!("expected method reference");
        };
        assert!(member == "valueOf" || member == "load" || member == "new");
    }
}

#[test]
fn parses_switch_expressions_with_expression_and_throw_arms() {
    let source = r#"switch (value) { case 1 -> "one"; default -> throw error; }"#;
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Switch(switch) = expression.kind else {
        panic!("expected switch expression");
    };
    assert_eq!(switch.cases.len(), 2);
    assert!(matches!(
        switch.cases[0].body,
        hugtak_lang::java::SwitchExpressionBody::Expression(_)
    ));
    assert!(matches!(
        switch.cases[1].body,
        hugtak_lang::java::SwitchExpressionBody::Throw(_)
    ));
}

#[test]
fn parses_switch_expression_type_patterns_and_yield_blocks() {
    let source =
        r#"switch (value) { case String text -> { yield text; } default -> { yield "other"; } }"#;
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Switch(switch) = expression.kind else {
        panic!("expected switch expression");
    };
    assert!(switch.cases[0].labels[0].pattern.is_some());
    assert!(matches!(
        switch.cases[0].body,
        hugtak_lang::java::SwitchExpressionBody::Block(_)
    ));
}

#[test]
fn parses_nested_record_patterns_in_switch_expression_labels() {
    let source = "switch (value) { case Point(int x, Point(int y, int z)) -> x; default -> 0; }";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Switch(switch) = expression.kind else {
        panic!("expected switch expression");
    };
    let pattern = switch.cases[0].labels[0]
        .pattern
        .as_ref()
        .expect("expected record pattern");
    assert!(pattern.is_record);
    assert_eq!(pattern.type_name, "Point");
    assert_eq!(pattern.components.len(), 2);
    assert_eq!(pattern.components[0].type_name, "int");
    assert_eq!(pattern.components[0].name, "x");
    let nested = &pattern.components[1];
    assert!(nested.is_record);
    assert_eq!(nested.type_name, "Point");
    assert_eq!(nested.components.len(), 2);
    assert_eq!(nested.components[0].name, "y");
    assert_eq!(nested.components[1].name, "z");
    assert_eq!(
        pattern.span.as_str(source),
        "Point(int x, Point(int y, int z))"
    );
}

#[test]
fn parses_prefix_and_postfix_increment_expressions() {
    for source in ["++value", "--value", "value++", "value--"] {
        let expression = parse_expression(source).unwrap();
        assert!(
            matches!(
                expression.kind,
                ExpressionKind::Unary { .. } | ExpressionKind::Postfix { .. }
            ),
            "unexpected expression for {source:?}"
        );
    }
}

#[derive(Default)]
struct ExpressionRecorder(Vec<&'static str>);

impl JavaVisitor for ExpressionRecorder {
    type Break = ();

    fn visit_expression(&mut self, node: &Expression) -> ControlFlow<()> {
        self.0.push(match &node.kind {
            ExpressionKind::Literal(_) => "literal",
            ExpressionKind::Name(_) => "name",
            ExpressionKind::Parenthesized(_) => "parenthesized",
            ExpressionKind::Unary { .. } => "unary",
            ExpressionKind::Postfix { .. } => "postfix",
            ExpressionKind::Binary { .. } => "binary",
            ExpressionKind::Conditional { .. } => "conditional",
            ExpressionKind::Assignment { .. } => "assignment",
            ExpressionKind::Cast { .. } => "cast",
            ExpressionKind::InstanceOf { .. } => "instanceof",
            ExpressionKind::FieldAccess { .. } => "field",
            ExpressionKind::ArrayAccess { .. } => "array-access",
            ExpressionKind::MethodInvocation { .. } => "invocation",
            ExpressionKind::ObjectCreation { .. } => "object-creation",
            ExpressionKind::ArrayCreation { .. } => "array-creation",
            ExpressionKind::ArrayInitializer { .. } => "array-initializer",
            ExpressionKind::ConstructorInvocation { .. } => "constructor-invocation",
            ExpressionKind::Lambda(_) => "lambda",
            ExpressionKind::MethodReference { .. } => "method-reference",
            ExpressionKind::Switch(_) => "switch",
        });
        walk_expression(self, node)
    }
}

#[test]
fn generic_expression_visitor_traverses_nested_expressions_once() {
    let expression = parse_expression("a + b * c").unwrap();
    let mut recorder = ExpressionRecorder::default();
    let result = recorder.visit_expression(&expression);

    assert_eq!(result, ControlFlow::Continue(()));
    assert_eq!(recorder.0, ["binary", "name", "binary", "name", "name"]);
}

#[test]
fn parses_typed_yield_expressions_in_switch_expression_blocks() {
    let source = r#"switch (value) { case 1 -> { yield value + 1; } default -> { yield 0; } }"#;
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Switch(switch) = expression.kind else {
        panic!("expected switch expression");
    };
    let hugtak_lang::java::SwitchExpressionBody::Block(block) = &switch.cases[0].body else {
        panic!("expected switch block arm");
    };
    let hugtak_lang::java::Statement::Yield(yield_statement) = &block.statements[0] else {
        panic!("expected yield statement");
    };
    assert!(matches!(
        yield_statement
            .expression_ast
            .as_ref()
            .map(|expression| &expression.kind),
        Some(ExpressionKind::Binary { .. })
    ));
}

#[test]
fn rejects_incomplete_general_expressions() {
    for source in [
        "a +",
        "a =",
        "(int) +",
        "array[",
        "object.method(",
        "new Widget(",
        "new int[",
        "value ->",
        "String::",
        "value instanceof",
        "a ? b",
        "switch (value) { case 1 -> }",
    ] {
        assert!(
            parse_expression(source).is_err(),
            "unexpectedly accepted incomplete expression {source:?}"
        );
    }
}

#[test]
fn structural_printer_includes_general_expression_nodes() {
    let unit = parse("class Example { int value() { return calculate(1 + 2); } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("MethodInvocation"));
    assert!(output.contains("BinaryExpression"));
}

#[test]
fn parses_unnamed_and_nested_unnamed_patterns_in_switch_expressions() {
    let source =
        "switch (value) { case _ -> 0; case Point(_, Point(int _, _)) -> 1; default -> 2; }";
    let expression = parse_expression(source).unwrap();
    let ExpressionKind::Switch(switch) = expression.kind else {
        panic!("expected switch expression");
    };

    let unnamed = switch.cases[0].labels[0]
        .pattern
        .as_ref()
        .expect("expected unnamed pattern");
    assert!(unnamed.is_unnamed);
    assert_eq!(unnamed.span.as_str(source), "_");

    let record = switch.cases[1].labels[0]
        .pattern
        .as_ref()
        .expect("expected record pattern");
    assert!(record.is_record);
    assert!(record.components[0].is_unnamed);
    let nested = &record.components[1];
    assert!(nested.is_record);
    assert_eq!(nested.components[0].name, "_");
    assert!(nested.components[1].is_unnamed);
}

#[test]
fn parses_unnamed_instanceof_pattern_bindings() {
    let expression = parse_expression("value instanceof String _").unwrap();
    let ExpressionKind::InstanceOf { pattern, .. } = expression.kind else {
        panic!("expected instanceof expression");
    };
    assert_eq!(pattern.as_deref(), Some("_"));
}
