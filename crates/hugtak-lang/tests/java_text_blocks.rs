#![cfg(feature = "java")]

use hugtak_lang::java::{ClassMember, ExpressionKind, TypeDeclaration, parse, parse_expression};

#[test]
fn parses_text_block_literals_and_preserves_source_spans() {
    let source = "\"\"\"\n    first line\n    second line\n    \"\"\"";
    let expression = parse_expression(source).expect("text block should parse");

    assert_eq!(expression.span.as_str(source), source);
    assert!(matches!(
        expression.kind,
        ExpressionKind::Literal(ref value) if value == source
    ));
}

#[test]
fn parses_text_blocks_with_blank_lines_and_escaped_quotes() {
    let source = "\"\"\"\n    first\n\n    quote: \\\"\"\"\n    last\n    \"\"\"";
    let expression = parse_expression(source).expect("text block should parse");
    assert_eq!(expression.span.as_str(source), source);
    assert!(matches!(expression.kind, ExpressionKind::Literal(_)));
}

#[test]
fn parses_text_blocks_in_fields_and_preserves_member_spans() {
    let source = "class Example { String message = \"\"\"\n    hello\n    world\n    \"\"\"; }";
    let unit = parse(source).expect("field text block should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Field(field) = &class.members[0] else {
        panic!("expected field");
    };
    assert_eq!(
        field.span.as_str(&unit.source.text),
        "String message = \"\"\"\n    hello\n    world\n    \"\"\";"
    );
}

#[test]
fn rejects_text_blocks_without_an_opening_line_terminator() {
    for source in ["\"\"\"same line\"\"\"", "\"\"\"   no newline\"\"\""] {
        assert!(parse_expression(source).is_err(), "accepted {source:?}");
    }
}
