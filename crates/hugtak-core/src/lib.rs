//! Hugtak's foundational typed graph model.
//!
//! This is an initial architecture draft. The graph deliberately uses direct
//! typed references rather than numeric identifiers.

extern crate self as hugtak_core;

use std::any::Any;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock, Weak};

pub use hugtak_core_macros::{behavior, node, structure};

mod print;
pub mod visitor;
pub use print::print_graph;
pub use visitor::{Visitable, Visitor, walk_behavior, walk_node, walk_structure};

pub type RelationList = RwLock<Vec<RelationRef>>;
pub type NodeClients = RwLock<Vec<Weak<dyn Structure>>>;
pub type StructureClients = RwLock<Vec<Weak<dyn Behavior>>>;

pub type NodeRef = Arc<dyn Node>;
pub type StructureRef = Arc<dyn Structure>;
pub type BehaviorRef = Arc<dyn Behavior>;
pub type WeakNodeRef = Weak<dyn Node>;
pub type WeakStructureRef = Weak<dyn Structure>;
pub type WeakBehaviorRef = Weak<dyn Behavior>;

/// A relation's owning parent. `PlaceholderRoot` is reserved for the shared
/// context-owned `Unbound` sentinel; ordinary relations have one graph parent.
#[derive(Clone)]
pub enum ParentRef {
    Node(Weak<dyn Node>),
    Structure(Weak<dyn Structure>),
    Behavior(Weak<dyn Behavior>),
    PlaceholderRoot(Weak<PlaceholderRoot>),
}

impl ParentRef {
    pub fn node(parent: &NodeRef) -> Self {
        Self::Node(Arc::downgrade(parent))
    }

    pub fn structure(parent: &StructureRef) -> Self {
        Self::Structure(Arc::downgrade(parent))
    }

    pub fn behavior(parent: &BehaviorRef) -> Self {
        Self::Behavior(Arc::downgrade(parent))
    }
}

/// A relation owned by a node or another relation.
#[derive(Clone)]
pub enum RelationRef {
    Structure(StructureRef),
    Behavior(BehaviorRef),
}

pub trait Node: Visitable + Any + Send + Sync {
    fn relations(&self) -> &RelationList;
    fn clients(&self) -> &NodeClients;
    fn as_any(&self) -> &dyn Any;

    /// A short human-readable description, used by [`print_graph`]. The
    /// attribute macros generate it from `label = "..."`, or use the type
    /// name.
    fn label(&self) -> String {
        short_type_name(std::any::type_name::<Self>())
    }
}

pub trait Structure: Visitable + Any + Send + Sync {
    fn parent(&self) -> &RwLock<Option<ParentRef>>;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &RwLock<NodeRef>;
    fn clients(&self) -> &StructureClients;
    fn as_any(&self) -> &dyn Any;

    /// A short human-readable description, used by [`print_graph`]. The
    /// attribute macros generate it from `label = "..."`, or use the type
    /// name.
    fn label(&self) -> String {
        short_type_name(std::any::type_name::<Self>())
    }

    /// Whether this structure contains its `other` target, like a directory
    /// entry or a namespace member, rather than merely referring to it.
    /// Printers and [`contain`] follow containing structures into their
    /// target. Set with `#[structure(contains)]`.
    fn contains_other(&self) -> bool {
        false
    }
}

pub trait Behavior: Visitable + Any + Send + Sync {
    fn parent(&self) -> &RwLock<Option<ParentRef>>;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &RwLock<StructureRef>;
    fn as_any(&self) -> &dyn Any;

    /// A short human-readable description, used by [`print_graph`]. The
    /// attribute macros generate it from `label = "..."`, or use the type
    /// name.
    fn label(&self) -> String {
        short_type_name(std::any::type_name::<Self>())
    }
}

/// The last path segment of a type name, without generic arguments:
/// `my_crate::model::Namespace` becomes `Namespace`.
fn short_type_name(name: &str) -> String {
    let name = name.split('<').next().unwrap_or(name);
    name.rsplit("::").next().unwrap_or(name).to_owned()
}

/// Internal ownership anchor for the shared `Unbound` sentinel.
#[derive(Default)]
pub struct PlaceholderRoot;

/// The unique missing-node sentinel for one `Context`.
pub struct Undefined {
    relations: RelationList,
    clients: NodeClients,
}

impl Visitable for Undefined {
    fn accept(&self, visitor: &mut dyn Visitor) -> std::ops::ControlFlow<()> {
        visitor.visit_node(self)
    }
}

impl Node for Undefined {
    fn relations(&self) -> &RelationList {
        &self.relations
    }
    fn clients(&self) -> &NodeClients {
        &self.clients
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The unique missing-structure sentinel for one `Context`.
///
/// It is context-owned rather than parent-owned, because it is intentionally
/// shared by any number of behaviors whose target has not been bound yet.
pub struct Unbound {
    parent: RwLock<Option<ParentRef>>,
    children: RelationList,
    other: RwLock<NodeRef>,
    clients: StructureClients,
}

impl Visitable for Unbound {
    fn accept(&self, visitor: &mut dyn Visitor) -> std::ops::ControlFlow<()> {
        visitor.visit_structure(self)
    }
}

impl Structure for Unbound {
    fn parent(&self) -> &RwLock<Option<ParentRef>> {
        &self.parent
    }
    fn children(&self) -> &RelationList {
        &self.children
    }
    fn other(&self) -> &RwLock<NodeRef> {
        &self.other
    }
    fn clients(&self) -> &StructureClients {
        &self.clients
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct ContextInner {
    _placeholder_root: Arc<PlaceholderRoot>,
    undefined: Arc<Undefined>,
    unbound: Arc<Unbound>,
}

/// Owns the per-context singleton placeholders.
///
/// Keep a `Context` alive for as long as graph objects may refer to its
/// placeholders. Real graph objects are expected to be kept alive by their
/// owning graph/application. Structures strongly own their `other` nodes,
/// while reverse `clients` links and relation `parent` links are weak. The
/// resulting ownership graph must remain acyclic.
#[derive(Clone)]
pub struct Context {
    inner: Arc<ContextInner>,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        let root = Arc::new(PlaceholderRoot);
        let undefined = Arc::new(Undefined {
            relations: RwLock::new(Vec::new()),
            clients: RwLock::new(Vec::new()),
        });
        let undefined_ref: NodeRef = undefined.clone();
        let unbound = Arc::new(Unbound {
            parent: RwLock::new(Some(ParentRef::PlaceholderRoot(Arc::downgrade(&root)))),
            children: RwLock::new(Vec::new()),
            other: RwLock::new(undefined_ref.clone()),
            clients: RwLock::new(Vec::new()),
        });
        let unbound_ref: StructureRef = unbound.clone();
        undefined
            .clients
            .write()
            .expect("new Undefined clients lock is not poisoned")
            .push(Arc::downgrade(&unbound_ref));
        Self {
            inner: Arc::new(ContextInner {
                _placeholder_root: root,
                undefined,
                unbound,
            }),
        }
    }

    pub fn undefined(&self) -> NodeRef {
        self.inner.undefined.clone()
    }
    pub fn unbound(&self) -> StructureRef {
        self.inner.unbound.clone()
    }

    /// Whether `node` is this context's `Undefined` placeholder.
    ///
    /// The placeholder of another context is not this context's placeholder.
    pub fn is_undefined(&self, node: &dyn Node) -> bool {
        same_object(node, Arc::as_ptr(&self.inner.undefined))
    }

    /// Whether `structure` is this context's `Unbound` placeholder.
    ///
    /// The placeholder of another context is not this context's placeholder.
    pub fn is_unbound(&self, structure: &dyn Structure) -> bool {
        same_object(structure, Arc::as_ptr(&self.inner.unbound))
    }
}

/// Whether a trait object and a concrete pointer designate the same object.
/// Only addresses are compared, never vtables.
fn same_object<T: ?Sized, U>(object: &T, pointer: *const U) -> bool {
    std::ptr::eq(object as *const T as *const (), pointer as *const ())
}

/// Serialize graph mutations so forward and reverse links are changed together.
fn mutation_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn relation_parent(relation: &RelationRef) -> &RwLock<Option<ParentRef>> {
    match relation {
        RelationRef::Structure(value) => value.parent(),
        RelationRef::Behavior(value) => value.parent(),
    }
}

fn relation_ptr_eq(a: &RelationRef, b: &RelationRef) -> bool {
    match (a, b) {
        (RelationRef::Structure(a), RelationRef::Structure(b)) => Arc::ptr_eq(a, b),
        (RelationRef::Behavior(a), RelationRef::Behavior(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// A strong reference to any graph object: a node, a structure or a behavior.
///
/// Built with `From` from a `NodeRef`, `StructureRef`, `BehaviorRef` or
/// `RelationRef`; used by [`Graph::add`].
#[derive(Clone)]
pub enum GraphObject {
    Node(NodeRef),
    Structure(StructureRef),
    Behavior(BehaviorRef),
}

impl From<NodeRef> for GraphObject {
    fn from(value: NodeRef) -> Self {
        Self::Node(value)
    }
}

impl From<StructureRef> for GraphObject {
    fn from(value: StructureRef) -> Self {
        Self::Structure(value)
    }
}

impl From<BehaviorRef> for GraphObject {
    fn from(value: BehaviorRef) -> Self {
        Self::Behavior(value)
    }
}

impl From<RelationRef> for GraphObject {
    fn from(value: RelationRef) -> Self {
        match value {
            RelationRef::Structure(value) => Self::Structure(value),
            RelationRef::Behavior(value) => Self::Behavior(value),
        }
    }
}

/// The root of a [`Graph`] created without an explicit root.
#[node]
pub struct Root;

/// A graph: a root node, a [`Context`], and objects kept alive until the
/// graph is dropped, then released.
///
/// Every graph has a root, [`Root`] unless one is given with
/// [`Graph::with_root`]. Build the graph under it, merging subtrees with
/// [`contain`], and render it with [`Graph::print`].
///
/// Parent-to-child links and `other` targets are both strong, so graphs with
/// cycles through `other` are only freed after a [`Parent::release`]. A
/// `Graph` does that automatically: register objects with [`Graph::add`],
/// and when the graph is dropped every registered object is released, which
/// frees everything that nothing else holds.
///
/// Registered objects stay alive at least as long as the graph, like in an
/// arena. Registering every object you create also covers subtrees that were
/// detached along the way, which [`Parent::release`] on the root cannot
/// reach. It is enough to register the root of each tree and of each subtree
/// you detach and drop.
///
/// The graph also carries the [`Context`] whose placeholders its structures
/// and behaviors start on.
///
/// ```
/// use std::sync::Arc;
///
/// use hugtak_core::{node, structure, Graph, NodeRef, Parent, StructureRef};
///
/// #[node]
/// struct Class;
/// #[structure]
/// struct Method;
///
/// let graph = Graph::new();
/// let class: NodeRef = Class::new();
/// // Not attached under the root: keep it alive through the graph.
/// let create: StructureRef = Method::new(graph.context())?;
/// hugtak_core::set_structure_other(&create, &class)?;
/// class.attach(&create)?; // class -> create -> class
/// graph.add(&class);
///
/// let weak = Arc::downgrade(&class);
/// drop((class, create));
/// assert!(weak.upgrade().is_some()); // owned by the graph
/// drop(graph);
/// assert!(weak.upgrade().is_none()); // released and freed
/// # Ok::<(), hugtak_core::GraphError>(())
/// ```
pub struct Graph {
    context: Context,
    root: NodeRef,
    objects: Mutex<Vec<GraphObject>>,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    /// Creates an empty graph with a [`Root`] root and a new [`Context`].
    pub fn new() -> Self {
        Self::with_context(Context::new())
    }

    /// Creates an empty graph with a [`Root`] root, using an existing
    /// [`Context`].
    pub fn with_context(context: Context) -> Self {
        Self::with_context_and_root(context, Root::new())
    }

    /// Creates an empty graph under `root`, with a new [`Context`].
    pub fn with_root(root: NodeRef) -> Self {
        Self::with_context_and_root(Context::new(), root)
    }

    /// Creates an empty graph under `root`, using an existing [`Context`].
    pub fn with_context_and_root(context: Context, root: NodeRef) -> Self {
        Self {
            context,
            root,
            objects: Mutex::new(Vec::new()),
        }
    }

    /// The root of the graph. It is kept alive and released with the graph.
    pub fn root(&self) -> &NodeRef {
        &self.root
    }

    /// Renders the graph under its root as a tree; see [`print_graph`].
    pub fn print(&self) -> String {
        print_graph(&self.root)
    }

    /// The context whose placeholders this graph's relations start on.
    pub fn context(&self) -> &Context {
        &self.context
    }

    /// Keeps `object` alive until the graph is dropped, then releases it.
    ///
    /// Accepts a `NodeRef`, `StructureRef`, `BehaviorRef` or `RelationRef`.
    pub fn add<T>(&self, object: &T)
    where
        T: Clone + Into<GraphObject>,
    {
        self.objects
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(object.clone().into());
    }

    /// Number of objects registered with [`Graph::add`], not counting the
    /// root.
    pub fn len(&self) -> usize {
        self.objects
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Whether no object is registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Drop for Graph {
    fn drop(&mut self) {
        let objects = std::mem::take(
            self.objects
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for object in objects {
            release_subtree(object);
        }
        release_subtree(GraphObject::Node(self.root.clone()));
    }
}

/// Returns the node contained by `parent` with the same type and
/// [`label`](Node::label) as `node`, or attaches `node` under `parent` and
/// returns it.
///
/// This is how subtrees are merged: adding `Namespace(com)` twice under the
/// same parent gives one namespace. Only containing structures
/// ([`Structure::contains_other`]) are searched. `relation` builds the
/// structure that attaches a new node; it must be a containing structure
/// targeting the node it is given, or later calls will not find it.
///
/// ```
/// use hugtak_core::{contain, node, structure, Graph, NodeRef, StructureRef};
///
/// #[node(label = "Package({name})")]
/// struct Package {
///     name: String,
/// }
/// #[structure(contains)]
/// struct Member;
///
/// let graph = Graph::new();
/// let first = contain(graph.root(), Package::new("com".into()), Member::new_with_other)?;
/// let second = contain(graph.root(), Package::new("com".into()), Member::new_with_other)?;
/// assert!(std::sync::Arc::ptr_eq(&first, &second));
/// assert_eq!(graph.root().relations().read().unwrap().len(), 1);
/// # Ok::<(), hugtak_core::GraphError>(())
/// ```
pub fn contain<N, S, F>(parent: &NodeRef, node: Arc<N>, relation: F) -> Result<NodeRef, GraphError>
where
    N: Node,
    S: Structure,
    F: FnOnce(&NodeRef) -> Result<Arc<S>, GraphError>,
{
    let node: NodeRef = node;
    if let Some(existing) = find_contained(parent, node.as_ref())? {
        return Ok(existing);
    }
    let structure: StructureRef = relation(&node)?;
    debug_assert!(
        structure.contains_other(),
        "contain() needs a containing structure, marked #[structure(contains)]"
    );
    parent.attach(&structure)?;
    Ok(node)
}

/// Finds the node contained by `parent` with the same type and label as
/// `node`.
fn find_contained(parent: &NodeRef, node: &dyn Node) -> Result<Option<NodeRef>, GraphError> {
    let kind = Any::type_id(node.as_any());
    let label = node.label();
    let relations = parent
        .relations()
        .read()
        .map_err(|_| GraphError::LockPoisoned)?;
    for relation in relations.iter() {
        let RelationRef::Structure(structure) = relation else {
            continue;
        };
        if !structure.contains_other() {
            continue;
        }
        let target = structure
            .other()
            .read()
            .map_err(|_| GraphError::LockPoisoned)?
            .clone();
        if Any::type_id(target.as_any()) == kind && target.label() == label {
            return Ok(Some(target));
        }
    }
    Ok(None)
}

impl GraphObject {
    fn list(&self) -> &RelationList {
        match self {
            Self::Node(parent) => parent.relations(),
            Self::Structure(parent) => parent.children(),
            Self::Behavior(parent) => parent.children(),
        }
    }

    fn from_relation(relation: &RelationRef) -> Self {
        Self::from(relation.clone())
    }

    /// Address of the graph object, ignoring vtables.
    fn address(&self) -> *const () {
        match self {
            Self::Node(value) => Arc::as_ptr(value) as *const (),
            Self::Structure(value) => Arc::as_ptr(value) as *const (),
            Self::Behavior(value) => Arc::as_ptr(value) as *const (),
        }
    }

    /// The relations this object contains.
    fn children(&self) -> Result<Vec<Self>, GraphError> {
        Ok(self
            .list()
            .read()
            .map_err(|_| GraphError::LockPoisoned)?
            .iter()
            .map(Self::from_relation)
            .collect())
    }
}

/// Whether making `relation` a child of `parent` would make it its own
/// ancestor: `parent` is `relation` itself or one of its descendants.
///
/// Only parent-to-child links are followed. Cycles closed through `other`
/// targets are allowed (a method returning its own class, a reference to a
/// variable of the enclosing method, ...). A containment loop, on the other hand, would no
/// longer be a tree: walks and `release` would never end. The cost is bounded
/// by the size of the subtree under `relation`.
fn would_create_cycle(parent: &ParentRef, relation: &RelationRef) -> Result<bool, GraphError> {
    let Some(parent) = parent_children(parent) else {
        // A dropped parent is reported by `append_child`; the placeholder
        // root is never below a relation.
        return Ok(false);
    };
    let parent = parent.address();
    let mut pending = vec![GraphObject::from_relation(relation)];
    while let Some(object) = pending.pop() {
        if object.address() == parent {
            return Ok(true);
        }
        pending.extend(object.children()?);
    }
    Ok(false)
}

/// Empty every child list in the tree under `root` and clear the `parent`
/// slot of every relation in it. See [`Parent::release`].
///
/// Poisoned locks are recovered: a release must still happen after a panic.
fn release_subtree(root: GraphObject) {
    let _guard = mutation_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let mut pending = vec![root];
    while let Some(object) = pending.pop() {
        let children = std::mem::take(
            &mut *object
                .list()
                .write()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for child in children {
            *relation_parent(&child)
                .write()
                .unwrap_or_else(PoisonError::into_inner) = None;
            pending.push(GraphObject::from_relation(&child));
        }
    }
}

fn parent_children(parent: &ParentRef) -> Option<GraphObject> {
    match parent {
        ParentRef::Node(value) => value.upgrade().map(GraphObject::Node),
        ParentRef::Structure(value) => value.upgrade().map(GraphObject::Structure),
        ParentRef::Behavior(value) => value.upgrade().map(GraphObject::Behavior),
        ParentRef::PlaceholderRoot(_) => None,
    }
}

/// Whether `parent` is an ordinary parent that is no longer alive.
///
/// A relation whose parent was dropped is treated as detached: it can be
/// detached, attached or reparented without touching the dead parent. The
/// placeholder root of the shared `Unbound` sentinel is never "dropped", so
/// `Unbound` cannot be detached or reattached.
fn parent_is_dropped(parent: &ParentRef) -> bool {
    match parent {
        ParentRef::Node(value) => value.strong_count() == 0,
        ParentRef::Structure(value) => value.strong_count() == 0,
        ParentRef::Behavior(value) => value.strong_count() == 0,
        ParentRef::PlaceholderRoot(_) => false,
    }
}

fn append_child(parent: &ParentRef, relation: RelationRef) -> Result<(), GraphError> {
    let owner = parent_children(parent).ok_or(GraphError::ParentDropped)?;
    let mut list = owner.list().write().map_err(|_| GraphError::LockPoisoned)?;
    if list.iter().any(|entry| relation_ptr_eq(entry, &relation)) {
        return Err(GraphError::AlreadyAttached);
    }
    list.push(relation);
    Ok(())
}

fn remove_child(parent: &ParentRef, relation: &RelationRef) -> Result<(), GraphError> {
    let owner = parent_children(parent).ok_or(GraphError::ParentDropped)?;
    owner
        .list()
        .write()
        .map_err(|_| GraphError::LockPoisoned)?
        .retain(|entry| !relation_ptr_eq(entry, relation));
    Ok(())
}

/// Errors returned by graph mutations and traversals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    /// The relation already has a parent, or is already a child of this parent.
    AlreadyAttached,
    /// The relation has no parent.
    NotAttached,
    /// The parent is no longer alive.
    ParentDropped,
    /// A graph lock was poisoned by a panic while it was held.
    LockPoisoned,
    /// The parent is the relation itself or one of its descendants: the
    /// relation would become its own ancestor.
    Cycle,
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::AlreadyAttached => "relation is already attached to a parent",
            Self::NotAttached => "relation is not attached to a parent",
            Self::ParentDropped => "parent of the relation is no longer alive",
            Self::LockPoisoned => "graph lock is poisoned",
            Self::Cycle => "relation would become its own ancestor",
        })
    }
}

impl std::error::Error for GraphError {}

/// Attach a structure to a node. Parent-to-child ownership is strong.
#[deprecated(
    since = "0.1.0",
    note = "use `Parent::attach`: `parent.attach(&child)`"
)]
pub fn attach_structure(parent: &NodeRef, child: &StructureRef) -> Result<(), GraphError> {
    attach_relation(
        ParentRef::node(parent),
        RelationRef::Structure(child.clone()),
    )
}

/// Attach a relation as a child of a structure.
#[deprecated(
    since = "0.1.0",
    note = "use `Parent::attach`: `parent.attach(&child)`"
)]
pub fn attach_to_structure(parent: &StructureRef, child: RelationRef) -> Result<(), GraphError> {
    attach_relation(ParentRef::structure(parent), child)
}

/// Attach a relation as a child of a behavior.
#[deprecated(
    since = "0.1.0",
    note = "use `Parent::attach`: `parent.attach(&child)`"
)]
pub fn attach_to_behavior(parent: &BehaviorRef, child: RelationRef) -> Result<(), GraphError> {
    attach_relation(ParentRef::behavior(parent), child)
}

/// Attach a behavior directly to a node.
#[deprecated(
    since = "0.1.0",
    note = "use `Parent::attach`: `parent.attach(&child)`"
)]
pub fn attach_behavior(parent: &NodeRef, child: &BehaviorRef) -> Result<(), GraphError> {
    attach_relation(
        ParentRef::node(parent),
        RelationRef::Behavior(child.clone()),
    )
}

/// Anything that can own child relations: a node, a structure or a behavior.
///
/// Implemented for `NodeRef`, `StructureRef`, `BehaviorRef` and `ParentRef`.
/// Bring it into scope to call [`Parent::attach`] on any of them.
pub trait Parent {
    /// Returns a (weak) parent reference to `self`.
    fn to_parent_ref(&self) -> ParentRef;

    /// Attach a structure or behavior as a child of `self`.
    ///
    /// This replaces the deprecated `attach_structure`, `attach_behavior`,
    /// `attach_to_structure` and `attach_to_behavior` functions: the parent's
    /// `relations` (or `children`) list and the child's `parent` slot are
    /// updated together. Parent-to-child ownership is strong.
    ///
    /// ```
    /// use hugtak_core::{
    ///     behavior, node, structure, BehaviorRef, Context, GraphError, NodeRef, Parent,
    ///     StructureRef,
    /// };
    ///
    /// #[node]
    /// struct Person;
    /// #[structure]
    /// struct Car;
    /// #[behavior]
    /// struct Driving;
    ///
    /// let context = Context::new();
    /// let person: NodeRef = Person::new();
    /// let car: StructureRef = Car::new(&context)?;
    /// let driving: BehaviorRef = Driving::new_with_other(&car)?;
    ///
    /// person.attach(&car)?; // structure under a node
    /// car.attach(&driving)?; // behavior under the structure it targets
    ///
    /// // A relation cannot become its own ancestor.
    /// let trip: StructureRef = Car::new(&context)?;
    /// assert_eq!(trip.attach(&trip), Err(GraphError::Cycle));
    /// # Ok::<(), GraphError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// `AlreadyAttached` if the child already has a live parent (a child
    /// whose parent was dropped can be attached again), `Cycle` if `self` is
    /// the child or one of its descendants, `ParentDropped` if `self` is no
    /// longer alive, and `LockPoisoned` if a graph lock is poisoned. Cycles
    /// through `other` targets are allowed.
    fn attach<C>(&self, child: &C) -> Result<(), GraphError>
    where
        C: Relation + ?Sized,
    {
        attach_relation(self.to_parent_ref(), child.to_relation_ref())
    }

    /// Release the tree under `self`, so that it can be freed.
    ///
    /// Parent-to-child links and `other` targets are both strong, so a
    /// relation targeting something that contains it (a method returning its
    /// own class) forms a reference cycle that Rust never frees on its own.
    /// Every such cycle goes through a parent-to-child link: only relations
    /// have an `other`, and a node only reaches further through its children.
    /// `release` therefore empties every child list under `self` and clears
    /// the `parent` slot of every relation it detaches. `other` targets and
    /// `clients` are left untouched.
    ///
    /// Afterwards, everything under `self` is freed as soon as the caller
    /// drops its last handle to it. Relations the caller still holds remain
    /// valid, detached, and can be attached again. A subtree that was
    /// detached earlier is not reached: release it separately.
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use hugtak_core::{node, structure, NodeRef, Parent, StructureRef};
    ///
    /// #[node]
    /// struct Class;
    /// #[structure]
    /// struct Method;
    ///
    /// // `class MyType { MyType create() { ... } }`: class -> create -> class.
    /// let class: NodeRef = Class::new();
    /// let create: StructureRef = Method::new_with_other(&class)?;
    /// class.attach(&create)?;
    ///
    /// let weak = Arc::downgrade(&class);
    /// drop(create);
    /// class.release();
    /// drop(class);
    /// assert!(weak.upgrade().is_none());
    /// # Ok::<(), hugtak_core::GraphError>(())
    /// ```
    ///
    /// Poisoned graph locks are recovered rather than reported, so `release`
    /// cannot fail. Releasing a dropped parent does nothing.
    fn release(&self) {
        if let Some(root) = parent_children(&self.to_parent_ref()) {
            release_subtree(root);
        }
    }
}

impl Parent for NodeRef {
    fn to_parent_ref(&self) -> ParentRef {
        ParentRef::node(self)
    }
}

impl Parent for StructureRef {
    fn to_parent_ref(&self) -> ParentRef {
        ParentRef::structure(self)
    }
}

impl Parent for BehaviorRef {
    fn to_parent_ref(&self) -> ParentRef {
        ParentRef::behavior(self)
    }
}

impl Parent for ParentRef {
    fn to_parent_ref(&self) -> ParentRef {
        self.clone()
    }
}

/// Anything that can be attached as a child relation: a structure or a behavior.
///
/// Implemented for `StructureRef`, `BehaviorRef` and `RelationRef`, so
/// [`Parent::attach`] accepts any of them as the child. Bring it into scope
/// to call [`Relation::detach`] on any of them.
pub trait Relation {
    /// Returns an (owning) relation reference to `self`.
    fn to_relation_ref(&self) -> RelationRef;

    /// Detach `self` from its current parent.
    ///
    /// This is the method form of `detach_relation`: the parent's
    /// `relations` (or `children`) list and `self`'s `parent` slot are
    /// updated together. The relation stays alive as long as the caller
    /// holds a reference to it, and can be attached again afterwards.
    ///
    /// ```
    /// use hugtak_core::{node, structure, Context, NodeRef, Parent, Relation, StructureRef};
    ///
    /// #[node]
    /// struct Person;
    /// #[structure]
    /// struct Car;
    ///
    /// let context = Context::new();
    /// let person: NodeRef = Person::new();
    /// let car: StructureRef = Car::new(&context)?;
    ///
    /// person.attach(&car)?;
    /// car.detach()?;
    /// assert!(person.relations().read().unwrap().is_empty());
    /// # Ok::<(), hugtak_core::GraphError>(())
    /// ```
    ///
    /// If the parent was dropped while `self` was still alive, `detach` only
    /// clears `self`'s stale parent link.
    ///
    /// # Errors
    ///
    /// `NotAttached` if `self` has no parent, `ParentDropped` if `self` is the
    /// context-owned `Unbound` sentinel, and `LockPoisoned` if a graph lock is
    /// poisoned.
    fn detach(&self) -> Result<(), GraphError> {
        detach_relation(&self.to_relation_ref())
    }
}

impl Relation for StructureRef {
    fn to_relation_ref(&self) -> RelationRef {
        RelationRef::Structure(self.clone())
    }
}

impl Relation for BehaviorRef {
    fn to_relation_ref(&self) -> RelationRef {
        RelationRef::Behavior(self.clone())
    }
}

impl Relation for RelationRef {
    fn to_relation_ref(&self) -> RelationRef {
        self.clone()
    }
}

fn attach_relation(parent: ParentRef, relation: RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(&relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if current
        .as_ref()
        .is_some_and(|parent| !parent_is_dropped(parent))
    {
        return Err(GraphError::AlreadyAttached);
    }
    if would_create_cycle(&parent, &relation)? {
        return Err(GraphError::Cycle);
    }
    append_child(&parent, relation.clone())?;
    *current = Some(parent);
    Ok(())
}

/// Move an attached or unattached relation to a new parent while keeping both
/// parent/children sides consistent. The operation is serialized with all
/// other core graph mutations.
///
/// Returns `GraphError::Cycle`, leaving the relation where it was, if the new
/// parent is the relation itself or one of its descendants.
pub fn reparent_relation(parent: ParentRef, relation: RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(&relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if would_create_cycle(&parent, &relation)? {
        return Err(GraphError::Cycle);
    }
    let live_old_parent = current
        .as_ref()
        .filter(|old_parent| !parent_is_dropped(old_parent));
    if let Some(old_parent) = live_old_parent {
        remove_child(old_parent, &relation)?;
    }
    if let Err(error) = append_child(&parent, relation.clone()) {
        if let Some(old_parent) = live_old_parent {
            let _ = append_child(old_parent, relation.clone());
        }
        return Err(error);
    }
    *current = Some(parent);
    Ok(())
}

/// Detach a relation from its current parent. The relation remains alive for its caller.
///
/// If the parent was dropped while the relation was still alive, only the
/// relation's stale parent link is cleared.
pub fn detach_relation(relation: &RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    let parent = current.as_ref().ok_or(GraphError::NotAttached)?;
    if !parent_is_dropped(parent) {
        remove_child(parent, relation)?;
    }
    *current = None;
    Ok(())
}

fn remove_structure_client(target: &NodeRef, client: &StructureRef) -> Result<(), GraphError> {
    let weak = Arc::downgrade(client);
    target
        .clients()
        .write()
        .map_err(|_| GraphError::LockPoisoned)?
        .retain(|entry| !Weak::ptr_eq(entry, &weak));
    Ok(())
}

fn remove_behavior_client(target: &StructureRef, client: &BehaviorRef) -> Result<(), GraphError> {
    let weak = Arc::downgrade(client);
    target
        .clients()
        .write()
        .map_err(|_| GraphError::LockPoisoned)?
        .retain(|entry| !Weak::ptr_eq(entry, &weak));
    Ok(())
}

/// Change a structure's strongly owned target and keep `Node.clients` synchronized.
///
/// The caller must preserve an acyclic ownership graph: the target must not
/// already own the structure, directly or transitively.
pub fn set_structure_other(client: &StructureRef, target: &NodeRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let slot = client.other();
    let mut other = slot.write().map_err(|_| GraphError::LockPoisoned)?;
    let old = other.clone();
    remove_structure_client(&old, client)?;
    let mut clients = target
        .clients()
        .write()
        .map_err(|_| GraphError::LockPoisoned)?;
    if !clients
        .iter()
        .any(|entry| Weak::ptr_eq(entry, &Arc::downgrade(client)))
    {
        clients.push(Arc::downgrade(client));
    }
    *other = target.clone();
    Ok(())
}

/// Change a behavior's strongly owned target and keep `Structure.clients` synchronized.
///
/// The caller must preserve an acyclic ownership graph: the target structure
/// must not already own the behavior, directly or transitively.
pub fn set_behavior_other(client: &BehaviorRef, target: &StructureRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let slot = client.other();
    let mut other = slot.write().map_err(|_| GraphError::LockPoisoned)?;
    let old = other.clone();
    remove_behavior_client(&old, client)?;
    let mut clients = target
        .clients()
        .write()
        .map_err(|_| GraphError::LockPoisoned)?;
    if !clients
        .iter()
        .any(|entry| Weak::ptr_eq(entry, &Arc::downgrade(client)))
    {
        clients.push(Arc::downgrade(client));
    }
    *other = target.clone();
    Ok(())
}

/// Register a structure as a client of its target node (legacy convenience).
#[deprecated(
    since = "0.1.0",
    note = "use `set_structure_other`, which reports errors instead of ignoring them"
)]
pub fn register_structure_client(target: &NodeRef, client: &StructureRef) {
    let _ = set_structure_other(client, target);
}

/// Register a behavior as a client of its target structure (legacy convenience).
#[deprecated(
    since = "0.1.0",
    note = "use `set_behavior_other`, which reports errors instead of ignoring them"
)]
pub fn register_behavior_client(target: &StructureRef, client: &BehaviorRef) {
    let _ = set_behavior_other(client, target);
}

/// Support code for the attribute macros. Not part of the public API.
#[doc(hidden)]
pub mod __private {
    use std::sync::Arc;

    use crate::{BehaviorRef, GraphError, StructureRef};

    /// Registers a freshly created structure in its target's clients.
    ///
    /// Only for generated constructors: the structure must be new, hence not
    /// registered anywhere yet, which makes the duplicate scan unnecessary.
    pub fn register_new_structure(client: &StructureRef) -> Result<(), GraphError> {
        let _guard = crate::mutation_lock()
            .lock()
            .map_err(|_| GraphError::LockPoisoned)?;
        let target = client
            .other()
            .read()
            .map_err(|_| GraphError::LockPoisoned)?
            .clone();
        target
            .clients()
            .write()
            .map_err(|_| GraphError::LockPoisoned)?
            .push(Arc::downgrade(client));
        Ok(())
    }

    /// Registers a freshly created behavior in its target's clients.
    ///
    /// Only for generated constructors: the behavior must be new, hence not
    /// registered anywhere yet, which makes the duplicate scan unnecessary.
    pub fn register_new_behavior(client: &BehaviorRef) -> Result<(), GraphError> {
        let _guard = crate::mutation_lock()
            .lock()
            .map_err(|_| GraphError::LockPoisoned)?;
        let target = client
            .other()
            .read()
            .map_err(|_| GraphError::LockPoisoned)?
            .clone();
        target
            .clients()
            .write()
            .map_err(|_| GraphError::LockPoisoned)?
            .push(Arc::downgrade(client));
        Ok(())
    }
}

/// Remove dead weak client entries.
///
/// # Errors
///
/// `LockPoisoned` if the clients lock is poisoned.
pub fn prune_clients<T: ?Sized>(clients: &RwLock<Vec<Weak<T>>>) -> Result<(), GraphError> {
    clients
        .write()
        .map_err(|_| GraphError::LockPoisoned)?
        .retain(|client| client.strong_count() > 0);
    Ok(())
}
