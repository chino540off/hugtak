#![cfg(feature = "java")]

//! Keywords must be complete words: an identifier that merely starts with a
//! keyword (`assertEquals`, `returnValue`, `publicKey`, ...) is an identifier.

use hugtak_lang::java::{parse, ClassMember, SourceSpan, Statement, TypeDeclaration, Visibility};

/// Parses `body` as the body of a method and returns its statements.
fn statements(body: &str) -> (String, Vec<Statement>) {
    let source = format!("class Example {{ void run() {{ {body} }} }}");
    let unit = parse(&source).unwrap_or_else(|error| panic!("{body}: {error}"));
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected a class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected a method declaration");
    };
    let statements = method
        .body_ast
        .as_ref()
        .expect("method body AST")
        .statements
        .clone();
    (source, statements)
}

/// The statement's source text, with exactly one trailing `;`.
fn statement_text(source: &str, span: &SourceSpan) -> String {
    format!("{};", span.as_str(source).trim().trim_end_matches(';'))
}

fn single_statement(body: &str) -> (String, Statement) {
    let (source, mut statements) = statements(body);
    assert_eq!(statements.len(), 1, "{body}");
    (source, statements.remove(0))
}

#[test]
fn identifiers_starting_with_statement_keywords_are_expressions() {
    for body in [
        "assertEquals(expected, actual);",
        "throwable = cause;",
        "returnValue = 1;",
        "yieldCount = 2;",
        "breakpoint = 3;",
        "continueFlag = false;",
        "doWork();",
        "ifPresent(value);",
        "trySomething();",
        "switchMode();",
        "whileLoop = true;",
        "forEach(item);",
        "synchronizedList.clear();",
        "newValue = old;",
        "thisValue = otherValue;",
        "superClass = parent;",
    ] {
        let (source, statement) = single_statement(body);
        let Statement::Expression(expression) = &statement else {
            panic!("{body} should parse as an expression statement, got {statement:?}");
        };
        assert_eq!(statement_text(&source, &expression.span), body);
    }
}

#[test]
fn identifiers_starting_with_literal_keywords_are_identifiers() {
    let (source, statement) = single_statement("nullable = trueValue || falsePositive;");
    let Statement::Expression(expression) = statement else {
        panic!("expected an expression statement");
    };
    assert_eq!(
        statement_text(&source, &expression.span),
        "nullable = trueValue || falsePositive;"
    );
}

#[test]
fn keywords_followed_by_a_separator_still_parse() {
    let (_, statements) =
        statements("assert ready : \"not ready\"; if (ready) { throw failure; } return result;");
    assert!(matches!(statements[0], Statement::Assert(_)));
    assert!(matches!(statements[1], Statement::If(_)));
    assert!(matches!(statements[2], Statement::Return(_)));
}

#[test]
fn return_keyword_and_return_prefixed_identifier_are_told_apart() {
    let (source, statements) = statements("returnValue = 1; return returnValue;");
    assert!(matches!(statements[0], Statement::Expression(_)));
    let Statement::Return(statement) = &statements[1] else {
        panic!("expected a return statement");
    };
    let expression = statement.expression.expect("return expression");
    assert_eq!(expression.as_str(&source), "returnValue");
}

#[test]
fn type_names_starting_with_keywords_are_not_split() {
    let source = "class Holder { publicKey key; intList values; finalizer cleanup; }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected a class declaration");
    };

    let fields: Vec<_> = class
        .members
        .iter()
        .map(|member| match member {
            ClassMember::Field(field) => (
                field.name.as_str(),
                field.type_name.as_str(),
                field.visibility,
                field.modifiers.is_empty(),
            ),
            other => panic!("expected a field, got {other:?}"),
        })
        .collect();

    assert_eq!(
        fields,
        [
            ("key", "publicKey", Visibility::PackagePrivate, true),
            ("values", "intList", Visibility::PackagePrivate, true),
            ("cleanup", "finalizer", Visibility::PackagePrivate, true),
        ]
    );
}

#[test]
fn local_variables_with_keyword_prefixed_types_and_names() {
    let (_, statement) = single_statement("doubleBuffer interval = create();");
    let Statement::LocalVariableDeclaration(declaration) = statement else {
        panic!("expected a local variable declaration");
    };
    assert_eq!(declaration.type_name, "doubleBuffer");
}

#[test]
fn annotations_starting_with_interface_are_annotations() {
    let source = "@interfaceMarker class Annotated {}";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected a class declaration, not an annotation type");
    };
    assert_eq!(class.name, "Annotated");
}
