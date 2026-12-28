mod conftest;

use std::ops::ControlFlow;

use hugtak_core::{
    attach_structure, attach_to_behavior, attach_to_structure, walk_behavior, walk_node,
    walk_structure, Behavior, Context, Node, RelationRef, Structure, Visitor,
};
use rstest::rstest;

use conftest::{context, make_behavior, make_node, make_structure};

#[derive(Default)]
struct RecordingVisitor(Vec<&'static str>);

impl Visitor for RecordingVisitor {
    fn visit_node(&mut self, _node: &dyn Node) -> ControlFlow<()> {
        self.0.push("node");
        ControlFlow::Continue(())
    }

    fn visit_structure(&mut self, _structure: &dyn Structure) -> ControlFlow<()> {
        self.0.push("structure");
        ControlFlow::Continue(())
    }

    fn visit_behavior(&mut self, _behavior: &dyn Behavior) -> ControlFlow<()> {
        self.0.push("behavior");
        ControlFlow::Continue(())
    }
}

#[rstest]
fn each_walk_helper_dispatches_to_the_matching_callback(context: Context) {
    let (_node, node_ref) = make_node("root");
    let (_structure, structure_ref) = make_structure("structure", &context);
    let (_behavior, behavior_ref) = make_behavior("behavior", &context);
    let (_nested, nested_ref) = make_structure("nested", &context);

    attach_structure(&node_ref, &structure_ref).unwrap();
    attach_to_structure(&structure_ref, RelationRef::Behavior(behavior_ref.clone())).unwrap();
    attach_to_behavior(&behavior_ref, RelationRef::Structure(nested_ref.clone())).unwrap();

    let mut visitor = RecordingVisitor::default();
    assert!(walk_node(node_ref.as_ref(), &mut visitor)
        .unwrap()
        .is_continue());
    assert_eq!(visitor.0, ["structure"]);

    visitor.0.clear();
    assert!(walk_structure(structure_ref.as_ref(), &mut visitor)
        .unwrap()
        .is_continue());
    assert_eq!(visitor.0, ["behavior"]);

    visitor.0.clear();
    assert!(walk_behavior(behavior_ref.as_ref(), &mut visitor)
        .unwrap()
        .is_continue());
    assert_eq!(visitor.0, ["structure"]);
}

struct BreakingVisitor;

impl Visitor for BreakingVisitor {
    fn visit_structure(&mut self, _structure: &dyn Structure) -> ControlFlow<()> {
        ControlFlow::Break(())
    }
}

#[rstest]
fn walk_propagates_control_flow_break(context: Context) {
    let (_node, node_ref) = make_node("root");
    let (_structure, structure_ref) = make_structure("child", &context);
    attach_structure(&node_ref, &structure_ref).unwrap();

    let result = walk_node(node_ref.as_ref(), &mut BreakingVisitor).unwrap();
    assert!(result.is_break());
}

#[test]
fn walk_reports_poisoned_child_list_locks() {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    let (node, node_ref) = make_node("poisoned");
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let _guard = node.relations.write().unwrap();
        panic!("poison test lock");
    }));

    assert_eq!(
        walk_node(node_ref.as_ref(), &mut RecordingVisitor::default()),
        Err(hugtak_core::GraphError::LockPoisoned)
    );
}

#[rstest]
fn visitor_dispatch_is_available_for_context_placeholders(context: Context) {
    let undefined = context.undefined();
    let unbound = context.unbound();
    let mut visitor = RecordingVisitor::default();

    assert!(undefined.accept(&mut visitor).is_continue());
    assert!(unbound.accept(&mut visitor).is_continue());
    assert_eq!(visitor.0, ["node", "structure"]);
}
