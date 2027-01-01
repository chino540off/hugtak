//! Build the Hugtak declaration graph of a Java project.
//!
//! The graph itself, its root, subtree merging and printing come from
//! `hugtak_core`; this module only maps Java declarations onto the model of
//! [`crate::model`].

use hugtak_core::{Context, Graph, GraphError, NodeRef, Parent, StructureRef, contain};

use crate::java::{ClassMember, CompilationUnit, InterfaceMember, TypeDeclaration};
use crate::model::{Attribute, Class, Encapsulate, Function, Global, Namespace};

/// Creates an empty project graph whose root is a `Global` node.
///
/// Add compilation units with [`add`], and print the result with
/// `Graph::print`. The graph frees everything, cycles included, when
/// dropped.
///
/// ```
/// # use hugtak_lang::graph::{add, new_project};
/// # use hugtak_lang::java::parse;
/// let graph = new_project();
/// add(&graph, &parse("package com.example; class A {}").unwrap())?;
/// add(&graph, &parse("package com.example; class B {}").unwrap())?;
/// assert_eq!(
///     graph.print(),
///     "\
/// Global
/// └── Encapsulate → Namespace(com)
///     └── Encapsulate → Namespace(example)
///         ├── Encapsulate → Class(A)
///         └── Encapsulate → Class(B)
/// "
/// );
/// # Ok::<(), hugtak_core::GraphError>(())
/// ```
pub fn new_project() -> Graph {
    Graph::with_root(Global::new())
}

/// Adds the declarations of one Java compilation unit under the root of
/// `graph`.
///
/// Package and type containment is represented with `Encapsulate`
/// structures, fields and methods with `Attribute` and `Function`
/// structures. Every subtree is merged by name with what the graph already
/// holds (see `hugtak_core::contain`): two files of `com.example` share the
/// same `Namespace(com)` and `Namespace(example)` nodes, and a class declared
/// in several units, or a nested class declared in several declarations of
/// its outer class, is one `Class` node holding the members of every
/// declaration. A class and a namespace with the same name stay apart.
/// Members are not merged, so overloaded methods stay distinct. Types of the
/// default package go directly under the root.
///
/// Type names are retained as text, while their graph targets use the graph
/// context's shared `Undefined` node until type resolution is implemented.
pub fn add(graph: &Graph, unit: &CompilationUnit) -> Result<(), GraphError> {
    let context = graph.context();
    let package_node = match unit.package.as_ref().map(|package| package.name.as_str()) {
        Some(name) if !name.is_empty() => namespace(graph.root(), name)?,
        _ => graph.root().clone(),
    };
    for declaration in &unit.types {
        build_type(&package_node, declaration, context)?;
    }
    Ok(())
}

/// Returns the innermost namespace of `package` under `root`, reusing the
/// namespaces that already exist and creating the missing ones.
fn namespace(root: &NodeRef, package: &str) -> Result<NodeRef, GraphError> {
    let mut parent = root.clone();
    for segment in package.split('.').filter(|part| !part.is_empty()) {
        parent = contain(
            &parent,
            Namespace::new(segment.to_owned()),
            Encapsulate::new_with_other,
        )?;
    }
    Ok(parent)
}

fn add_attribute(
    parent: &NodeRef,
    name: &str,
    type_name: &str,
    context: &Context,
) -> Result<(), GraphError> {
    let relation: StructureRef = Attribute::new(context, name.to_owned(), type_name.to_owned())?;
    parent.attach(&relation)
}

fn add_function(
    parent: &NodeRef,
    name: &str,
    return_type: &str,
    context: &Context,
) -> Result<(), GraphError> {
    let relation: StructureRef = Function::new(context, name.to_owned(), return_type.to_owned())?;
    parent.attach(&relation)
}

fn build_type(
    parent: &NodeRef,
    declaration: &TypeDeclaration,
    context: &Context,
) -> Result<(), GraphError> {
    let class = contain(
        parent,
        Class::new(declaration.name().to_owned()),
        Encapsulate::new_with_other,
    )?;

    match declaration {
        TypeDeclaration::Class(value) => {
            add_class_members(&class, &value.members, context)?;
        }
        TypeDeclaration::Interface(value) => {
            for member in &value.members {
                match member {
                    InterfaceMember::Field(field) => {
                        add_attribute(&class, &field.name, &field.type_name, context)?;
                    }
                    InterfaceMember::Method(method) => {
                        add_function(&class, &method.name, &method.return_type, context)?;
                    }
                    InterfaceMember::NestedType(nested) => {
                        build_type(&class, nested, context)?;
                    }
                }
            }
        }
        TypeDeclaration::Enum(value) => {
            add_class_members(&class, &value.members, context)?;
        }
        TypeDeclaration::Record(value) => {
            for component in &value.components {
                add_attribute(&class, &component.name, &component.ty.name, context)?;
            }
            add_class_members(&class, &value.members, context)?;
        }
        TypeDeclaration::Annotation(value) => {
            for member in &value.members {
                add_function(&class, &member.name, &member.return_type.name, context)?;
            }
        }
    }

    Ok(())
}

fn add_class_members(
    parent: &NodeRef,
    members: &[ClassMember],
    context: &Context,
) -> Result<(), GraphError> {
    for member in members {
        match member {
            ClassMember::Field(field) => {
                add_attribute(parent, &field.name, &field.type_name, context)?;
            }
            ClassMember::Method(method) => {
                add_function(parent, &method.name, &method.return_type, context)?;
            }
            ClassMember::NestedType(nested) => {
                build_type(parent, nested, context)?;
            }
            ClassMember::Constructor(_)
            | ClassMember::StaticInitializer(_)
            | ClassMember::InstanceInitializer(_) => {}
        }
    }
    Ok(())
}
