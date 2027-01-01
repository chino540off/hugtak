// These tests keep covering the deprecated typed attach functions.
#![allow(deprecated)]

mod common;

use std::sync::Arc;

use hugtak_core::{
    Context, GraphError, NodeRef, ParentRef, RelationRef, attach_behavior, attach_structure,
    attach_to_behavior, attach_to_structure, detach_relation, set_behavior_other,
    set_structure_other,
};
use rstest::rstest;

use common::{TestNode, context, make_behavior, make_node, make_structure, test_node};

#[rstest]
fn attachment_works_for_each_parent_kind(test_node: (Arc<TestNode>, NodeRef), context: Context) {
    let undefined = context.undefined();
    let unbound = context.unbound();

    let (_node, node_ref) = test_node;
    let (_structure, structure_ref) = make_structure("structure", &context);
    let (_behavior, behavior_ref) = make_behavior("behavior", &context);

    let (_nested_behavior, nested_behavior_ref) = make_behavior("nested behavior", &context);
    let (_nested_structure, nested_structure_ref) = make_structure("nested structure", &context);

    attach_structure(&node_ref, &structure_ref).unwrap();
    attach_behavior(&node_ref, &behavior_ref).unwrap();
    attach_to_structure(
        &structure_ref,
        RelationRef::Behavior(nested_behavior_ref.clone()),
    )
    .unwrap();
    attach_to_behavior(
        &behavior_ref,
        RelationRef::Structure(nested_structure_ref.clone()),
    )
    .unwrap();

    assert_eq!(node_ref.relations().read().unwrap().len(), 2);
    assert_eq!(structure_ref.children().read().unwrap().len(), 1);
    assert_eq!(behavior_ref.children().read().unwrap().len(), 1);
    assert!(nested_behavior_ref.parent().read().unwrap().is_some());
    assert!(nested_structure_ref.parent().read().unwrap().is_some());

    detach_relation(&RelationRef::Behavior(nested_behavior_ref)).unwrap();
    detach_relation(&RelationRef::Structure(nested_structure_ref)).unwrap();
    detach_relation(&RelationRef::Structure(structure_ref)).unwrap();
    detach_relation(&RelationRef::Behavior(behavior_ref)).unwrap();

    assert!(node_ref.relations().read().unwrap().is_empty());
    assert!(context.is_undefined(undefined.as_ref()));
    assert!(context.is_unbound(unbound.as_ref()));
}

#[rstest]
#[case(1)]
#[case(2)]
#[case(4)]
fn context_exposes_one_shared_undefined_and_unbound(#[case] clone_count: usize, context: Context) {
    let contexts = (0..clone_count)
        .map(|_| context.clone())
        .collect::<Vec<_>>();
    let undefined = contexts[0].undefined();
    let unbound = contexts[0].unbound();

    for context in &contexts {
        assert!(Arc::ptr_eq(&undefined, &context.undefined()));
        assert!(Arc::ptr_eq(&unbound, &context.unbound()));
        assert!(context.is_undefined(undefined.as_ref()));
        assert!(context.is_unbound(unbound.as_ref()));
    }
}

#[rstest]
fn attaching_updates_parent_and_children(context: Context) {
    let (_node, node_ref) = make_node("n");
    let (_structure, structure_ref) = make_structure("s", &context);
    attach_structure(&node_ref, &structure_ref).unwrap();

    assert_eq!(node_ref.relations().read().unwrap().len(), 1);
    assert!(structure_ref.parent().read().unwrap().is_some());
    assert_eq!(
        attach_structure(&node_ref, &structure_ref),
        Err(GraphError::AlreadyAttached)
    );
    detach_relation(&RelationRef::Structure(structure_ref.clone())).unwrap();
    assert!(node_ref.relations().read().unwrap().is_empty());
    assert!(structure_ref.parent().read().unwrap().is_none());
}

#[rstest]
fn changing_other_keeps_clients_in_sync(context: Context) {
    let (_a, a) = make_node("a");
    let (_b, b) = make_node("b");
    let (_structure, structure) = make_structure("s", &context);

    set_structure_other(&structure, &a).unwrap();
    assert_eq!(a.clients().read().unwrap().len(), 1);
    set_structure_other(&structure, &b).unwrap();
    assert!(a.clients().read().unwrap().is_empty());
    assert_eq!(b.clients().read().unwrap().len(), 1);
    let actual_target = structure.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&actual_target, &b));
}

#[rstest]
fn unbound_targets_undefined(context: Context) {
    let unbound = context.unbound();
    let target = unbound.other().read().unwrap().clone();
    assert!(context.is_undefined(target.as_ref()));

    let clients = target.clients().read().unwrap();
    assert_eq!(clients.len(), 1);
    let client = clients[0].upgrade().expect("context owns Unbound");
    assert!(Arc::ptr_eq(&client, &unbound));
}

#[rstest]
fn multiple_structures_can_share_one_strongly_owned_target(context: Context) {
    // A variable declaration is a structure in a scope and points to its type.
    let (_scope, scope_ref) = make_node("scope");
    let (_class, class_ref) = make_node("User");
    let (_first, first) = make_structure("user", &context);
    let (_second, second) = make_structure("owner", &context);

    attach_structure(&scope_ref, &first).unwrap();
    attach_structure(&scope_ref, &second).unwrap();
    set_structure_other(&first, &class_ref).unwrap();
    set_structure_other(&second, &class_ref).unwrap();

    assert_eq!(scope_ref.relations().read().unwrap().len(), 2);
    assert_eq!(class_ref.clients().read().unwrap().len(), 2);
    let first_target = first.other().read().unwrap().clone();
    let second_target = second.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&first_target, &class_ref));
    assert!(Arc::ptr_eq(&second_target, &class_ref));
}

#[rstest]
fn structure_keeps_its_target_alive(context: Context) {
    let (target, target_ref) = make_node("target");
    let target_weak = Arc::downgrade(&target_ref);
    let (_structure, structure) = make_structure("reference", &context);

    set_structure_other(&structure, &target_ref).unwrap();
    drop(target_ref);
    drop(target);

    assert!(target_weak.upgrade().is_some());
    drop(structure);
    drop(_structure);
    assert!(target_weak.upgrade().is_none());
}

#[rstest]
fn replacing_a_structure_target_releases_the_old_target(context: Context) {
    let (old_target, old_ref) = make_node("old");
    let old_weak = Arc::downgrade(&old_ref);
    let (_new_target, new_ref) = make_node("new");
    let (_structure, structure) = make_structure("reference", &context);

    set_structure_other(&structure, &old_ref).unwrap();
    set_structure_other(&structure, &new_ref).unwrap();

    assert!(old_ref.clients().read().unwrap().is_empty());
    assert_eq!(new_ref.clients().read().unwrap().len(), 1);
    let actual_target = structure.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&actual_target, &new_ref));

    drop(old_ref);
    drop(old_target);
    assert!(old_weak.upgrade().is_none());
}

#[rstest]
fn setting_the_same_target_does_not_duplicate_reverse_clients(context: Context) {
    let (_target, target_ref) = make_node("target");
    let (_structure, structure) = make_structure("reference", &context);

    set_structure_other(&structure, &target_ref).unwrap();
    set_structure_other(&structure, &target_ref).unwrap();

    assert_eq!(target_ref.clients().read().unwrap().len(), 1);
}

#[rstest]
fn parent_owns_structure_but_structure_does_not_own_parent(context: Context) {
    use hugtak_core::ParentRef;

    let (scope, scope_ref) = make_node("scope");
    let (variable, variable_ref) = make_structure("user", &context);
    let variable_weak = Arc::downgrade(&variable_ref);
    let scope_weak = Arc::downgrade(&scope_ref);

    attach_structure(&scope_ref, &variable_ref).unwrap();
    drop(variable_ref);
    drop(variable);
    assert!(variable_weak.upgrade().is_some());

    let variable = variable_weak
        .upgrade()
        .expect("scope owns variable structure");
    drop(scope_ref);
    drop(scope);
    assert!(scope_weak.upgrade().is_none());

    let parent = variable.parent().read().unwrap();
    match parent.as_ref().expect("parent metadata remains present") {
        ParentRef::Node(parent) => assert!(parent.upgrade().is_none()),
        _ => panic!("variable should have a node parent"),
    }
}

#[rstest]
fn multiple_behaviors_can_share_one_strongly_owned_structure_target(context: Context) {
    let (_scope, scope_ref) = make_node("scope");
    let (_declaration, declaration) = make_structure("method", &context);
    let (_call_a, call_a) = make_behavior("call_a", &context);
    let (_call_b, call_b) = make_behavior("call_b", &context);

    attach_structure(&scope_ref, &declaration).unwrap();
    attach_behavior(&scope_ref, &call_a).unwrap();
    attach_behavior(&scope_ref, &call_b).unwrap();
    set_behavior_other(&call_a, &declaration).unwrap();
    set_behavior_other(&call_b, &declaration).unwrap();

    assert_eq!(scope_ref.relations().read().unwrap().len(), 3);
    assert_eq!(declaration.clients().read().unwrap().len(), 2);
    let call_a_target = call_a.other().read().unwrap().clone();
    let call_b_target = call_b.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&call_a_target, &declaration));
    assert!(Arc::ptr_eq(&call_b_target, &declaration));
}

#[rstest]
fn behavior_keeps_its_structure_target_alive(context: Context) {
    let (_target, target_ref) = make_structure("target", &context);
    let target_weak = Arc::downgrade(&target_ref);
    let (_behavior, behavior) = make_behavior("call", &context);

    set_behavior_other(&behavior, &target_ref).unwrap();
    drop(target_ref);
    drop(_target);
    assert!(target_weak.upgrade().is_some());

    drop(behavior);
    drop(_behavior);
    assert!(target_weak.upgrade().is_none());
}

#[rstest]
fn replacing_a_behavior_target_releases_the_old_structure(context: Context) {
    let (_old_target, old_ref) = make_structure("old", &context);
    let old_weak = Arc::downgrade(&old_ref);
    let (_new_target, new_ref) = make_structure("new", &context);
    let (_behavior, behavior) = make_behavior("call", &context);

    set_behavior_other(&behavior, &old_ref).unwrap();
    set_behavior_other(&behavior, &new_ref).unwrap();

    assert!(old_ref.clients().read().unwrap().is_empty());
    assert_eq!(new_ref.clients().read().unwrap().len(), 1);
    let actual_target = behavior.other().read().unwrap().clone();
    assert!(Arc::ptr_eq(&actual_target, &new_ref));

    drop(old_ref);
    drop(_old_target);
    assert!(old_weak.upgrade().is_none());
}

#[rstest]
fn setting_the_same_behavior_target_does_not_duplicate_reverse_clients(context: Context) {
    let (_target, target_ref) = make_structure("target", &context);
    let (_behavior, behavior) = make_behavior("call", &context);

    set_behavior_other(&behavior, &target_ref).unwrap();
    set_behavior_other(&behavior, &target_ref).unwrap();

    assert_eq!(target_ref.clients().read().unwrap().len(), 1);
}

#[rstest]
fn behavior_parent_owns_behavior_but_behavior_does_not_own_parent(context: Context) {
    let (scope, scope_ref) = make_node("scope");
    let (call, call_ref) = make_behavior("call", &context);
    let call_weak = Arc::downgrade(&call_ref);
    let scope_weak = Arc::downgrade(&scope_ref);

    attach_behavior(&scope_ref, &call_ref).unwrap();
    drop(call_ref);
    drop(call);
    assert!(call_weak.upgrade().is_some());

    let call = call_weak.upgrade().expect("scope owns behavior");
    drop(scope_ref);
    drop(scope);
    assert!(scope_weak.upgrade().is_none());

    let parent = call.parent().read().unwrap();
    match parent.as_ref().expect("parent metadata remains present") {
        ParentRef::Node(parent) => assert!(parent.upgrade().is_none()),
        _ => panic!("behavior should have a node parent"),
    }
}

#[rstest]
fn unbound_structure_keeps_its_behavior_clients_registered(context: Context) {
    let (_behavior, behavior) = make_behavior("unbound_call", &context);
    let unbound = context.unbound();
    let clients = unbound.clients().read().unwrap();
    assert_eq!(clients.len(), 1);
    let client = clients[0].upgrade().expect("behavior is alive");
    assert!(Arc::ptr_eq(&client, &behavior));
}

#[test]
fn placeholder_checks_are_scoped_to_their_context() {
    let first = Context::new();
    let second = Context::new();

    assert!(first.is_undefined(first.undefined().as_ref()));
    assert!(first.is_unbound(first.unbound().as_ref()));
    assert!(!first.is_undefined(second.undefined().as_ref()));
    assert!(!first.is_unbound(second.unbound().as_ref()));

    let clone = first.clone();
    assert!(clone.is_undefined(first.undefined().as_ref()));
    assert!(clone.is_unbound(first.unbound().as_ref()));
}

#[test]
fn graph_errors_are_displayable_errors() {
    let error: Box<dyn std::error::Error> = Box::new(GraphError::AlreadyAttached);
    assert_eq!(
        error.to_string(),
        "relation is already attached to a parent"
    );
    assert_eq!(
        GraphError::LockPoisoned.to_string(),
        "graph lock is poisoned"
    );
    assert_eq!(
        GraphError::Cycle.to_string(),
        "relation would become its own ancestor"
    );
}

#[test]
fn prune_clients_reports_poisoned_locks_instead_of_panicking() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let context = Context::new();
    let (_node, node) = make_node("target");
    {
        let (_structure, structure) = make_structure("short-lived", &context);
        set_structure_other(&structure, &node).unwrap();
    }
    assert_eq!(node.clients().read().unwrap().len(), 1);
    hugtak_core::prune_clients(node.clients()).unwrap();
    assert!(node.clients().read().unwrap().is_empty());

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let _guard = node.clients().write().unwrap();
        panic!("poison test lock");
    }));
    assert_eq!(
        hugtak_core::prune_clients(node.clients()),
        Err(GraphError::LockPoisoned)
    );
}
