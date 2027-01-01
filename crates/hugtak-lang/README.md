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

With the `java` feature enabled, `hugtak_lang::graph::new_project` creates a
`hugtak_core::Graph` whose root is a `Global` node, and
`hugtak_lang::graph::add` adds a parsed `CompilationUnit` under that root. The
graph keeps the declaration graph alive and frees it, cycles included, when it
is dropped. New relations start on the graph context's placeholders.

Every compilation unit shares the same root, and every subtree is merged by
name with `hugtak_core::contain`: files in `com.example` share
`Namespace(com)` and `Namespace(example)`, `com.other` reuses `Namespace(com)`,
and a class declared in several units is one `Class` node holding the members
of every declaration. Members are not merged, so overloaded methods stay
distinct. Printing the graph is done by `hugtak_core` too, from the labels the
model declares (`#[node(label = "Class({id})")]`, ...):

```rust
let graph = hugtak_lang::graph::new_project();
for unit in &units {
    hugtak_lang::graph::add(&graph, unit)?;
}
println!("{}", graph.print());
drop(graph); // frees the whole declaration graph
```

The builder currently handles:

- Package declarations, represented as nested `Namespace` nodes shared by
  every unit of a project.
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
