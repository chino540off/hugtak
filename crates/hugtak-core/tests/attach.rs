//! Tests for the `Parent::attach` and `Relation::detach` methods.

mod common;

use std::sync::Arc;

use hugtak_core::{Context, GraphError, Parent, ParentRef, Relation, RelationRef};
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

#[rstest]
fn detach_removes_a_relation_from_any_kind_of_parent(context: Context) {
    let (_node, node) = make_node("node");
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);
    let (_nested, nested) = make_structure("nested", &context);

    node.attach(&structure).unwrap();
    node.attach(&behavior).unwrap();
    behavior.attach(&nested).unwrap();

    nested.detach().unwrap();
    assert!(behavior.children().read().unwrap().is_empty());
    assert!(nested.parent().read().unwrap().is_none());

    structure.detach().unwrap();
    behavior.detach().unwrap();
    assert!(node.relations().read().unwrap().is_empty());
    assert!(structure.parent().read().unwrap().is_none());
    assert!(behavior.parent().read().unwrap().is_none());
}

#[rstest]
fn detached_relation_can_be_attached_again(context: Context) {
    let (_first, first) = make_node("first");
    let (_second, second) = make_node("second");
    let (_structure, structure) = make_structure("structure", &context);

    first.attach(&structure).unwrap();
    structure.detach().unwrap();
    second.attach(&structure).unwrap();

    assert!(first.relations().read().unwrap().is_empty());
    assert_eq!(second.relations().read().unwrap().len(), 1);
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::node(&second)
    ));
}

#[rstest]
fn detach_accepts_an_untyped_relation_reference(context: Context) {
    let (_node, node) = make_node("node");
    let (_behavior, behavior) = make_behavior("behavior", &context);
    node.attach(&behavior).unwrap();

    RelationRef::Behavior(behavior.clone()).detach().unwrap();

    assert!(node.relations().read().unwrap().is_empty());
}

#[rstest]
fn detach_rejects_a_relation_without_parent(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    assert_eq!(structure.detach(), Err(GraphError::NotAttached));
}

#[rstest]
fn detach_clears_the_link_to_a_dropped_parent(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    {
        let (_node, node) = make_node("short-lived");
        node.attach(&structure).unwrap();
    }
    assert!(structure.parent().read().unwrap().is_some());

    structure.detach().unwrap();

    assert!(structure.parent().read().unwrap().is_none());
    assert_eq!(structure.detach(), Err(GraphError::NotAttached));
}

#[rstest]
fn relation_with_a_dropped_parent_can_be_attached_again(context: Context) {
    let (_behavior, behavior) = make_behavior("behavior", &context);
    {
        let (_parent, parent) = make_structure("short-lived", &context);
        parent.attach(&behavior).unwrap();
    }
    let (_node, node) = make_node("new parent");

    node.attach(&behavior).unwrap();

    assert_eq!(node.relations().read().unwrap().len(), 1);
    assert!(parent_is(
        &behavior.parent().read().unwrap(),
        &ParentRef::node(&node)
    ));
}

#[rstest]
fn relation_with_a_dropped_parent_can_be_reparented(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    {
        let (_node, node) = make_node("short-lived");
        node.attach(&structure).unwrap();
    }
    let (_node, node) = make_node("new parent");

    hugtak_core::reparent_relation(
        ParentRef::node(&node),
        RelationRef::Structure(structure.clone()),
    )
    .unwrap();

    assert_eq!(node.relations().read().unwrap().len(), 1);
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::node(&node)
    ));
}

#[rstest]
fn the_unbound_sentinel_cannot_be_detached(context: Context) {
    let unbound = context.unbound();
    assert_eq!(unbound.detach(), Err(GraphError::ParentDropped));
    assert!(unbound.parent().read().unwrap().is_some());

    let (_node, node) = make_node("node");
    assert_eq!(node.attach(&unbound), Err(GraphError::AlreadyAttached));
}

#[rstest]
fn rejects_attaching_a_relation_to_itself(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    assert_eq!(structure.attach(&structure), Err(GraphError::Cycle));
    assert!(structure.parent().read().unwrap().is_none());
    assert!(structure.children().read().unwrap().is_empty());
}

#[rstest]
fn rejects_attaching_a_relation_under_its_own_descendant(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);
    let (_nested, nested) = make_structure("nested", &context);
    structure.attach(&behavior).unwrap();
    behavior.attach(&nested).unwrap();

    assert_eq!(nested.attach(&structure), Err(GraphError::Cycle));
    assert!(structure.parent().read().unwrap().is_none());
    assert!(nested.children().read().unwrap().is_empty());
}

#[rstest]
fn allows_a_cycle_closed_through_an_other_target(context: Context) {
    // `edge` owns `target` through `other`, and `target` owns `holder`:
    // target -> holder -> edge -> target is a cycle through `other`, not a
    // containment loop, so it is allowed.
    let (_target, target) = make_node("target");
    let (_holder, holder) = make_structure("holder", &context);
    target.attach(&holder).unwrap();
    let (_edge, edge) = make_structure("edge", &context);
    hugtak_core::set_structure_other(&edge, &target).unwrap();

    holder.attach(&edge).unwrap();

    assert!(parent_is(
        &edge.parent().read().unwrap(),
        &ParentRef::structure(&holder)
    ));
    target.release();
}

/// `class MyType { MyType create() { var ret = new MyType(); return ret; } }`
#[rstest]
fn models_a_method_returning_its_own_class(context: Context) {
    let (_class, class) = make_node("MyType");
    let (_create, create) = make_structure("create", &context);
    let (_ret, ret) = make_structure("ret", &context);
    let (_reference, reference) = make_behavior("return ret", &context);
    hugtak_core::set_structure_other(&create, &class).unwrap();
    hugtak_core::set_structure_other(&ret, &class).unwrap();
    hugtak_core::set_behavior_other(&reference, &ret).unwrap();

    class.attach(&create).unwrap();
    create.attach(&ret).unwrap();
    create.attach(&reference).unwrap();

    assert_eq!(class.relations().read().unwrap().len(), 1);
    assert_eq!(create.children().read().unwrap().len(), 2);
    assert_eq!(class.clients().read().unwrap().len(), 2);
    class.release();
}

#[rstest]
fn shared_targets_are_not_cycles(context: Context) {
    let (_shared, shared) = make_node("shared");
    let (_scope, scope) = make_node("scope");
    let (_first, first) = make_structure("first", &context);
    let (_second, second) = make_structure("second", &context);
    hugtak_core::set_structure_other(&first, &shared).unwrap();
    hugtak_core::set_structure_other(&second, &shared).unwrap();

    scope.attach(&first).unwrap();
    first.attach(&second).unwrap();

    assert_eq!(first.children().read().unwrap().len(), 1);
}

#[rstest]
fn reparent_into_a_descendant_is_rejected_and_keeps_the_old_parent(context: Context) {
    let (_node, node) = make_node("node");
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);
    node.attach(&structure).unwrap();
    structure.attach(&behavior).unwrap();

    assert_eq!(
        hugtak_core::reparent_relation(
            ParentRef::behavior(&behavior),
            RelationRef::Structure(structure.clone()),
        ),
        Err(GraphError::Cycle)
    );
    assert_eq!(node.relations().read().unwrap().len(), 1);
    assert!(parent_is(
        &structure.parent().read().unwrap(),
        &ParentRef::node(&node)
    ));
    assert!(behavior.children().read().unwrap().is_empty());
}
