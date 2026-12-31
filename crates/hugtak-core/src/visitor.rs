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

/// Visit a node's child relations. Follows only parent-to-child edges: it
/// does not follow the weak reverse `clients` links, nor a relation's `other`
/// target (which is a strong reference, but not a containment edge).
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
