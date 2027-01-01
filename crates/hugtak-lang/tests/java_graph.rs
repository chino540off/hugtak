#![cfg(feature = "java")]

use std::sync::Arc;

use hugtak_core::{Graph, NodeRef, RelationRef};
use hugtak_lang::graph::build;
use hugtak_lang::java::parse;
use hugtak_lang::model::{Attribute, Class, Encapsulate, Function, Global, Namespace};

fn build_source(source: &str, graph: &Graph) -> NodeRef {
    let unit = parse(source).expect("source parses");
    build(&unit, graph).expect("graph builds")
}

fn node_label(node: &NodeRef) -> String {
    let any = node.as_any();
    if any.is::<Global>() {
        "Global".to_owned()
    } else if let Some(namespace) = any.downcast_ref::<Namespace>() {
        format!("Namespace({})", namespace.id)
    } else if let Some(class) = any.downcast_ref::<Class>() {
        format!("Class({})", class.id)
    } else {
        panic!("unexpected node type in a language graph");
    }
}

/// Renders the containment tree as indented lines, following `Encapsulate`
/// targets and listing attributes and functions with their type names.
fn render(node: &NodeRef) -> Vec<String> {
    let mut lines = vec![node_label(node)];
    render_relations(node, 1, &mut lines);
    lines
}

fn render_relations(node: &NodeRef, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    let relations = node.relations().read().unwrap().clone();
    for relation in relations {
        let RelationRef::Structure(structure) = relation else {
            panic!("the Java graph builder creates no behaviors");
        };
        let any = structure.as_any();
        if any.is::<Encapsulate>() {
            let target = structure.other().read().unwrap().clone();
            lines.push(format!("{indent}Encapsulate -> {}", node_label(&target)));
            render_relations(&target, depth + 1, lines);
        } else if let Some(attribute) = any.downcast_ref::<Attribute>() {
            lines.push(format!(
                "{indent}Attribute({}): {}",
                attribute.id, attribute.type_name
            ));
        } else if let Some(function) = any.downcast_ref::<Function>() {
            lines.push(format!(
                "{indent}Function({}): {}",
                function.id, function.type_name
            ));
        } else {
            panic!("unexpected structure type in a language graph");
        }
    }
}

#[test]
fn builds_the_readme_example() {
    let graph = Graph::new();
    let root = build_source(
        r#"
        package com.example;

        class UserService {
            private UserRepository repository;

            public User findUser(String id) {
                return repository.findById(id);
            }
        }
        "#,
        &graph,
    );

    assert_eq!(
        render(&root),
        [
            "Global",
            "  Encapsulate -> Namespace(com)",
            "    Encapsulate -> Namespace(example)",
            "      Encapsulate -> Class(UserService)",
            "        Attribute(repository): UserRepository",
            "        Function(findUser): User",
        ]
    );
}

#[test]
fn places_types_without_a_package_directly_under_global() {
    let graph = Graph::new();
    let root = build_source("class First {} class Second {}", &graph);

    assert_eq!(
        render(&root),
        [
            "Global",
            "  Encapsulate -> Class(First)",
            "  Encapsulate -> Class(Second)",
        ]
    );
}

#[test]
fn covers_every_kind_of_type_declaration() {
    let graph = Graph::new();
    let root = build_source(
        r#"
        package shapes;

        class Outer {
            int count, total;
            Outer() {}
            static { }
            { }
            class Inner { void run() {} }
        }
        interface Shape { int SIDES = 0; double area(); }
        enum Color { RED, GREEN; int code; }
        record Point(int x, int y) { int sum() { return x + y; } }
        @interface Marker { String value(); }
        "#,
        &graph,
    );

    assert_eq!(
        render(&root),
        [
            "Global",
            "  Encapsulate -> Namespace(shapes)",
            "    Encapsulate -> Class(Outer)",
            "      Attribute(count): int",
            "      Attribute(total): int",
            "      Encapsulate -> Class(Inner)",
            "        Function(run): void",
            "    Encapsulate -> Class(Shape)",
            "      Attribute(SIDES): int",
            "      Function(area): double",
            "    Encapsulate -> Class(Color)",
            "      Attribute(code): int",
            "    Encapsulate -> Class(Point)",
            "      Attribute(x): int",
            "      Attribute(y): int",
            "      Function(sum): int",
            "    Encapsulate -> Class(Marker)",
            "      Function(value): String",
        ]
    );
}

#[test]
fn unresolved_members_target_undefined_and_are_registered_as_its_clients() {
    let graph = Graph::new();
    let source = "class Holder { Value value; Value get() { return value; } }";
    let root = build_source(source, &graph);

    let encapsulate = match &root.relations().read().unwrap()[0] {
        RelationRef::Structure(structure) => structure.clone(),
        RelationRef::Behavior(_) => panic!("expected an Encapsulate structure"),
    };
    let class = encapsulate.other().read().unwrap().clone();
    let members = class.relations().read().unwrap().clone();
    assert_eq!(members.len(), 2);

    let undefined = graph.context().undefined();
    let undefined_clients: Vec<_> = undefined
        .clients()
        .read()
        .unwrap()
        .iter()
        .filter_map(|client| client.upgrade())
        .collect();

    for member in members {
        let RelationRef::Structure(member) = member else {
            panic!("expected member structures");
        };
        let target = member.other().read().unwrap().clone();
        assert!(graph.context().is_undefined(target.as_ref()));
        assert!(
            undefined_clients
                .iter()
                .any(|client| Arc::ptr_eq(client, &member))
        );
        assert!(member.parent().read().unwrap().is_some());
    }
}

#[test]
fn encapsulate_targets_keep_their_reverse_client_link() {
    let graph = Graph::new();
    let root = build_source("package demo; class Item {}", &graph);

    let namespace_link = match &root.relations().read().unwrap()[0] {
        RelationRef::Structure(structure) => structure.clone(),
        RelationRef::Behavior(_) => panic!("expected an Encapsulate structure"),
    };
    let namespace = namespace_link.other().read().unwrap().clone();

    let clients = namespace.clients().read().unwrap();
    assert_eq!(clients.len(), 1);
    assert!(Arc::ptr_eq(&clients[0].upgrade().unwrap(), &namespace_link));
}

#[test]
fn the_graph_owns_the_declaration_graph_and_frees_it_on_drop() {
    let graph = Graph::new();
    let root = build_source("package demo; class Item { Item next; }", &graph);
    assert_eq!(graph.len(), 1);

    let weak_root = std::sync::Arc::downgrade(&root);
    let namespace = match &root.relations().read().unwrap()[0] {
        RelationRef::Structure(structure) => structure.other().read().unwrap().clone(),
        RelationRef::Behavior(_) => panic!("expected an Encapsulate structure"),
    };
    let weak_namespace = std::sync::Arc::downgrade(&namespace);
    drop((root, namespace));

    // The caller dropped its handles: the graph keeps everything alive.
    assert!(weak_root.upgrade().is_some());
    assert!(weak_namespace.upgrade().is_some());

    drop(graph);

    assert!(weak_root.upgrade().is_none());
    assert!(weak_namespace.upgrade().is_none());
}
