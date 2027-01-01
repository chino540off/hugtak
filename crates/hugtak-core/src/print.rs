//! Rendering of a graph as a text tree.

use std::fmt::Write;
use std::sync::{Arc, PoisonError};

use crate::{NodeRef, RelationRef, Structure};

/// Renders the graph under `root` as a tree of [`label`](crate::Node::label)s.
///
/// Each relation is shown with an arrow to its target. Containing structures
/// ([`Structure::contains_other`]) are followed into their target, so the
/// tree shows containment: namespaces, classes and their members, or
/// directories and their files. A node already on the current path is marked
/// `(cycle)` instead of being printed again.
///
/// ```text
/// Global
/// └── Encapsulate → Namespace(com)
///     └── Encapsulate → Class(UserService)
///         ├── Attribute(repository): UserRepository → Undefined
///         └── Function(findUser): User → Undefined
/// ```
pub fn print_graph(root: &NodeRef) -> String {
    let mut output = root.label();
    output.push('\n');
    let mut path = vec![address(root)];
    print_relations(&relations_of(root), "", &mut path, &mut output);
    output
}

fn print_relations(
    relations: &[RelationRef],
    prefix: &str,
    path: &mut Vec<*const ()>,
    output: &mut String,
) {
    for (index, relation) in relations.iter().enumerate() {
        let (branch, indent) = if index + 1 == relations.len() {
            ("└── ", "    ")
        } else {
            ("├── ", "│   ")
        };
        let child_prefix = format!("{prefix}{indent}");
        match relation {
            RelationRef::Structure(structure) => {
                let target = structure
                    .other()
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                let line = format!("{prefix}{branch}{} → {}", structure.label(), target.label());
                let mut children = children_of(&**structure);
                if !structure.contains_other() {
                    let _ = writeln!(output, "{line}");
                    print_relations(&children, &child_prefix, path, output);
                    continue;
                }
                let target_address = address(&target);
                if path.contains(&target_address) {
                    let _ = writeln!(output, "{line} (cycle)");
                    continue;
                }
                let _ = writeln!(output, "{line}");
                children.extend(relations_of(&target));
                path.push(target_address);
                print_relations(&children, &child_prefix, path, output);
                path.pop();
            }
            RelationRef::Behavior(behavior) => {
                let target = behavior
                    .other()
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                let _ = writeln!(
                    output,
                    "{prefix}{branch}{} → {}",
                    behavior.label(),
                    target.label()
                );
                let children = behavior
                    .children()
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                print_relations(&children, &child_prefix, path, output);
            }
        }
    }
}

fn relations_of(node: &NodeRef) -> Vec<RelationRef> {
    node.relations()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn children_of(structure: &dyn Structure) -> Vec<RelationRef> {
    structure
        .children()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Address of a node, ignoring its vtable, to detect cycles.
fn address(node: &NodeRef) -> *const () {
    Arc::as_ptr(node) as *const ()
}
