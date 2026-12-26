//! Visitor interfaces and explicit helpers for traversing owned graph edges.

use std::ops::ControlFlow;

use crate::{Behavior, GraphError, Node, RelationRef, Structure};

/// Implemented by every concrete graph type so it can dispatch to a visitor.
pub trait Visitable {
    fn accept(&self, visitor: &mut dyn Visitor) -> ControlFlow<()>;
}

/// Type-directed callbacks. Override only the callbacks relevant to an
/// application; traversal remains under the visitor's control.
pub trait Visitor {
    fn visit_node(&mut self, _node: &dyn Node) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    fn visit_structure(&mut self, _structure: &dyn Structure) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    fn visit_behavior(&mut self, _behavior: &dyn Behavior) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }
}

/// Visit a node's owned relations. Does not follow non-owning clients links
/// or a relation's non-owning other target.
pub fn walk_node(
    node: &dyn Node,
    visitor: &mut dyn Visitor,
) -> Result<ControlFlow<()>, GraphError> {
    let relations = node
        .relations()
        .read()
        .map_err(|_| GraphError::LockPoisoned)?
        .clone();
    walk_relations(&relations, visitor)
}

/// Visit a structure's owned child relations.
pub fn walk_structure(
    structure: &dyn Structure,
    visitor: &mut dyn Visitor,
) -> Result<ControlFlow<()>, GraphError> {
    let children = structure
        .children()
        .read()
        .map_err(|_| GraphError::LockPoisoned)?
        .clone();
    walk_relations(&children, visitor)
}

/// Visit a behavior's owned child relations.
pub fn walk_behavior(
    behavior: &dyn Behavior,
    visitor: &mut dyn Visitor,
) -> Result<ControlFlow<()>, GraphError> {
    let children = behavior
        .children()
        .read()
        .map_err(|_| GraphError::LockPoisoned)?
        .clone();
    walk_relations(&children, visitor)
}

fn walk_relations(
    relations: &[RelationRef],
    visitor: &mut dyn Visitor,
) -> Result<ControlFlow<()>, GraphError> {
    for relation in relations {
        let result = match relation {
            RelationRef::Structure(value) => value.accept(visitor),
            RelationRef::Behavior(value) => value.accept(visitor),
        };
        if result.is_break() {
            return Ok(result);
        }
    }
    Ok(ControlFlow::Continue(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        attach_behavior, attach_structure, attach_to_behavior, attach_to_structure, behavior, node,
        structure, BehaviorRef, Context, NodeRef, StructureRef,
    };
    use std::sync::{Arc, RwLock};

    #[node]
    struct TestNode {
        name: &'static str,
    }

    #[structure]
    struct TestStructure {
        name: &'static str,
    }

    #[behavior]
    struct TestBehavior {
        name: &'static str,
    }

    fn make_node(name: &'static str) -> (Arc<TestNode>, NodeRef) {
        let value = Arc::new(TestNode {
            name,
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        });
        let reference: NodeRef = value.clone();
        (value, reference)
    }

    fn make_structure(name: &'static str, context: &Context) -> (Arc<TestStructure>, StructureRef) {
        let undefined = context.undefined();
        let value = Arc::new(TestStructure {
            name,
            parent: RwLock::new(None),
            children: RwLock::new(Vec::new()),
            other: RwLock::new(Arc::downgrade(&undefined)),
            clients: RwLock::new(Vec::new()),
        });
        let reference: StructureRef = value.clone();
        (value, reference)
    }

    fn make_behavior(name: &'static str, context: &Context) -> (Arc<TestBehavior>, BehaviorRef) {
        let unbound = context.unbound();
        let value = Arc::new(TestBehavior {
            name,
            parent: RwLock::new(None),
            children: RwLock::new(Vec::new()),
            other: RwLock::new(Arc::downgrade(&unbound)),
        });
        let reference: BehaviorRef = value.clone();
        (value, reference)
    }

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

    #[test]
    fn each_walk_helper_dispatches_to_the_matching_callback() {
        let context = Context::new();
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

    #[test]
    fn walk_propagates_control_flow_break() {
        let context = Context::new();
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
            Err(crate::GraphError::LockPoisoned)
        );
    }

    #[test]
    fn visitor_dispatch_is_available_for_context_placeholders() {
        let context = Context::new();
        let undefined = context.undefined();
        let unbound = context.unbound();
        let mut visitor = RecordingVisitor::default();

        assert!(undefined.accept(&mut visitor).is_continue());
        assert!(unbound.accept(&mut visitor).is_continue());
        assert_eq!(visitor.0, ["node", "structure"]);
    }
}
