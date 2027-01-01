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

Ownership is split as follows. No numeric IDs are used.

| Link | Direction | Reference |
| --- | --- | --- |
| `relations` / `children` | parent → child relation | owning (`Arc`) |
| `other` | relation → target | owning (`Arc`) |
| `parent` | child relation → parent | non-owning (`Weak`) |
| `clients` | target → relations targeting it | non-owning (`Weak`) |

A relation therefore keeps its target alive (the filesystem model relies on
this: a directory's `Link` structures own its child nodes). Cycles through
`other` are allowed and expected: in a code graph, a method of `MyType`
returning `MyType` targets its own enclosing class. Parent-to-child links must
form a tree: `attach` and `reparent_relation` reject making a relation its own
ancestor (`GraphError::Cycle`). Parent and target slots are interior-mutable so
the core can maintain both directions.

Because both edges are strong, a graph with cycles through `other` is not
freed when its root is dropped. Call `root.release()` (a `Parent` method) when
you are done with it: every cycle goes through a parent-to-child link, so
emptying the child lists under the root is enough to let Rust free
everything. Relations you still hold stay valid, detached.

```rust
let root = build_some_graph(&context)?;
// ... use the graph ...
root.release();
```

A `Graph` does this automatically. It has a root node (`Root`, or the one
given to `Graph::with_root`), carries a `Context`, keeps every object
registered with `graph.add(&object)` alive, and releases the root and every
registered object when it is dropped, including subtrees that were detached
along the way:

```rust
let graph = Graph::new();
let person: NodeRef = Person::new("Ada".into());
graph.add(&person); // kept alive by the graph, though not under its root
let car: StructureRef = Car::new(graph.context(), "Analytical Engine Motors".into())?;
person.attach(&car)?;
// ...
drop(graph); // releases and frees everything nothing else holds
```

## Labels, containment and printing

Every graph object has a `label()`, the type name unless the macro is given
a format string over the struct's fields, and a structure can be marked as
containing its target:

```rust
#[node(label = "Namespace({id})")]
pub struct Namespace { pub id: String }

#[structure(contains)]
pub struct Encapsulate {}
```

`hugtak_core::contain(parent, node, Encapsulate::new_with_other)` returns the
node already contained by `parent` with the same type and label, or attaches
`node`: language front-ends merge subtrees this way. `print_graph(root)`, or
`graph.print()`, renders any graph as a tree of labels, following containing
structures into their target and showing other targets after an arrow:

```text
Global
└── Encapsulate → Namespace(com)
    └── Encapsulate → Class(UserService)
        └── Attribute(repository): UserRepository → Undefined
```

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
│   │   ├── examples/      # model.rs: minimal model, see "Build"
│   │   └── macros/        # internal proc-macro companion for the core API
│   ├── hugtak-lang/       # language front-ends and ASTs
│   ├── hugtak-fs/         # local and Git filesystem models
│   └── hugtak-cli/        # hugtak command-line interface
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

The attribute macros inject the graph fields, implement `Visitable` and the
relevant trait, and generate constructors:

| Attribute | Constructor | Initial target |
| --- | --- | --- |
| `#[node]` | `fn new(<fields>) -> Arc<Self>` | — |
| `#[structure]` | `fn new_with_other(&NodeRef, <fields>) -> Result<Arc<Self>, GraphError>` | the given node |
| `#[structure]` | `fn new(&Context, <fields>) -> Result<Arc<Self>, GraphError>` | `Undefined` |
| `#[behavior]` | `fn new_with_other(&StructureRef, <fields>) -> Result<Arc<Self>, GraphError>` | the given structure |
| `#[behavior]` | `fn new(&Context, <fields>) -> Result<Arc<Self>, GraphError>` | `Unbound` |

Structure and behavior constructors register the new relation in its target's
`clients`, so the `other`/`clients` invariant holds from creation. Prefer
`new_with_other` when the target is known: it skips the placeholder entirely.

```rust
let context = Context::new();
let person: NodeRef = Person::new("Ada".into());
let car_type: NodeRef = CarType::new("Car".into());
let car: StructureRef = Car::new_with_other(&car_type, "Analytical Engine Motors".into())?;
person.attach(&car)?;

// Target not known yet: start on the `Unbound` placeholder, retarget later.
let driving: BehaviorRef = Driving::new(&context, 88.0)?;
set_behavior_other(&driving, &car)?;
car.attach(&driving)?; // the parent can be a node, a structure or a behavior
```

`attach` is a method of the `Parent` trait, implemented for `NodeRef`,
`StructureRef` and `BehaviorRef`; bring it into scope with
`use hugtak_core::Parent;`. Its counterpart, `car.detach()?`, is a method of
the `Relation` trait, implemented for `StructureRef` and `BehaviorRef`.

The injected graph fields are private: outside the defining module, use the
trait accessors (`relations()`, `other()`, ...) to read them and the core
functions to change them. Named-field structs, unit structs and generic structs
are supported; tuple structs are rejected. Declaring a field the macro injects
(for example `parent`), or a field named `hugtak_context` or `hugtak_other` on a
structure or behavior, is a compile error. Use `#[node(no_constructor)]` (or the
`structure`/`behavior` equivalent) to write `new` yourself.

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

1. The context owns the singleton placeholders. Ordinary graph objects are
   owned by the application, or by a `Graph` that keeps registered objects
   alive and releases them when dropped. Registration is explicit: objects are
   not added to a `Graph` automatically.
2. Core attachment functions maintain both parent/children directions:
   `Parent::attach` (a method on any node, structure or behavior; the child is
   any structure or behavior), `Relation::detach` (a method on any structure or
   behavior) or `detach_relation`, and `reparent_relation`. A relation whose
   parent was dropped counts as detached. The typed `attach_structure`,
   `attach_behavior`, `attach_to_structure` and `attach_to_behavior` functions
   are deprecated in favour of `Parent::attach`.
3. `set_structure_other` and `set_behavior_other` update the forward `other`
   reference and matching reverse `clients` collection together. Mutations are
   serialized by a process-wide lock in this initial implementation; a future
   `Graph` object can narrow that lock to an individual graph.
4. Placeholder resolution (replacing all clients of `Undefined` or `Unbound`)
   is specified by the model but not implemented yet.
5. The macros generate constructors and keep graph fields private, so attach
   and target changes go through the core functions.
6. The example and tests should be run with a Rust toolchain before treating
   this draft as production-ready.

## Build

Requires Rust 1.88 or newer, the oldest release that builds the whole
dependency tree (the workspace uses the 2024 edition):

```sh
cargo test --workspace
cargo run -p hugtak-core --example model
```

CI runs on pushes to `master` and on pull requests. It checks formatting,
`cargo clippy -- -D warnings`, the test suite with several feature sets, every
feature combination (`cargo hack --feature-powerset`), the documentation
(`RUSTDOCFLAGS=-D warnings cargo doc`), and a build with Rust 1.88. To run the
same lint locally:

```sh
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

The macro compile-fail tests (`crates/hugtak-core/tests/compile_fail.rs`)
compare compiler errors with the `.stderr` files in `tests/ui/`. When a new
Rust release changes the wording, regenerate them with
`TRYBUILD=overwrite cargo test -p hugtak-core --test compile_fail`.

## Design invariant

For every relation `R`, if `R.other` points to target `T`, then `R` should occur
exactly once in `T.clients`. Generated constructors establish this for new
relations. Updating `other` must remove the old reverse link, update the forward link,
and add the new reverse link as one controlled graph operation. The provided `set_*_other` functions enforce this invariant.

## Language front-ends

The `hugtak-lang` workspace crate contains source-language parsers and depends
on `hugtak-core`; the core crate remains language-independent. Language support
is selected with Cargo features. The default feature set is `languages`, which
enables every language front-end currently available (`all` is an alias).

The Java front-end currently provides a standalone parser and structured AST for
the syntax represented by its grammar. Some source-backed regions, such as method
bodies and expression-valued annotation arguments, remain opaque rather than
being parsed into expression/statement nodes.

## Command-line interface

The `hugtak` binary lives in the `hugtak-cli` crate. The `parse` command
discovers and parses supported source files in a project.

The command accepts a local directory, a single local source file, or a Git
repository URL. Java is inferred from the filesystem model; no language
argument is needed. A Git revision may be selected with `--revision`:

```sh
cargo run -p hugtak-cli -- parse ./src
cargo run -p hugtak-cli -- parse ./src --no-ignore
cargo run -p hugtak-cli -- parse ./src/Main.java
cargo run -p hugtak-cli -- parse https://github.com/example/project.git
cargo run -p hugtak-cli -- parse https://github.com/example/project.git --revision v1.2.0
```

For a single file, the filesystem layer builds only that file node rather than
walking its parent directory and filtering sibling entries. For a directory or
Git repository, the command traverses the corresponding filesystem model.

Local directory walks skip `.git` and anything excluded by `.gitignore`,
`.ignore` or `.git/info/exclude` files (including ignore files in parent
directories). Pass `--no-ignore` to include ignored files; `.git` is always
skipped. Git repositories are cloned bare (no working tree), and network
remotes are cloned shallow when no `--revision` is given.

The `parse` command builds an in-memory filesystem model, discovers Java
source nodes, and parses their retained source contents. It prints each
structural AST and a summary; parse errors are reported while other files
continue to be processed, and any parse failure makes the command exit non-zero.
No persistent model is written.

`hugtak model print` takes the same arguments as `parse` and prints only the
declaration graph of every parsed file, merged into one project
(`hugtak_lang::graph::new_project` and `add`, printed by `Graph::print`):

```sh
cargo run -p hugtak-cli -- model print ./src
```

```text
Global
└── Encapsulate → Namespace(com)
    └── Encapsulate → Namespace(example)
        ├── Encapsulate → Class(UserService)
        │   └── Function(findUser): User → Undefined
        └── Encapsulate → Class(UserRepository)
```

Files that fail to parse are reported on stderr and make the command exit
non-zero; the graph of the other files is still printed.

## Status

Early architecture draft (`0.1.0`). APIs are expected to evolve.
