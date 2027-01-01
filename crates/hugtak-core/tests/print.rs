//! Tests for `Graph` roots, `contain` and `print_graph`.

use std::sync::Arc;

use hugtak_core::{
    BehaviorRef, Graph, NodeRef, Parent, StructureRef, behavior, contain, node, print_graph,
    set_behavior_other, structure,
};

#[node(label = "Package({name})")]
struct Package {
    name: String,
}

#[node(label = "Type({name})")]
struct Type {
    name: String,
}

#[structure(contains)]
struct Member;

#[structure(label = "Field({name})")]
struct Field {
    name: String,
}

#[behavior(label = "Call({name})")]
struct Call {
    name: String,
}

fn package(parent: &NodeRef, name: &str) -> NodeRef {
    contain(
        parent,
        Package::new(name.to_owned()),
        Member::new_with_other,
    )
    .unwrap()
}

fn type_in(parent: &NodeRef, name: &str) -> NodeRef {
    contain(parent, Type::new(name.to_owned()), Member::new_with_other).unwrap()
}

#[test]
fn a_new_graph_has_a_root() {
    let graph = Graph::new();
    assert_eq!(graph.root().label(), "Root");
    assert_eq!(graph.print(), "Root\n");
    assert!(graph.is_empty());
}

#[test]
fn a_graph_can_have_its_own_root() {
    let graph = Graph::with_root(Package::new("app".to_owned()));
    assert_eq!(graph.print(), "Package(app)\n");
}

#[test]
fn contain_merges_nodes_of_the_same_type_and_label() {
    let graph = Graph::new();
    let first = package(graph.root(), "com");
    let second = package(graph.root(), "com");
    let other = package(graph.root(), "org");

    assert!(Arc::ptr_eq(&first, &second));
    assert!(!Arc::ptr_eq(&first, &other));
    assert_eq!(graph.root().relations().read().unwrap().len(), 2);
}

#[test]
fn contain_keeps_nodes_of_different_types_apart() {
    let graph = Graph::new();
    let namespace = package(graph.root(), "com");
    let class = type_in(graph.root(), "com");

    assert!(!Arc::ptr_eq(&namespace, &class));
    assert_eq!(graph.root().relations().read().unwrap().len(), 2);
}

#[test]
fn print_follows_containing_structures_and_shows_targets() {
    let graph = Graph::new();
    let com = package(graph.root(), "com");
    let example = package(&com, "example");
    let service = type_in(&example, "Service");
    let repository = type_in(&example, "Repository");
    let _ = package(&com, "other");

    let field: StructureRef = Field::new_with_other(&repository, "repository".to_owned()).unwrap();
    service.attach(&field).unwrap();
    let call: BehaviorRef = Call::new(graph.context(), "find".to_owned()).unwrap();
    set_behavior_other(&call, &field).unwrap();
    service.attach(&call).unwrap();

    assert_eq!(
        graph.print(),
        "\
Root
└── Member → Package(com)
    ├── Member → Package(example)
    │   ├── Member → Type(Service)
    │   │   ├── Field(repository) → Type(Repository)
    │   │   └── Call(find) → Field(repository)
    │   └── Member → Type(Repository)
    └── Member → Package(other)
"
    );
}

#[test]
fn print_marks_containment_cycles() {
    let graph = Graph::new();
    let outer = package(graph.root(), "outer");
    let inner = package(&outer, "inner");
    // Contain `outer` again under `inner`, through a containing structure.
    let back: StructureRef = Member::new_with_other(&outer).unwrap();
    inner.attach(&back).unwrap();

    assert_eq!(
        print_graph(graph.root()),
        "\
Root
└── Member → Package(outer)
    └── Member → Package(inner)
        └── Member → Package(outer) (cycle)
"
    );
}

#[test]
fn dropping_the_graph_frees_everything_under_the_root() {
    let graph = Graph::new();
    let com = package(graph.root(), "com");
    let weak = Arc::downgrade(&com);
    drop(com);
    assert!(weak.upgrade().is_some());

    drop(graph);
    assert!(weak.upgrade().is_none());
}
