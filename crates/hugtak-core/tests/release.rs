//! Tests for `Parent::release`, which breaks the reference cycles that
//! strong parent-to-child and `other` links can form.

mod common;

use std::sync::Arc;

use hugtak_core::{
    BehaviorRef, Context, Parent, ParentRef, Relation, StructureRef, set_structure_other,
};
use rstest::rstest;

use common::{MyType, context, make_behavior, make_node, make_structure};

#[rstest]
fn release_frees_a_graph_with_cycles_through_other(context: Context) {
    let my_type = MyType::build(&context);
    let weak = my_type.downgrade();
    let class = my_type.into_class();

    class.release();
    drop(class);

    assert!(weak.all_freed());
}

#[rstest]
fn without_release_the_cycle_survives_its_last_handle(context: Context) {
    let my_type = MyType::build(&context);
    let weak = my_type.downgrade();

    drop(my_type);
    let class = weak
        .class
        .upgrade()
        .expect("the cycle keeps the class alive");

    // A leaked cycle can still be released from any handle into it.
    class.release();
    drop(class);
    assert!(weak.all_freed());
}

#[rstest]
fn release_detaches_relations_the_caller_still_holds(context: Context) {
    let (_root, root) = make_node("root");
    let (_target, target) = make_node("target");
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);
    set_structure_other(&structure, &target).unwrap();
    root.attach(&structure).unwrap();
    structure.attach(&behavior).unwrap();

    root.release();

    assert!(root.relations().read().unwrap().is_empty());
    assert!(structure.children().read().unwrap().is_empty());
    assert!(structure.parent().read().unwrap().is_none());
    assert!(behavior.parent().read().unwrap().is_none());
    // `other` targets and reverse client links are untouched.
    let actual = structure.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&actual, &target));
    assert_eq!(target.clients().read().unwrap().len(), 1);

    // Released relations are ordinary detached relations.
    let (_other_root, other_root) = make_node("other root");
    other_root.attach(&structure).unwrap();
    assert_eq!(other_root.relations().read().unwrap().len(), 1);
}

#[rstest]
fn releasing_a_relation_only_releases_what_is_below_it(context: Context) {
    let (_root, root) = make_node("root");
    let (_structure, structure) = make_structure("structure", &context);
    let (_behavior, behavior) = make_behavior("behavior", &context);
    root.attach(&structure).unwrap();
    structure.attach(&behavior).unwrap();

    structure.release();

    assert_eq!(root.relations().read().unwrap().len(), 1);
    assert!(structure.parent().read().unwrap().is_some());
    assert!(structure.children().read().unwrap().is_empty());
    assert!(behavior.parent().read().unwrap().is_none());
}

#[rstest]
fn release_is_idempotent_and_accepts_untyped_parents(context: Context) {
    let (_root, root) = make_node("root");
    let (_structure, structure): (_, StructureRef) = make_structure("structure", &context);
    root.attach(&structure).unwrap();

    ParentRef::node(&root).release();
    root.release();

    assert!(root.relations().read().unwrap().is_empty());
    assert_eq!(
        structure.detach(),
        Err(hugtak_core::GraphError::NotAttached)
    );
}

#[rstest]
fn releasing_a_dropped_parent_does_nothing(context: Context) {
    let (_structure, structure) = make_structure("structure", &context);
    let parent = {
        let (_node, node) = make_node("short-lived");
        node.attach(&structure).unwrap();
        ParentRef::node(&node)
    };

    parent.release();

    // The stale link is still there; detach clears it.
    assert!(structure.parent().read().unwrap().is_some());
    structure.detach().unwrap();
}

#[rstest]
fn releasing_placeholders_is_harmless(context: Context) {
    context.undefined().release();
    context.unbound().release();
    let behavior: BehaviorRef = make_behavior("behavior", &context).1;

    assert!(context.is_unbound(behavior.other().read().unwrap().as_ref()));
    assert!(context.unbound().parent().read().unwrap().is_some());
}
