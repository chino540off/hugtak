#![cfg(feature = "java")]

use std::ops::ControlFlow;

use hugtak_lang::java::{
    Annotation, AnnotationExpression, ClassDeclaration, CompilationUnit, FieldDeclaration,
    InstanceInitializerBlock, JavaVisitor, MethodDeclaration, ReceiverParameter,
    StaticInitializerBlock, TypeDeclaration, parse, walk_compilation_unit,
};

#[derive(Default)]
struct Recorder {
    events: Vec<String>,
}

impl JavaVisitor for Recorder {
    type Break = ();

    fn visit_class(&mut self, node: &ClassDeclaration) -> ControlFlow<Self::Break> {
        self.events.push(format!("class:{}", node.name));
        hugtak_lang::java::walk_class(self, node)
    }

    fn visit_field(&mut self, node: &FieldDeclaration) -> ControlFlow<Self::Break> {
        self.events.push(format!("field:{}", node.name));
        hugtak_lang::java::walk_field(self, node)
    }

    fn visit_method(&mut self, node: &MethodDeclaration) -> ControlFlow<Self::Break> {
        self.events.push(format!("method:{}", node.name));
        hugtak_lang::java::walk_method(self, node)
    }

    fn visit_static_initializer_block(
        &mut self,
        node: &StaticInitializerBlock,
    ) -> ControlFlow<Self::Break> {
        self.events.push("static-init".to_owned());
        hugtak_lang::java::walk_static_initializer_block(self, node)
    }

    fn visit_instance_initializer_block(
        &mut self,
        node: &InstanceInitializerBlock,
    ) -> ControlFlow<Self::Break> {
        self.events.push("instance-init".to_owned());
        hugtak_lang::java::walk_instance_initializer_block(self, node)
    }

    fn visit_receiver_parameter(&mut self, node: &ReceiverParameter) -> ControlFlow<Self::Break> {
        self.events.push(format!("receiver:{}", node.ty.name));
        hugtak_lang::java::walk_receiver_parameter(self, node)
    }

    fn visit_annotation(&mut self, node: &Annotation) -> ControlFlow<Self::Break> {
        self.events.push(format!("annotation:{}", node.name));
        hugtak_lang::java::walk_annotation(self, node)
    }

    fn visit_annotation_expression(
        &mut self,
        node: &AnnotationExpression,
    ) -> ControlFlow<Self::Break> {
        self.events.push(format!("expression:{:?}", node.kind));
        hugtak_lang::java::walk_annotation_expression(self, node)
    }
}

#[test]
fn visits_receiver_parameters() {
    let unit = parse("class Example { void method(Example this, String value) {} }").unwrap();
    let mut recorder = Recorder::default();
    assert_eq!(
        walk_compilation_unit(&mut recorder, &unit),
        ControlFlow::Continue(())
    );

    assert!(
        recorder
            .events
            .iter()
            .any(|event| event == "receiver:Example")
    );
}

#[test]
fn visits_varargs_ellipsis_annotations() {
    let unit = parse("class Example { void method(String @Ellipsis ... values) {} }").unwrap();
    let mut recorder = Recorder::default();
    assert_eq!(
        walk_compilation_unit(&mut recorder, &unit),
        ControlFlow::Continue(())
    );

    assert!(
        recorder
            .events
            .iter()
            .any(|event| event == "annotation:Ellipsis")
    );
}

#[test]
fn visits_owned_children_in_source_order() {
    let unit = parse(
        r#"
        @UnitTag class Example {
            @FieldTag String name;
            { int initialized = 1; }
            static { int initializedAgain = 2; }
            @MethodTag String getName(@ParameterTag String prefix) { return prefix + name; }
            class Nested {}
        }
        "#,
    )
    .unwrap();

    let mut visitor = Recorder::default();
    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );
    let structural_events = visitor
        .events
        .iter()
        .filter(|event| !event.starts_with("expression:"))
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(
        structural_events,
        [
            "class:Example",
            "annotation:UnitTag",
            "field:name",
            "annotation:FieldTag",
            "instance-init",
            "static-init",
            "method:getName",
            "annotation:MethodTag",
            "annotation:ParameterTag",
            "class:Nested",
        ]
    );
}

struct StopAtField {
    visited: Vec<String>,
}

impl JavaVisitor for StopAtField {
    type Break = &'static str;

    fn visit_class(&mut self, node: &ClassDeclaration) -> ControlFlow<Self::Break> {
        self.visited.push(format!("class:{}", node.name));
        hugtak_lang::java::walk_class(self, node)
    }

    fn visit_field(&mut self, node: &FieldDeclaration) -> ControlFlow<Self::Break> {
        self.visited.push(format!("field:{}", node.name));
        ControlFlow::Break("stop")
    }

    fn visit_method(&mut self, node: &MethodDeclaration) -> ControlFlow<Self::Break> {
        self.visited.push(format!("method:{}", node.name));
        hugtak_lang::java::walk_method(self, node)
    }
}

#[test]
fn propagates_early_termination_from_nested_nodes() {
    let unit = parse("class Example { int first; void later() {} }").unwrap();
    let mut visitor = StopAtField {
        visited: Vec::new(),
    };

    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Break("stop")
    );
    assert_eq!(visitor.visited, ["class:Example", "field:first"]);
}

#[derive(Default)]
struct CountTypes(usize);

impl JavaVisitor for CountTypes {
    type Break = ();

    fn visit_type_declaration(&mut self, node: &TypeDeclaration) -> ControlFlow<Self::Break> {
        self.0 += 1;
        hugtak_lang::java::walk_type_declaration(self, node)
    }
}

#[test]
fn dispatches_all_type_declaration_variants() {
    let unit =
        parse("class A {} interface B {} enum C { X } record D(int x) {} @interface E {}").unwrap();
    let mut visitor = CountTypes::default();

    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );
    assert_eq!(visitor.0, 5);
}

#[test]
fn default_leaf_callbacks_do_not_require_overrides() {
    struct Noop;
    impl JavaVisitor for Noop {
        type Break = ();
    }

    let unit: CompilationUnit = parse("class Example { int value; }").unwrap();
    assert_eq!(
        walk_compilation_unit(&mut Noop, &unit),
        ControlFlow::Continue(())
    );
}

#[test]
fn visits_class_annotations_before_type_parameters() {
    let unit = parse("@ClassTag class Example<@ParameterTag T> {}").unwrap();
    let mut visitor = Recorder::default();

    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );
    assert_eq!(
        visitor.events,
        [
            "class:Example",
            "annotation:ClassTag",
            "annotation:ParameterTag"
        ]
    );
}

#[test]
fn traverses_structured_annotation_expression_children() {
    let unit = parse("@Config(value = LEFT + RIGHT * THIRD) class Example {}").unwrap();
    let mut visitor = Recorder::default();

    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );
    assert_eq!(
        visitor
            .events
            .iter()
            .filter(|event| event.starts_with("expression:"))
            .count(),
        5
    );
}
