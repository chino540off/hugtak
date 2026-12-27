#![cfg(feature = "java")]

use hugtak_lang::java::{parse, print_java_ast, JavaAstPrinterOptions};

#[test]
fn prints_a_stable_golden_tree_for_a_generic_class() {
    let source = "class Box<T> { T value; }";
    let unit = parse(source).unwrap();

    let expected = format!(
        "CompilationUnit\n  SourceFile bytes={}\n  Class Box visibility=PackagePrivate modifiers=[]\n    TypeParameter T\n    Field value type=T visibility=PackagePrivate modifiers=[]\n      JavaType T arrays=0\n",
        source.len()
    );
    assert_eq!(
        print_java_ast(&unit, JavaAstPrinterOptions::default()),
        expected
    );
    assert_eq!(
        print_java_ast(&unit, JavaAstPrinterOptions::default()),
        print_java_ast(&unit, JavaAstPrinterOptions::default())
    );
}

#[test]
fn prints_modules_annotations_records_enums_and_nested_types() {
    let source = r#"
        @Info("api")
        open module example.app {
            requires transitive java.sql;
        }
    "#;
    let module = parse(source).unwrap();
    let module_tree = print_java_ast(&module, JavaAstPrinterOptions::default());
    assert!(module_tree.contains("Module example.app open=true"));
    assert!(module_tree.contains("Requires java.sql static=false transitive=true"));
    assert!(module_tree.contains("Annotation @Info"));

    let source = r#"
        @Entity
        record Point<T>(@Label T x, T y) {
            class Nested {}
        }
        enum State { READY, RUNNING; }
        interface Contract { void execute(); }
        @interface Marker { String value() default "x"; }
    "#;
    let unit = parse(source).unwrap();
    let tree = print_java_ast(&unit, JavaAstPrinterOptions::default());
    for expected in [
        "Record Point",
        "RecordComponent x",
        "Enum State",
        "EnumConstant READY",
        "Interface Contract",
        "AnnotationInterface Marker",
        "AnnotationMember value",
        "Class Nested",
    ] {
        assert!(tree.contains(expected), "missing {expected} in:\n{tree}");
    }
}

#[test]
fn prints_parameter_modifiers_and_varargs_annotations() {
    let unit = parse("class Example { void method(@Param final String @Ellipsis ... values) {} }")
        .unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());

    assert!(output.contains("Parameter values final type=String..."));
    assert!(output.contains("@Param"));
    assert!(output.contains("@Ellipsis"));
}

#[test]
fn prints_receiver_parameters() {
    let unit = parse("class Example { void method(Example this, String value) {} }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());

    assert!(output.contains("ReceiverParameter this type=Example"));
}

#[test]
fn prints_static_initializer_blocks_with_optional_source_fragments() {
    let source = "class Example { { initializeInstance(); } static { initializeStatic(); } }";
    let unit = parse(source).unwrap();

    let tree = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(tree.contains("InstanceInitializerBlock"));
    assert!(tree.contains("StaticInitializerBlock"));
    assert!(!tree.contains("source="));

    let detailed = print_java_ast(
        &unit,
        JavaAstPrinterOptions {
            show_spans: true,
            show_source_fragments: true,
        },
    );
    assert!(detailed.contains("InstanceInitializerBlock source=\"{ initializeInstance(); }\""));
    assert!(detailed.contains("StaticInitializerBlock source=\"{ initializeStatic(); }\""));
    assert!(detailed.contains(" @"));
}

#[test]
fn span_and_source_fragment_options_are_independent() {
    let source = "class C { void f() { return; } }";
    let unit = parse(source).unwrap();

    let spans = print_java_ast(
        &unit,
        JavaAstPrinterOptions {
            show_spans: true,
            show_source_fragments: false,
        },
    );
    assert!(spans.contains(" @0.."));
    assert!(!spans.contains(" source="));

    let fragments = print_java_ast(
        &unit,
        JavaAstPrinterOptions {
            show_spans: false,
            show_source_fragments: true,
        },
    );
    assert!(fragments.contains("source="));
    assert!(!fragments.contains(" @0.."));
    assert!(fragments.contains(r#"source="{ return; }""#));
}

#[test]
fn prints_structured_annotation_expression_nodes() {
    let unit =
        parse("@Config(enabled = FEATURE && !OTHER, count = 1 + 2 * 3) class Example {}").unwrap();
    let tree = print_java_ast(&unit, JavaAstPrinterOptions::default());

    for expected in [
        "BinaryExpression &&",
        "UnaryExpression !",
        "AnnotationName FEATURE",
        "AnnotationName OTHER",
        "BinaryExpression +",
        "BinaryExpression *",
        "AnnotationLiteral \"1\"",
        "AnnotationLiteral \"2\"",
        "AnnotationLiteral \"3\"",
    ] {
        assert!(tree.contains(expected), "missing {expected} in:\n{tree}");
    }
}
