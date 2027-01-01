#![cfg(feature = "java")]

mod support;

use hugtak_lang::java::{
    ClassMember, JavaParserOptions, JavaSourceLevel, Modifier, TypeArgument, TypeDeclaration,
    Visibility, parse, parse_with_options,
};
use rstest::rstest;
use support::java::java_parser_options;

const PERSON: &str = include_str!("corpus/java/person.java");

#[test]
fn parses_package_imports_class_fields_and_methods() {
    let unit = parse(PERSON).expect("fixture should parse");
    assert_eq!(unit.package.as_ref().unwrap().name, "com.example");
    assert_eq!(unit.imports.len(), 2);
    assert_eq!(unit.imports[0].name, "java.util.List");
    assert!(unit.imports[1].is_wildcard);

    let class = match &unit.types[0] {
        TypeDeclaration::Class(class) => class,
        _ => panic!("expected class declaration"),
    };
    assert_eq!(class.name, "Person");
    assert_eq!(class.visibility, Visibility::Public);
    assert_eq!(class.members.len(), 7);

    let fields: Vec<_> = class
        .members
        .iter()
        .filter_map(|m| match m {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .collect();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].name, "name");
    assert_eq!(fields[0].visibility, Visibility::Private);
    assert_eq!(fields[1].visibility, Visibility::Protected);
    assert_eq!(fields[2].visibility, Visibility::Public);
    assert!(fields[2].modifiers.contains(&Modifier::Static));
    assert!(fields[2].modifiers.contains(&Modifier::Final));

    let methods: Vec<_> = class
        .members
        .iter()
        .filter_map(|m| match m {
            ClassMember::Method(method) => Some(method),
            _ => None,
        })
        .collect();
    assert_eq!(methods.len(), 3);
    assert_eq!(methods[0].name, "getName");
    assert_eq!(methods[0].visibility, Visibility::Public);
    assert_eq!(methods[1].visibility, Visibility::Protected);
    assert_eq!(methods[2].visibility, Visibility::Private);
    assert!(methods.iter().all(|method| method.body.is_some()));

    let constructor = class
        .members
        .iter()
        .find_map(|m| match m {
            ClassMember::Constructor(value) => Some(value),
            _ => None,
        })
        .unwrap();
    assert_eq!(constructor.name, "Person");
    assert_eq!(constructor.parameters.len(), 2);
    assert_eq!(constructor.visibility, Visibility::Public);
}

#[test]
fn source_spans_refer_to_original_text() {
    let unit = parse(PERSON).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let class_text = class.span.as_str(&unit.source.text);
    assert!(class_text.starts_with("public class Person"));
    let method = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Method(method) if method.name == "getName" => Some(method),
            _ => None,
        })
        .unwrap();
    let body = method.body.unwrap().as_str(&unit.source.text);
    assert!(body.contains("return name;"));
}

#[test]
fn rejects_incomplete_class_declarations() {
    assert!(parse("public class Broken { private String value; ").is_err());
}

#[test]
fn parses_package_private_visibility_and_static_imports() {
    let source = include_str!("corpus/java/package_private.java");
    let unit = parse(source).unwrap();
    let class = match &unit.types[0] {
        TypeDeclaration::Class(class) => class,
        _ => panic!("expected class declaration"),
    };
    assert_eq!(class.visibility, Visibility::PackagePrivate);
    let field = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();
    assert_eq!(field.visibility, Visibility::PackagePrivate);

    let imports = parse(include_str!("corpus/java/imports.java")).unwrap();
    assert_eq!(imports.imports.len(), 2);
    assert!(imports.imports[1].is_static);
    let class = match &imports.types[0] {
        TypeDeclaration::Class(class) => class,
        _ => panic!("expected class declaration"),
    };
    let field = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();
    assert_eq!(field.type_name, "Map<String, String>");
}

#[test]
fn preserves_import_names_starting_with_static_and_trims_type_names() {
    let source = "import staticFoo.Bar;\nclass Sample { Map<String, String> values; }";
    let unit = parse(source).unwrap();

    assert_eq!(unit.imports[0].name, "staticFoo.Bar");
    assert!(!unit.imports[0].is_static);

    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let field = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();
    assert_eq!(field.type_name, "Map<String, String>");
}

#[test]
fn parses_additional_raw_java_corpus_files() {
    for source in [
        include_str!("corpus/java/empty_class.java"),
        include_str!("corpus/java/visibility.java"),
        include_str!("corpus/java/constructors.java"),
        include_str!("corpus/java/methods.java"),
    ] {
        let unit = parse(source).expect("corpus fixture should parse");
        assert_eq!(unit.types.len(), 1);
    }
}

#[test]
fn expands_multi_declarator_fields_into_separate_members() {
    let source = "class Example { private static final int first = 1, second = 2; }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    let fields: Vec<_> = class
        .members
        .iter()
        .filter_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .collect();

    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].name, "first");
    assert_eq!(fields[1].name, "second");
    for field in fields {
        assert_eq!(field.type_name, "int");
        assert_eq!(field.visibility, Visibility::Private);
        assert!(field.modifiers.contains(&Modifier::Static));
        assert!(field.modifiers.contains(&Modifier::Final));
        assert_eq!(
            field.span.as_str(&unit.source.text),
            "private static final int first = 1, second = 2;"
        );
    }
}

#[test]
fn parses_static_initializer_blocks_and_preserves_member_order() {
    let source = "class Example { int before; static { int first = 1; { int nested = 2; } } void method() {} static { int second = 3; } int after; }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    assert_eq!(class.members.len(), 5);
    assert!(matches!(&class.members[0], ClassMember::Field(field) if field.name == "before"));
    let ClassMember::StaticInitializer(first) = &class.members[1] else {
        panic!("expected first static initializer");
    };
    assert_eq!(
        first.body.as_str(&unit.source.text),
        "{ int first = 1; { int nested = 2; } }"
    );
    assert_eq!(
        first.span.as_str(&unit.source.text),
        "static { int first = 1; { int nested = 2; } }"
    );
    assert!(matches!(&class.members[2], ClassMember::Method(method) if method.name == "method"));
    assert!(matches!(
        &class.members[3],
        ClassMember::StaticInitializer(_)
    ));
    assert!(matches!(&class.members[4], ClassMember::Field(field) if field.name == "after"));
}

#[test]
fn parses_static_initializers_in_enum_and_record_bodies() {
    let unit = parse(
        "enum State { READY; static { int value = 1; } } record Point(int x) { static { int value = 2; } }",
    )
    .unwrap();

    let TypeDeclaration::Enum(enumeration) = &unit.types[0] else {
        panic!("expected enum declaration");
    };
    assert!(matches!(
        enumeration.members.as_slice(),
        [ClassMember::StaticInitializer(_)]
    ));

    let TypeDeclaration::Record(record) = &unit.types[1] else {
        panic!("expected record declaration");
    };
    assert!(matches!(
        record.members.as_slice(),
        [ClassMember::StaticInitializer(_)]
    ));
}

#[test]
fn parses_instance_initializer_blocks_and_preserves_member_order() {
    let source = "class Example { int before; { int first = 1; { int nested = 2; } } static { int second = 3; } void method() {} }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    assert_eq!(class.members.len(), 4);
    assert!(matches!(&class.members[0], ClassMember::Field(field) if field.name == "before"));
    let ClassMember::InstanceInitializer(instance) = &class.members[1] else {
        panic!("expected instance initializer");
    };
    assert_eq!(
        instance.body.as_str(&unit.source.text),
        "{ int first = 1; { int nested = 2; } }"
    );
    assert_eq!(
        instance.span.as_str(&unit.source.text),
        "{ int first = 1; { int nested = 2; } }"
    );
    assert!(matches!(
        &class.members[2],
        ClassMember::StaticInitializer(_)
    ));
    assert!(matches!(&class.members[3], ClassMember::Method(method) if method.name == "method"));
}

#[test]
fn parses_instance_initializers_in_enum_bodies_but_rejects_them_in_records() {
    let unit = parse("enum State { READY; { initialize(); } }").unwrap();

    let TypeDeclaration::Enum(enumeration) = &unit.types[0] else {
        panic!("expected enum declaration");
    };
    assert!(matches!(
        enumeration.members.as_slice(),
        [ClassMember::InstanceInitializer(_)]
    ));

    assert!(parse("record Point(int x) { { initialize(); } }").is_err());
}

#[test]
fn rejects_incomplete_initializers_and_interface_initializer_blocks() {
    assert!(parse("class Example { static {").is_err());
    assert!(parse("class Example { {").is_err());
    assert!(parse("interface Example { static { } }").is_err());
    assert!(parse("interface Example { { } }").is_err());
}

#[test]
fn distinguishes_varargs_parameters_from_array_parameters() {
    let source = "class Example { void arrays(String[] values) {} void varargs(String... values) {} void mixed(int count, String... values) {} }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    let methods: Vec<_> = class
        .members
        .iter()
        .filter_map(|member| match member {
            ClassMember::Method(method) => Some(method),
            _ => None,
        })
        .collect();

    assert!(!methods[0].parameters[0].is_varargs);
    assert_eq!(methods[0].parameters[0].ty.array_dimensions, 1);
    assert!(methods[1].parameters[0].is_varargs);
    assert_eq!(methods[1].parameters[0].type_name, "String");
    assert_eq!(
        methods[1].parameters[0].span.as_str(&unit.source.text),
        "String... values"
    );
    assert!(methods[2].parameters[1].is_varargs);
    assert!(!methods[2].parameters[0].is_varargs);
}

#[test]
fn requires_varargs_parameter_to_be_last() {
    assert!(parse("class Example { void invalid(String... values, int count) {} }").is_err());
    assert!(parse("class Example { void invalid(String... first, String... second) {} }").is_err());
}

#[test]
fn parses_unqualified_and_qualified_receiver_parameters() {
    let source = r#"
        class Outer {
            class Inner {
                void own(@Receiver Inner this, String value) {}
                Inner(Outer Outer.this, String... values) {}
            }
        }
    "#;
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(outer) = &unit.types[0] else {
        panic!("expected outer class");
    };
    let ClassMember::NestedType(inner) = &outer.members[0] else {
        panic!("expected nested class");
    };
    let TypeDeclaration::Class(inner) = inner.as_ref() else {
        panic!("expected inner class");
    };

    let ClassMember::Method(method) = &inner.members[0] else {
        panic!("expected method");
    };
    let receiver = method.receiver.as_ref().expect("method receiver");
    assert_eq!(receiver.ty.name, "Inner");
    assert_eq!(receiver.qualifier, None);
    assert_eq!(receiver.annotations[0].name, "Receiver");
    assert_eq!(
        receiver.span.as_str(&unit.source.text),
        "@Receiver Inner this"
    );
    assert_eq!(method.parameters[0].name, "value");

    let ClassMember::Constructor(constructor) = &inner.members[1] else {
        panic!("expected constructor");
    };
    let receiver = constructor.receiver.as_ref().expect("constructor receiver");
    assert_eq!(receiver.ty.name, "Outer");
    assert_eq!(receiver.qualifier.as_deref(), Some("Outer"));
    assert_eq!(receiver.span.as_str(&unit.source.text), "Outer Outer.this");
    assert!(constructor.parameters[0].is_varargs);
}

#[test]
fn rejects_receiver_parameters_after_regular_parameters_or_more_than_once() {
    assert!(parse("class Example { void invalid(String value, Example this) {} }").is_err());
    assert!(parse("class Example { void invalid(Example this, Example other.this) {} }").is_err());
}

#[test]
fn preserves_parameter_modifiers_and_varargs_ellipsis_annotations() {
    let source = "class Example { void method(final int count, @Param final String @Ellipsis ... values) {} }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };

    let fixed = &method.parameters[0];
    assert!(fixed.modifiers.contains(&Modifier::Final));
    assert!(!fixed.is_varargs);

    let varargs = &method.parameters[1];
    assert!(varargs.is_varargs);
    assert!(varargs.modifiers.contains(&Modifier::Final));
    assert_eq!(varargs.annotations[0].name, "Param");
    assert_eq!(varargs.ellipsis_annotations[0].name, "Ellipsis");
    assert_eq!(
        varargs.span.as_str(&unit.source.text),
        "@Param final String @Ellipsis ... values"
    );
}

#[test]
fn preserves_source_order_across_all_class_member_forms() {
    let source =
        "class Example { int field; static {} { } Example() {} void method() {} class Nested {} }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    assert_eq!(class.members.len(), 6);
    assert!(matches!(&class.members[0], ClassMember::Field(field) if field.name == "field"));
    assert!(matches!(
        &class.members[1],
        ClassMember::StaticInitializer(_)
    ));
    assert!(matches!(
        &class.members[2],
        ClassMember::InstanceInitializer(_)
    ));
    assert!(
        matches!(&class.members[3], ClassMember::Constructor(constructor) if constructor.name == "Example")
    );
    assert!(matches!(&class.members[4], ClassMember::Method(method) if method.name == "method"));
    assert!(matches!(&class.members[5], ClassMember::NestedType(_)));
}

#[test]
fn retains_complete_method_and_constructor_parameter_types() {
    let source = r#"
        class Example<T> {
            Example(Example<T> this, java.util.List<? extends T> items, String[] names) {}
            void method(Example<T> this, java.util.Map<String, ? super T>[]... values) {}
        }
    "#;
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };

    let ClassMember::Constructor(constructor) = &class.members[0] else {
        panic!("expected constructor");
    };
    assert_eq!(constructor.receiver.as_ref().unwrap().ty.arguments.len(), 1);
    let list = &constructor.parameters[0];
    assert_eq!(list.ty.name, "java.util.List");
    assert_eq!(list.ty.arguments.len(), 1);
    assert_eq!(list.type_name, "java.util.List<? extends T>");
    let TypeArgument::Wildcard { upper_bound, .. } = &list.ty.arguments[0] else {
        panic!("expected an extends wildcard");
    };
    assert_eq!(upper_bound.as_ref().unwrap().name, "T");

    let array = &constructor.parameters[1];
    assert_eq!(array.ty.name, "String");
    assert_eq!(array.ty.array_dimensions, 1);
    assert!(!array.is_varargs);

    let ClassMember::Method(method) = &class.members[1] else {
        panic!("expected method");
    };
    assert_eq!(method.receiver.as_ref().unwrap().ty.arguments.len(), 1);
    let varargs = &method.parameters[0];
    assert!(varargs.is_varargs);
    assert_eq!(varargs.ty.name, "java.util.Map");
    assert_eq!(varargs.ty.array_dimensions, 1);
    assert_eq!(varargs.ty.arguments.len(), 2);
    let TypeArgument::Wildcard { lower_bound, .. } = &varargs.ty.arguments[1] else {
        panic!("expected a super wildcard");
    };
    assert_eq!(lower_bound.as_ref().unwrap().name, "T");
}

#[test]
fn defaults_to_java_25_without_preview_features() {
    let unit = parse("class Sample {}").unwrap();

    assert_eq!(unit.options.source_level, JavaSourceLevel::JAVA_25);
    assert!(!unit.options.enable_preview_features);
}

#[rstest]
fn supports_explicit_source_level_and_preview_configuration(
    java_parser_options: JavaParserOptions,
) {
    let options = java_parser_options;
    let unit = parse_with_options("class Sample {}", &options).unwrap();

    assert_eq!(unit.options, options);
    assert_eq!(unit.options.source_level.release(), 21);
    assert!(unit.options.enable_preview_features);
}

#[rstest]
#[case(8, Some(JavaSourceLevel::JAVA_8))]
#[case(21, Some(JavaSourceLevel::JAVA_21))]
#[case(25, Some(JavaSourceLevel::JAVA_25))]
#[case(7, None)]
#[case(26, None)]
fn validates_supported_java_source_level_range(
    #[case] release: u8,
    #[case] expected: Option<JavaSourceLevel>,
) {
    assert_eq!(JavaSourceLevel::new(release), expected);
}

#[test]
fn parse_errors_expose_source_location_and_span() {
    let source = "class Valid {}\nclass Broken {";
    let error = parse(source).unwrap_err();
    let (line, column) = error.line_column();
    let span = error.span();

    assert!(line >= 2);
    assert!(column >= 1);
    assert!(span.start <= source.len());
    assert!(span.end <= source.len());
    assert!(!error.message().is_empty());
}
