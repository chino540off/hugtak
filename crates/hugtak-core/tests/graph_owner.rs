//! Tests for the `Graph` owner, which releases its objects when dropped.

mod common;

use std::sync::Arc;

use hugtak_core::{
    set_behavior_other, set_structure_other, Context, Graph, GraphObject, Parent, Relation,
    RelationRef,
};

use common::{make_behavior, make_node, make_structure};

#[test]
fn keeps_registered_objects_alive_and_frees_their_cycles_on_drop() {
    let graph = Graph::new();
    let (_class, class) = make_node("MyType");
    let (_create, create) = make_structure("create", graph.context());
    let (_ret, ret) = make_structure("ret", graph.context());
    let (_reference, reference) = make_behavior("return ret", graph.context());
    set_structure_other(&create, &class).unwrap();
    set_structure_other(&ret, &class).unwrap();
    set_behavior_other(&reference, &ret).unwrap();
    class.attach(&create).unwrap();
    create.attach(&ret).unwrap();
    create.attach(&reference).unwrap();
    graph.add(&class);

    let weak_class = Arc::downgrade(&class);
    let weak_reference = Arc::downgrade(&reference);
    drop((
        _class, class, _create, create, _ret, ret, _reference, reference,
    ));

    assert!(weak_class.upgrade().is_some());
    assert!(weak_reference.upgrade().is_some());

    drop(graph);

    assert!(weak_class.upgrade().is_none());
    assert!(weak_reference.upgrade().is_none());
}

#[test]
fn frees_detached_subtrees_that_were_registered() {
    let graph = Graph::new();
    let (_root, root) = make_node("root");
    let (_method, method) = make_structure("method", graph.context());
    let (_call, call) = make_behavior("recursive call", graph.context());
    set_behavior_other(&call, &method).unwrap();
    root.attach(&method).unwrap();
    method.attach(&call).unwrap(); // method -> call -> method
    graph.add(&root);
    graph.add(&method);

    // Once detached, `root.release()` can no longer reach `method`.
    method.detach().unwrap();
    let weak_method = Arc::downgrade(&method);
    drop((_method, method, _call, call));
    assert!(weak_method.upgrade().is_some());

    drop(graph);

    assert!(weak_method.upgrade().is_none());
}

#[test]
fn objects_still_held_by_the_caller_survive_as_detached_relations() {
    let graph = Graph::new();
    let (_root, root) = make_node("root");
    let (_structure, structure) = make_structure("structure", graph.context());
    root.attach(&structure).unwrap();
    graph.add(&root);

    drop(graph);

    assert!(root.relations().read().unwrap().is_empty());
    assert!(structure.parent().read().unwrap().is_none());
    assert_eq!(
        structure.detach(),
        Err(hugtak_core::GraphError::NotAttached)
    );
}

#[test]
fn accepts_every_kind_of_graph_reference() {
    let graph = Graph::default();
    assert!(graph.is_empty());

    let (_node, node) = make_node("node");
    let (_structure, structure) = make_structure("structure", graph.context());
    let (_behavior, behavior) = make_behavior("behavior", graph.context());
    graph.add(&node);
    graph.add(&structure);
    graph.add(&behavior);
    graph.add(&RelationRef::Structure(structure.clone()));

    assert_eq!(graph.len(), 4);
    assert!(matches!(GraphObject::from(node), GraphObject::Node(_)));
}

#[test]
fn shares_an_existing_context() {
    let context = Context::new();
    let graph = Graph::with_context(context.clone());

    assert!(context.is_undefined(graph.context().undefined().as_ref()));
    assert!(graph.context().is_unbound(context.unbound().as_ref()));
}
