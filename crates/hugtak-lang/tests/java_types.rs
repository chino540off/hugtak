#![cfg(feature = "java")]

use hugtak_lang::java::{
    AnnotationExpressionKind, AnnotationValue, ClassMember, TypeArgument, TypeDeclaration,
    TypeKind, parse,
};

#[test]
fn parses_all_top_level_type_declaration_categories() {
    let source = r#"
        class Plain {}
        interface Contract {}
        enum State { READY, RUNNING, DONE }
        record Point(int x, int y) {}
        @interface Marker { String value(); int count() default 1; }
    "#;
    let unit = parse(source).expect("all declaration forms should parse");

    assert_eq!(unit.types.len(), 5);
    assert_eq!(unit.types[0].kind(), TypeKind::Class);
    assert_eq!(unit.types[1].kind(), TypeKind::Interface);
    assert_eq!(unit.types[2].kind(), TypeKind::Enum);
    assert_eq!(unit.types[3].kind(), TypeKind::Record);
    assert_eq!(unit.types[4].kind(), TypeKind::Annotation);
    assert_eq!(
        unit.types
            .iter()
            .map(TypeDeclaration::name)
            .collect::<Vec<_>>(),
        ["Plain", "Contract", "State", "Point", "Marker"]
    );

    let TypeDeclaration::Enum(state) = &unit.types[2] else {
        panic!("expected enum")
    };
    assert_eq!(
        state
            .constants
            .iter()
            .map(|value| value.name.as_str())
            .collect::<Vec<_>>(),
        ["READY", "RUNNING", "DONE"]
    );

    let TypeDeclaration::Record(point) = &unit.types[3] else {
        panic!("expected record")
    };
    assert_eq!(point.components.len(), 2);
    assert_eq!(point.components[0].name, "x");
    assert_eq!(point.components[1].name, "y");

    let TypeDeclaration::Annotation(marker) = &unit.types[4] else {
        panic!("expected annotation")
    };
    assert_eq!(marker.members.len(), 2);
    assert_eq!(marker.members[1].name, "count");
    assert!(marker.members[1].default_value.is_some());
}

#[test]
fn parses_generic_bounds_wildcards_and_inheritance_clauses() {
    let source = r#"
        sealed class Box<T extends Number & Comparable<T>>
            extends Base<T> implements Serializable permits IntBox {
            List<? extends T> values;
        }
    "#;
    let unit = parse(source).expect("generic class should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class")
    };

    assert_eq!(class.type_parameters.len(), 1);
    assert_eq!(class.type_parameters[0].name, "T");
    assert_eq!(class.type_parameters[0].bounds.len(), 2);
    assert_eq!(class.extends[0].name, "Base");
    assert_eq!(class.implements[0].name, "Serializable");
    assert_eq!(class.permits[0].name, "IntBox");

    let field = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .expect("field should be parsed");
    assert_eq!(field.type_name, "List<? extends T>");
}

#[test]
fn parses_nested_type_declarations_in_source_order() {
    let source = r#"
        class Outer {
            class Inner {}
            interface NestedContract {}
            enum NestedState { ON, OFF }
        }
    "#;
    let unit = parse(source).expect("nested declarations should parse");
    let TypeDeclaration::Class(outer) = &unit.types[0] else {
        panic!("expected class")
    };
    let nested: Vec<_> = outer
        .members
        .iter()
        .filter_map(|member| match member {
            ClassMember::NestedType(value) => Some(value.as_ref()),
            _ => None,
        })
        .collect();

    assert_eq!(nested.len(), 3);
    assert_eq!(
        nested.iter().map(|ty| ty.name()).collect::<Vec<_>>(),
        ["Inner", "NestedContract", "NestedState"]
    );
}

#[test]
fn parses_structured_generic_field_types() {
    let source = "class Example { java.util.Map<String, ? super Number>[] values; }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class")
    };
    let field = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();

    assert_eq!(field.type_name, "java.util.Map<String, ? super Number>[]");
    assert_eq!(field.ty.name, "java.util.Map");
    assert_eq!(field.ty.array_dimensions, 1);
    assert_eq!(field.ty.arguments.len(), 2);
    assert!(matches!(
        &field.ty.arguments[1],
        TypeArgument::Wildcard { lower_bound: Some(bound), .. } if bound.name == "Number"
    ));
}

#[test]
fn parses_module_descriptors_and_all_directive_kinds() {
    use hugtak_lang::java::ModuleDirective;

    let source = r#"
        open module com.example.app {
            requires static transitive com.example.logging;
            requires java.sql;
            exports com.example.api to com.example.client, com.example.test;
            opens com.example.internal to com.example.framework;
            uses com.example.spi.Service;
            provides com.example.spi.Service with com.example.impl.DefaultService, com.example.impl.FastService;
        }
    "#;
    let unit = parse(source).expect("module descriptor should parse");
    let module = unit.module.expect("module declaration should be retained");
    assert_eq!(module.name, "com.example.app");
    assert!(module.is_open);
    assert_eq!(module.directives.len(), 6);
    assert!(matches!(
        &module.directives[0],
        ModuleDirective::Requires { module, is_static: true, is_transitive: true, .. }
            if module == "com.example.logging"
    ));
    assert!(matches!(
        &module.directives[2],
        ModuleDirective::Exports { package, targets, .. }
            if package == "com.example.api" && targets == &["com.example.client", "com.example.test"]
    ));
    assert!(matches!(
        &module.directives[3],
        ModuleDirective::Opens { package, targets, .. }
            if package == "com.example.internal" && targets == &["com.example.framework"]
    ));
    assert!(matches!(
        &module.directives[4],
        ModuleDirective::Uses { service, .. } if service == "com.example.spi.Service"
    ));
    assert!(matches!(
        &module.directives[5],
        ModuleDirective::Provides { service, implementations, .. }
            if service == "com.example.spi.Service"
                && implementations == &["com.example.impl.DefaultService", "com.example.impl.FastService"]
    ));
}

#[test]
fn parses_interface_enum_and_record_members_as_structured_nodes() {
    use hugtak_lang::java::{InterfaceMember, Modifier};

    let source = r#"
        interface Contract {
            int VERSION = 1;
            void execute();
            default String description() { return "contract"; }
            class Nested {}
        }
        enum State {
            READY, RUNNING;
            private int code;
            public int code() { return 1; }
        }
        record Point(int x, int y) {
            public int sum() { return x + y; }
        }
    "#;
    let unit = parse(source).expect("member declarations should parse");

    let TypeDeclaration::Interface(contract) = &unit.types[0] else {
        panic!("expected interface");
    };
    assert!(
        contract.members.iter().any(
            |member| matches!(member, InterfaceMember::Field(field) if field.name == "VERSION")
        )
    );
    assert!(contract.members.iter().any(
        |member| matches!(member, InterfaceMember::Method(method) if method.name == "execute")
    ));
    assert!(contract.members.iter().any(|member| matches!(member, InterfaceMember::Method(method) if method.name == "description" && method.body.is_some() && method.modifiers.contains(&Modifier::Default))));
    assert!(
        contract.members.iter().any(
            |member| matches!(member, InterfaceMember::NestedType(ty) if ty.name() == "Nested")
        )
    );

    let TypeDeclaration::Enum(state) = &unit.types[1] else {
        panic!("expected enum");
    };
    assert_eq!(state.constants.len(), 2);
    assert!(
        state
            .members
            .iter()
            .any(|member| matches!(member, ClassMember::Field(field) if field.name == "code"))
    );
    assert!(
        state
            .members
            .iter()
            .any(|member| matches!(member, ClassMember::Method(method) if method.name == "code"))
    );

    let TypeDeclaration::Record(point) = &unit.types[2] else {
        panic!("expected record");
    };
    assert_eq!(point.components.len(), 2);
    assert!(
        point
            .members
            .iter()
            .any(|member| matches!(member, ClassMember::Method(method) if method.name == "sum"))
    );
}

#[test]
fn rejects_malformed_module_and_type_declarations() {
    assert!(parse("module broken { requires ; }").is_err());
    assert!(parse("interface Broken { void missing( }").is_err());
    assert!(parse("enum Broken { FIRST, ; int value }").is_err());
    assert!(parse("record Broken(int value { }").is_err());
}

#[test]
fn parses_named_positional_nested_and_array_annotation_values() {
    use hugtak_lang::java::AnnotationValue;

    let source = r#"
        @Info("primary", value = "example", tags = {"fast", "safe"}, nested = @Nested(enabled = true))
        class Annotated {}
    "#;
    let unit = parse(source).expect("nested annotation values should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let annotation = &class.annotations[0];
    assert_eq!(annotation.name, "Info");
    assert_eq!(annotation.values.len(), 4);
    assert!(annotation.values[0].name.is_none());
    assert!(matches!(
        &annotation.values[0].value,
        AnnotationValue::Expression(value)
            if matches!(&value.kind, AnnotationExpressionKind::Literal(literal) if literal == r#""primary""#)
    ));
    assert_eq!(annotation.values[1].name.as_deref(), Some("value"));
    assert!(
        matches!(&annotation.values[2].value, AnnotationValue::Array(values) if values.len() == 2)
    );
    assert_eq!(annotation.values[3].name.as_deref(), Some("nested"));
    assert!(matches!(
        &annotation.values[3].value,
        AnnotationValue::Annotation(value) if value.name == "Nested" && value.values.len() == 1
    ));
}

#[test]
fn parses_annotation_constant_expressions_with_precedence_and_spans() {
    use AnnotationExpressionKind as Expr;
    use AnnotationValue as Value;

    let source = r#"
        @Config(
            enabled = FEATURE_A && !FEATURE_B,
            retries = 1 + 2 * 3,
            mode = Mode.FAST,
            classType = String.class,
            level = (BASE << 2) | 1,
            selected = FLAG ? First.VALUE : Second.VALUE
        )
        class Example {}
    "#;
    let unit = parse(source).expect("constant annotation expressions should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let values = &class.annotations[0].values;

    let Value::Expression(enabled) = &values[0].value else {
        panic!("expected expression");
    };
    let Expr::Binary {
        operator,
        left,
        right,
    } = &enabled.kind
    else {
        panic!("expected logical binary expression");
    };
    assert_eq!(operator, "&&");
    assert!(
        matches!(&left.kind, Expr::Name(name) if name == "FEATURE_A"),
        "unexpected left expression: {:?}",
        left.kind
    );
    assert!(matches!(
        &right.kind,
        Expr::Unary { operator, operand }
            if operator == "!" && matches!(&operand.kind, Expr::Name(name) if name == "FEATURE_B")
    ));
    assert_eq!(
        enabled.span.as_str(&unit.source.text),
        "FEATURE_A && !FEATURE_B"
    );

    let Value::Expression(retries) = &values[1].value else {
        panic!("expected expression");
    };
    let Expr::Binary {
        operator, right, ..
    } = &retries.kind
    else {
        panic!("expected addition");
    };
    assert_eq!(operator, "+");
    assert!(matches!(&right.kind, Expr::Binary { operator, .. } if operator == "*"));

    let Value::Expression(mode) = &values[2].value else {
        panic!("expected expression");
    };
    assert!(matches!(&mode.kind, Expr::Name(name) if name == "Mode.FAST"));

    let Value::Expression(class_type) = &values[3].value else {
        panic!("expected expression");
    };
    assert!(matches!(&class_type.kind, Expr::Name(name) if name == "String.class"));

    let Value::Expression(level) = &values[4].value else {
        panic!("expected expression");
    };
    let Expr::Binary { operator, left, .. } = &level.kind else {
        panic!("expected bitwise expression");
    };
    assert_eq!(operator, "|");
    assert!(matches!(
        &left.kind,
        Expr::Parenthesized(inner)
            if matches!(&inner.kind, Expr::Binary { operator, .. } if operator == "<<")
    ));

    let Value::Expression(selected) = &values[5].value else {
        panic!("expected expression");
    };
    assert!(matches!(&selected.kind, Expr::Conditional { .. }));

    assert!(parse("@Broken(value = 1 + ) class Example {}").is_err());
}

#[test]
fn parses_enum_constant_arguments_bodies_and_record_compact_constructors() {
    let source = r#"
        enum Operation {
            ADD(1) { public int apply() { return 1; } },
            SUBTRACT(2);
            public int code() { return 0; }
        }
        record Pair(int left, int right) {
            Pair { if (left < 0) throw new IllegalArgumentException(); }
        }
    "#;
    let unit = parse(source).expect("enum constant bodies and compact constructors should parse");

    let TypeDeclaration::Enum(operation) = &unit.types[0] else {
        panic!("expected enum");
    };
    assert_eq!(operation.constants.len(), 2);
    assert!(operation.constants[0].arguments.is_some());
    assert!(
        operation.constants[0]
            .members
            .iter()
            .any(|member| matches!(member, ClassMember::Method(method) if method.name == "apply"))
    );
    assert!(
        operation
            .members
            .iter()
            .any(|member| matches!(member, ClassMember::Method(method) if method.name == "code"))
    );

    let TypeDeclaration::Record(pair) = &unit.types[1] else {
        panic!("expected record");
    };
    assert!(pair.members.iter().any(
        |member| matches!(member, ClassMember::Constructor(constructor)
            if constructor.name == "Pair" && constructor.parameters.is_empty() && constructor.body.is_some())
    ));
}

#[test]
fn preserves_annotations_on_members_parameters_and_nested_declarations() {
    let source = r#"
        class Service {
            @FieldTag private String name;

            @MethodTag("lookup")
            public @Nullable String find(@Named("id") @NonNull java.util.List<@TypeUse String> id) {
                return id;
            }

            @ConstructorTag
            public Service(@Config("primary") String config) {}

            @NestedTag
            class Nested {}
        }

        interface Contract {
            @ApiTag
            String execute(@RequestTag String request);
        }

        record Item(@ComponentTag String value) {
            @CompactTag
            Item {}
        }

        @interface Tags {
            @MemberTag
            String value() default "default";
        }
    "#;
    let unit = parse(source).expect("declaration and parameter annotations should parse");

    let TypeDeclaration::Class(service) = &unit.types[0] else {
        panic!("expected class");
    };
    let field = service
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();
    assert_eq!(field.annotations[0].name, "FieldTag");
    assert!(
        field.annotations[0]
            .span
            .as_str(&unit.source.text)
            .contains("@FieldTag")
    );

    let method = service
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    assert_eq!(method.annotations[0].name, "MethodTag");
    assert!(method.return_type.contains("@Nullable"));
    assert_eq!(method.return_ty.annotations[0].name, "Nullable");
    let hugtak_lang::java::TypeArgument::Type(parameter_type) =
        &method.parameters[0].ty.arguments[0]
    else {
        panic!("expected concrete generic parameter type");
    };
    assert_eq!(parameter_type.annotations[0].name, "TypeUse");
    assert_eq!(
        method.parameters[0]
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["Named", "NonNull"]
    );
    assert_eq!(method.parameters[0].annotations[0].values[0].name, None);
    assert_eq!(
        method.parameters[0].annotations[0]
            .span
            .as_str(&unit.source.text),
        r#"@Named("id")"#
    );

    let constructor = service
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Constructor(constructor) if constructor.name == "Service" => {
                Some(constructor)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(constructor.annotations[0].name, "ConstructorTag");
    assert_eq!(constructor.parameters[0].annotations[0].name, "Config");

    let nested = service
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::NestedType(ty) if ty.name() == "Nested" => Some(ty),
            _ => None,
        })
        .unwrap();
    let TypeDeclaration::Class(nested) = nested.as_ref() else {
        panic!("expected nested class");
    };
    assert_eq!(nested.annotations[0].name, "NestedTag");

    let TypeDeclaration::Interface(contract) = &unit.types[1] else {
        panic!("expected interface");
    };
    let hugtak_lang::java::InterfaceMember::Method(api_method) = &contract.members[0] else {
        panic!("expected interface method");
    };
    assert_eq!(api_method.annotations[0].name, "ApiTag");
    assert_eq!(api_method.parameters[0].annotations[0].name, "RequestTag");

    let TypeDeclaration::Record(item) = &unit.types[2] else {
        panic!("expected record");
    };
    assert_eq!(item.components[0].annotations[0].name, "ComponentTag");
    let hugtak_lang::java::ClassMember::Constructor(compact) = &item.members[0] else {
        panic!("expected compact constructor");
    };
    assert_eq!(compact.annotations[0].name, "CompactTag");

    let TypeDeclaration::Annotation(tags) = &unit.types[3] else {
        panic!("expected annotation interface");
    };
    assert_eq!(tags.members[0].annotations[0].name, "MemberTag");
}

#[test]
fn preserves_multiple_annotations_and_modifier_combinations() {
    let source = r#"
        @TypeA @TypeB public final class Annotated {
            @FieldA @FieldB private @FieldTypeA @FieldTypeB String @DimensionA [] value;

            @MethodA @MethodB public @ReturnA @ReturnB String read(
                @ParameterA @ParameterB String input
            ) { return input; }
        }
    "#;
    let unit = parse(source).expect("multiple annotations and modifiers should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    assert_eq!(
        class
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["TypeA", "TypeB"]
    );
    assert_eq!(class.visibility, hugtak_lang::java::Visibility::Public);
    assert!(
        class
            .modifiers
            .contains(&hugtak_lang::java::Modifier::Final)
    );

    let field = class
        .members
        .iter()
        .find_map(|m| {
            if let ClassMember::Field(v) = m {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        field
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["FieldA", "FieldB"]
    );
    assert_eq!(
        field
            .ty
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["FieldTypeA", "FieldTypeB"]
    );
    assert_eq!(field.ty.array_annotations[0][0].name, "DimensionA");

    let method = class
        .members
        .iter()
        .find_map(|m| {
            if let ClassMember::Method(v) = m {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        method
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["MethodA", "MethodB"]
    );
    assert_eq!(
        method
            .return_ty
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["ReturnA", "ReturnB"]
    );
    assert_eq!(
        method.parameters[0]
            .annotations
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["ParameterA", "ParameterB"]
    );
    assert_eq!(
        method.parameters[0].annotations[0]
            .span
            .as_str(&unit.source.text),
        "@ParameterA"
    );
    assert_eq!(
        method.parameters[0].annotations[1]
            .span
            .as_str(&unit.source.text),
        "@ParameterB"
    );
}

#[test]
fn parses_annotations_on_each_array_dimension() {
    let source = "class Arrays { String @First [] @Second [] values; }";
    let unit = parse(source).expect("annotated array dimensions should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let field = class
        .members
        .iter()
        .find_map(|m| {
            if let ClassMember::Field(v) = m {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(field.ty.array_dimensions, 2);
    assert_eq!(field.ty.array_annotations.len(), 2);
    assert_eq!(field.ty.array_annotations[0][0].name, "First");
    assert_eq!(field.ty.array_annotations[1][0].name, "Second");
}

#[test]
fn preserves_annotations_on_nested_generic_and_wildcard_types() {
    let source = "class Types { java.util.Map<@Key String, ? extends @Bound Number> values; }";
    let unit = parse(source).expect("annotated generic arguments should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let field = class
        .members
        .iter()
        .find_map(|m| {
            if let ClassMember::Field(v) = m {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    let TypeArgument::Type(key) = &field.ty.arguments[0] else {
        panic!("expected concrete type argument");
    };
    assert_eq!(key.annotations[0].name, "Key");
    let TypeArgument::Wildcard {
        upper_bound: Some(bound),
        ..
    } = &field.ty.arguments[1]
    else {
        panic!("expected bounded wildcard");
    };
    assert_eq!(bound.annotations[0].name, "Bound");
}

#[test]
fn rejects_malformed_annotation_arguments_and_array_annotations() {
    for source in [
        "@Tag(value =) class Broken {}",
        "@Tag({1,, 2}) class Broken {}",
        "@Tag(value = @Nested(}) class Broken {}",
        "class Broken { String @ArrayTag [ value; }",
        "class Broken { @FieldTag(value = ) int value; }",
    ] {
        assert!(parse(source).is_err(), "unexpectedly accepted: {source}");
    }
}

#[test]
fn annotation_and_type_spans_match_exact_source_slices() {
    let source = "class Spans { @FieldTag(\"x\") private @TypeTag String @ArrayTag [] value; }";
    let unit = parse(source).expect("annotated field should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let field = class
        .members
        .iter()
        .find_map(|m| {
            if let ClassMember::Field(v) = m {
                Some(v)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        field.annotations[0].span.as_str(&unit.source.text),
        "@FieldTag(\"x\")"
    );
    assert_eq!(
        field.ty.span.as_str(&unit.source.text),
        "@TypeTag String @ArrayTag []"
    );
    assert_eq!(
        field.ty.annotations[0].span.as_str(&unit.source.text),
        "@TypeTag"
    );
    assert_eq!(
        field.ty.array_annotations[0][0]
            .span
            .as_str(&unit.source.text),
        "@ArrayTag"
    );
}

#[test]
fn parses_generic_methods_and_constructor_type_parameters_and_throws() {
    use hugtak_lang::java::InterfaceMember;

    let source = r#"
        class Box<T> {
            public <@MethodParam M extends Number & Comparable<M>> M convert(M value)
                throws java.io.IOException, java.lang.ReflectiveOperationException {
                return value;
            }

            public <C extends CharSequence & Comparable<C>> Box(C value)
                throws java.io.IOException {}
        }

        interface Converter {
            <R extends Number & Comparable<R>> R convert(R value)
                throws java.io.IOException;
        }
    "#;
    let unit = parse(source).expect("generic methods and constructors should parse");

    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let method = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Method(method) if method.name == "convert" => Some(method),
            _ => None,
        })
        .expect("generic method should be present");
    assert_eq!(method.type_parameters.len(), 1);
    assert_eq!(method.type_parameters[0].name, "M");
    assert_eq!(method.type_parameters[0].bounds.len(), 2);
    assert_eq!(method.type_parameters[0].annotations[0].name, "MethodParam");
    assert_eq!(
        method
            .throws
            .iter()
            .map(|ty| ty.name.as_str())
            .collect::<Vec<_>>(),
        [
            "java.io.IOException",
            "java.lang.ReflectiveOperationException"
        ]
    );

    let constructor = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Constructor(value) => Some(value),
            _ => None,
        })
        .expect("generic constructor should be present");
    assert_eq!(constructor.type_parameters.len(), 1);
    assert_eq!(constructor.type_parameters[0].name, "C");
    assert_eq!(constructor.type_parameters[0].bounds.len(), 2);
    assert_eq!(constructor.throws.len(), 1);
    assert_eq!(constructor.throws[0].name, "java.io.IOException");

    let TypeDeclaration::Interface(contract) = &unit.types[1] else {
        panic!("expected interface");
    };
    let InterfaceMember::Method(interface_method) = &contract.members[0] else {
        panic!("expected interface method");
    };
    assert_eq!(interface_method.type_parameters.len(), 1);
    assert_eq!(interface_method.type_parameters[0].name, "R");
    assert_eq!(interface_method.type_parameters[0].bounds.len(), 2);
    assert_eq!(interface_method.throws[0].name, "java.io.IOException");
}

#[test]
fn preserves_generic_declaration_spans_and_rejects_malformed_generics() {
    let source = r#"
        class Generic {
            <T extends Number & Comparable<T>> T convert(T value) throws java.io.IOException;
            <C extends CharSequence> Generic(C value) throws java.io.IOException {}
        }
    "#;
    let unit = parse(source).expect("generic declarations should parse");
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let method = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        method.type_parameters[0].span.as_str(&unit.source.text),
        "T extends Number & Comparable<T>"
    );
    assert_eq!(
        method.throws[0].span.as_str(&unit.source.text),
        "java.io.IOException"
    );

    let constructor = class
        .members
        .iter()
        .find_map(|member| match member {
            ClassMember::Constructor(value) => Some(value),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        constructor.type_parameters[0]
            .span
            .as_str(&unit.source.text),
        "C extends CharSequence"
    );
    assert_eq!(
        constructor.throws[0].span.as_str(&unit.source.text),
        "java.io.IOException"
    );

    for invalid in [
        "class Broken { <T extends> T value(T input); }",
        "class Broken { <T extends Number &> T value(T input); }",
        "class Broken { <T> Broken(T value) throws {} }",
    ] {
        assert!(parse(invalid).is_err(), "unexpectedly accepted: {invalid}");
    }
}

#[test]
fn preserves_annotations_on_package_and_module_declarations() {
    let package_source = r#"
        @PackageTag("api")
        package com.example.api;

        import java.util.List;
        class Service {}
    "#;
    let package_unit = parse(package_source).expect("annotated package declarations should parse");
    let package = package_unit
        .package
        .as_ref()
        .expect("package should be present");
    assert_eq!(package.name, "com.example.api");
    assert_eq!(package.annotations.len(), 1);
    assert_eq!(package.annotations[0].name, "PackageTag");
    assert_eq!(
        package.annotations[0]
            .span
            .as_str(&package_unit.source.text),
        r#"@PackageTag("api")"#
    );
    assert_eq!(
        package.span.as_str(&package_unit.source.text),
        "@PackageTag(\"api\")\n        package com.example.api;"
    );
    assert_eq!(package_unit.imports.len(), 1);
    assert_eq!(package_unit.types.len(), 1);

    let module_source = r#"
        @ModuleTag(value = "core", nested = @Nested)
        open module com.example.core {
            requires transitive java.sql;
        }
    "#;
    let module_unit = parse(module_source).expect("annotated module declarations should parse");
    let module = module_unit
        .module
        .as_ref()
        .expect("module should be present");
    assert_eq!(module.name, "com.example.core");
    assert!(module.is_open);
    assert_eq!(module.annotations.len(), 1);
    assert_eq!(module.annotations[0].name, "ModuleTag");
    assert_eq!(
        module.annotations[0].span.as_str(&module_unit.source.text),
        r#"@ModuleTag(value = "core", nested = @Nested)"#
    );
    assert_eq!(
        module.span.as_str(&module_unit.source.text),
        module_source.trim()
    );
    assert_eq!(module.directives.len(), 1);
}

#[test]
fn accepts_type_annotations_after_package_declarations_and_rejects_misplacements() {
    let unit = parse("package com.example; @PackageTag class Service {}")
        .expect("type annotations after a package declaration are valid");
    let class = match &unit.types[0] {
        TypeDeclaration::Class(class) => class,
        other => panic!("expected class declaration, got {other:?}"),
    };
    assert_eq!(class.annotations.len(), 1);
    assert_eq!(class.annotations[0].name, "PackageTag");

    assert!(parse("@ModuleTag package com.example; module com.example {}").is_err());
}

#[test]
fn annotation_text_does_not_change_module_open_modifier() {
    let source = r#"@Description("open module") module com.example.closed {}"#;
    let unit = parse(source).expect("annotated regular module should parse");
    let module = unit.module.expect("module should be present");
    assert!(!module.is_open);
    assert_eq!(module.annotations[0].name, "Description");
}
