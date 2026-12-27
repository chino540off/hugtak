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
Parent-to-child links are owning (`Arc`) references. No numeric IDs are used. Parent
and target slots are interior-mutable so the core can maintain both directions.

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
│   │   └── macros/        # internal proc-macro companion for the core API
│   └── hugtak-lang/       # language front-ends, ASTs, and AST inspection CLI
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

## Visitor API

The core crate exposes `Visitable` and `Visitor`. The three callbacks,
`visit_node`, `visit_structure`, and `visit_behavior`, dispatch by graph type.
Traversal is deliberately visitor-controlled: callbacks decide whether and when
to call `walk_node`, `walk_structure`, or `walk_behavior`.

The walk helpers follow only owning parent-to-child edges. They do not follow
`other` targets or reverse `clients` links, which are non-owning references.
They return `ControlFlow` so a visitor can stop traversal early, and return
`GraphError` if a graph lock is poisoned.

```rust
use std::ops::ControlFlow;
use hugtak_core::{Node, Visitor, walk_node};

struct CountingVisitor {
    count: usize,
}

impl Visitor for CountingVisitor {
    fn visit_node(&mut self, node: &dyn Node) -> ControlFlow<()> {
        self.count += 1;
        // Continue by explicitly walking this node's owned relations if desired.
        let _ = node;
        ControlFlow::Continue(())
    }
}
```

## Current scope and known limitations

This is a foundation, not yet a complete graph runtime:

1. The context owns the singleton placeholders, but ordinary graph objects are
   currently owned by the application. A future `Graph`/arena owner should
   keep all live nodes and relations alive without introducing IDs.
2. Core attachment functions maintain both parent/children directions:
   `attach_structure`, `attach_behavior`, `attach_to_structure`,
   `attach_to_behavior`, `detach_relation`, and `reparent_relation`.
3. `set_structure_other` and `set_behavior_other` update the forward `other`
   reference and matching reverse `clients` collection together. Mutations are
   serialized by a process-wide lock in this initial implementation; a future
   `Graph` object can narrow that lock to an individual graph.
4. Placeholder resolution (replacing all clients of `Undefined` or `Unbound`)
   is specified by the model but not implemented yet.
5. The macros inject fields and trait implementations; constructors are still
   the caller’s responsibility. Attach and target changes must use the core
   functions rather than editing the generated fields directly.
6. The example and tests should be run with a Rust toolchain before treating
   this draft as production-ready.

## Build

Requires a current stable Rust toolchain:

```sh
cargo test --workspace
cargo run --example model
```

## Design invariant

For every relation `R`, if `R.other` points to target `T`, then `R` should occur
exactly once in `T.clients`. Updating `other` must remove the old reverse link, update the forward link,
and add the new reverse link as one controlled graph operation. The provided `set_*_other` functions enforce this invariant.

## Language front-ends

The `hugtak-lang` workspace crate contains source-language parsers and depends
on `hugtak-core`; the core crate remains language-independent. Language support
is selected with Cargo features. The default feature set is `all`, which enables
all language features currently available.

The Java front-end currently provides a standalone parser and structured AST for
the syntax represented by its grammar. Some source-backed regions, such as method
bodies and expression-valued annotation arguments, remain opaque rather than
being parsed into expression/statement nodes.

## AST inspection CLI

The `hugtak` binary is part of `hugtak-lang` and prints a deterministic structural
view of parsed ASTs. Java is currently the only available language. Language
selection is shared through the public `hugtak_lang::utils` API, which detects
supported file extensions and dispatches source text to the selected parser.

Read one or more Java source files (language inferred from `.java`):

```sh
cargo run -p hugtak-lang --bin hugtak -- ast path/to/One.java path/to/Two.java
```

Read source from standard input (the language must be specified):

```sh
cat Example.java | cargo run -p hugtak-lang --bin hugtak -- ast --lang java
cargo run -p hugtak-lang --bin hugtak -- ast --lang java -
```

An explicit language can also be supplied for files whose extension is not
recognized. Optional diagnostic details can be enabled independently:

```sh
cargo run -p hugtak-lang --bin hugtak -- ast --spans --source-fragments Example.java
```

The command-line interface uses `clap`. Parser diagnostics are written to
standard error with the input name and one-based line and column. Multiple
files are processed in argument order; failures are reported while later files
are still inspected, and the command exits non-zero if any input fails.

## Status

Early architecture draft (`0.1.0`). APIs are expected to evolve.
