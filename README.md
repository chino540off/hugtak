# Hugtak

Hugtak is an experimental Rust framework for a typed, extensible graph model.
This repository is the first implementation draft of the core architecture.

## Model

- **Node** is a graph root and owns a list of relations.
- **Structure** is a relation whose `other` target is a `Node`.
- **Behavior** is a relation whose `other` target is a `Structure`.
- Both relation types have a parent and can own child relations.
- `Node.clients` tracks structures that target that node.
- `Structure.clients` tracks behaviors that target that structure.
- `Behavior` has no `clients`, because no current relation type targets a behavior.

The `other` links and reverse `clients` links are non-owning (`Weak`) references.
Parent-to-child links are owning (`Arc`) references. No numeric IDs are used.

## Placeholders

Each `Context` owns exactly one `Undefined` node and one `Unbound` structure:

- `Undefined` is the default target for a structure with no node target.
- `Unbound` is the default target for a behavior with no structure target.

`Unbound` is a context-owned sentinel, not an ordinary parent-owned relation. This is necessary because it is shared by many behaviors while ordinary relations have exactly one parent. Its internal parent points to a private placeholder root owned by the context.

## Workspace

```text
hugtak/
├── Cargo.toml
├── crates/
│   ├── hugtak-core/       # graph traits, references, context, placeholders
│   └── hugtak-macros/     # #[node], #[structure], #[behavior]
└── examples/
    └── model.rs
```

## Macro usage

```rust
use hugtak_core::{node, structure, behavior};

#[node]
pub struct Person {
    pub name: String,
}

#[structure]
pub struct Car {
    pub brand: String,
}

#[behavior]
pub struct Driving {
    pub speed_kph: f32,
}
```

The attribute macros inject the graph fields and implement the relevant trait.
The current draft expects named-field structs. Generated fields are public so
applications can construct instances; a later iteration should provide
constructors/builders and make graph-internal fields private.

## Current scope and known limitations

This is a foundation, not yet a complete graph runtime:

1. The context owns the singleton placeholders, but ordinary graph objects are
   currently owned by the application. A future `Graph`/arena owner should
   keep all live nodes and relations alive without introducing IDs.
2. The helper functions register reverse clients, but assigning `other`, moving
   a relation between parents, and updating both sides are not yet one atomic
   operation. These should become controlled `Graph` methods.
3. Placeholder resolution (replacing all clients of `Undefined` or `Unbound`)
   is specified by the model but not implemented yet.
4. The macros inject fields and trait implementations; they do not yet create
   constructors or automatically attach relations to parents.
5. The example and tests should be run with a Rust toolchain before treating
   this draft as production-ready.

## Build

Requires a current stable Rust toolchain:

```sh
cargo test --workspace
cargo run --example model
```

## Design invariant

For every relation `R`, if `R.other` points to target `T`, then `R` should occur
exactly once in `T.clients`. Updating `other` must remove the old reverse link,
update the forward link, and add the new reverse link as one controlled graph
operation.

## Status

Early architecture draft (`0.1.0`). APIs are expected to evolve.
