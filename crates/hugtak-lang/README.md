# Hugtak language model

This crate contains language-specific models and the first graph builder for
parsed source files. The initial implementation maps Java declarations into the
Hugtak core graph.

## Model

### Nodes

- **Global** is the root node for a compilation unit's declarations.
- **Namespace** represents one segment of a package name.
- **Class** represents a class-like Java type (class, interface, enum, record,
  or annotation declaration).

### Structures

- **Encapsulate** connects a namespace or type to a namespace or type it
  contains.
- **Attribute** represents a field or record component. Its `id` stores the
  declared name and `type_name` stores the source-level type name.
- **Function** represents a method or annotation member. Its `id` stores the
  declared name and `type_name` stores the source-level return type name.

## Java graph builder

With the `java` feature enabled, `hugtak_lang::graph::build` accepts a parsed
`CompilationUnit` and a `hugtak_core::Graph`, and returns the root `NodeRef`.
The root is registered in the graph, which keeps the declaration graph alive
and frees it, cycles included, when it is dropped. New relations start on the
graph context's placeholders.

```rust
let graph = hugtak_core::Graph::new();
let root = hugtak_lang::graph::build(&unit, &graph)?;
// ... use `root` ...
drop(graph); // frees the whole declaration graph
```

The builder currently handles:

- Package declarations, represented as nested `Namespace` nodes.
- Top-level and nested class-like type declarations.
- Fields, record components, methods, and annotation members.
- Type names retained as text on `Attribute` and `Function`.

Type references are not resolved in this first pass. Their structure target is
the context's shared `Undefined` node. Constructors and initializer blocks are
ignored. Method parameters, modifiers, annotations, inheritance, method bodies,
expressions, and behavior implementations are not represented.

## Example

Input:

```java
package com.example;

class UserService {
    private UserRepository repository;

    public User findUser(String id) {
        return repository.findById(id);
    }
}
```

The graph has this declaration shape (the type names are retained on their
corresponding structures):

```text
Global
└── Encapsulate → Namespace(com)
    └── Encapsulate → Namespace(example)
        └── Encapsulate → Class(UserService)
            ├── Attribute(repository): UserRepository → Undefined
            └── Function(findUser): User → Undefined
```

The method body and parameter list are intentionally not traversed. Type
resolution and richer member metadata can be added in later iterations.
