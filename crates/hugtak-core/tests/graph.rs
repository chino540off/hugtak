mod conftest;

use std::sync::Arc;

use hugtak_core::{
    attach_behavior, attach_structure, attach_to_behavior, attach_to_structure, detach_relation,
    set_structure_other, Context, GraphError, NodeRef, RelationRef,
};
use rstest::rstest;

use conftest::{context, make_behavior, make_node, make_structure, test_node, TestNode};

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
    assert!(structure
        .other()
        .read()
        .unwrap()
        .upgrade()
        .is_some_and(|value| Arc::ptr_eq(&value, &b)));
}

#[rstest]
fn unbound_targets_undefined(context: Context) {
    let unbound = context.unbound();
    let target = unbound
        .other()
        .read()
        .unwrap()
        .upgrade()
        .expect("context owns Undefined");
    assert!(context.is_undefined(target.as_ref()));
}
