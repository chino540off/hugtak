//! Language-specific Hugtak node, structure, and behavior models.

/// The root namespace which encapsulates every defined node.
#[hugtak_core::node]
pub struct Global {}

/// A namespace in the scanned code.
#[hugtak_core::node]
pub struct Namespace {
    /// Identifier of the namespace segment.
    pub id: String,
}

/// A class-like type in the scanned code.
#[hugtak_core::node]
pub struct Class {
    /// Identifier of the type.
    pub id: String,
}

/// A type or namespace can encapsulate other types or namespaces.
#[hugtak_core::structure]
pub struct Encapsulate {}

/// An attribute (field or record component) of a class.
#[hugtak_core::structure]
pub struct Attribute {
    /// Name of the attribute.
    pub id: String,
    /// Source-level type name; graph type resolution is not implemented yet.
    pub type_name: String,
}

/// A function or method of a class.
#[hugtak_core::structure]
pub struct Function {
    /// Name of the function.
    pub id: String,
    /// Source-level return type name; graph type resolution is not implemented yet.
    pub type_name: String,
}
