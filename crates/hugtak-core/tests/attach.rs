//! Tests for the `Parent::attach` method.

mod common;

use std::sync::Arc;

use hugtak_core::{Context, GraphError, Parent, ParentRef, RelationRef};
use rstest::rstest;

use common::{context, make_behavior, make_node, make_structure};

fn parent_is(relation_parent: &Option<ParentRef>, expected: &ParentRef) -> bool {
    match (relation_parent, expected) {
        (Some(ParentRef::Node(a)), ParentRef::Node(b)) => a.ptr_eq(b),
        (Some(ParentRef::Structure(a)), ParentRef::Structure(b)) => a.ptr_eq(b),
        (Some(ParentRef::Behavior(a)), ParentRef::Behavior(b)) => a.ptr_eq(b),
        _ => false,
    }
}

#[rstest]
fn attaches_structures_and_behaviors_under_nodes(context: Context) {
    let (_node, node) = make_node("node");
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);

    node.attach(&structure).unwrap();
    node.attach(&behavior).unwrap();

    let relations = node.relations().read().unwrap();
    assert_eq!(relations.len(), 2);
    assert!(matches!(&relations[0], RelationRef::Structure(s) if Arc::ptr_eq(s, &structure)));
    assert!(matches!(&relations[1], RelationRef::Behavior(b) if Arc::ptr_eq(b, &behavior)));
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::node(&node)
    ));
    assert!(parent_is(
        &behavior.parent().read().unwrap(),
        &ParentRef::node(&node)
    ));
}

#[rstest]
fn attaches_relations_under_structures(context: Context) {
    let (_parent, parent) = make_structure("parent", &context);
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);

    parent.attach(&structure).unwrap();
    parent.attach(&behavior).unwrap();

    assert_eq!(parent.children().read().unwrap().len(), 2);
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::structure(&parent)
    ));
    assert!(parent_is(
        &behavior.parent().read().unwrap(),
        &ParentRef::structure(&parent)
    ));
}

#[rstest]
fn attaches_relations_under_behaviors(context: Context) {
    let (_parent, parent) = make_behavior("parent", &context);
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);

    parent.attach(&structure).unwrap();
    parent.attach(&behavior).unwrap();

    assert_eq!(parent.children().read().unwrap().len(), 2);
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::behavior(&parent)
    ));
    assert!(parent_is(
        &behavior.parent().read().unwrap(),
        &ParentRef::behavior(&parent)
    ));
}

#[rstest]
fn accepts_untyped_parent_and_relation_references(context: Context) {
    let (_node, node) = make_node("node");
    let (_structure, structure) = make_structure("structure", &context);

    let parent = ParentRef::node(&node);
    let relation = RelationRef::Structure(structure.clone());
    parent.attach(&relation).unwrap();

    assert_eq!(node.relations().read().unwrap().len(), 1);
    assert!(parent_is(&structure.parent().read().unwrap(), &parent));
}

#[rstest]
fn rejects_a_relation_that_already_has_a_parent(context: Context) {
    let (_first, first) = make_node("first");
    let (_second, second) = make_node("second");
    let (_structure, structure) = make_structure("structure", &context);

    first.attach(&structure).unwrap();

    assert_eq!(second.attach(&structure), Err(GraphError::AlreadyAttached));
    assert!(second.relations().read().unwrap().is_empty());
    assert_eq!(first.relations().read().unwrap().len(), 1);
}
