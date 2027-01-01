//! Build the initial Hugtak graph from a parsed Java compilation unit.

use hugtak_core::{Context, Graph, GraphError, NodeRef, Parent, StructureRef};

use crate::java::{ClassMember, CompilationUnit, InterfaceMember, TypeDeclaration};
use crate::model::{Attribute, Class, Encapsulate, Function, Global, Namespace};

/// Builds a declaration-only graph from one Java compilation unit.
///
/// Package and type containment is represented with `Encapsulate` structures.
/// Fields and methods are represented with `Attribute` and `Function`
/// structures. Type names are retained as text, while their graph targets use
/// the graph context's shared `Undefined` node until type resolution is
/// implemented.
///
/// The returned root is registered in `graph`, which keeps the whole
/// declaration graph alive and releases it when dropped. Once types are
/// resolved, members will target their own enclosing classes; the graph
/// frees those cycles too.
pub fn build(unit: &CompilationUnit, graph: &Graph) -> Result<NodeRef, GraphError> {
    let context = graph.context();
    let root: NodeRef = Global::new();
    graph.add(&root);

    let package = unit.package.as_ref().map(|package| package.name.as_str());
    let package_node = package
        .filter(|name| !name.is_empty())
        .map(|name| build_package(&root, name))
        .transpose()?
        .unwrap_or_else(|| root.clone());

    for declaration in &unit.types {
        build_type(&package_node, declaration, context)?;
    }

    Ok(root)
}

fn build_package(root: &NodeRef, package: &str) -> Result<NodeRef, GraphError> {
    let mut parent = root.clone();
    for segment in package.split('.').filter(|part| !part.is_empty()) {
        let namespace: NodeRef = Namespace::new(segment.to_owned());
        encapsulate(&parent, &namespace)?;
        parent = namespace;
    }
    Ok(parent)
}

fn encapsulate(parent: &NodeRef, child: &NodeRef) -> Result<(), GraphError> {
    let relation: StructureRef = Encapsulate::new_with_other(child)?;
    parent.attach(&relation)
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
    let class: NodeRef = Class::new(declaration.name().to_owned());
    encapsulate(parent, &class)?;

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
