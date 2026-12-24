//! Hugtak's foundational typed graph model.
//!
//! This is an initial architecture draft. The graph deliberately uses direct
//! typed references rather than numeric identifiers.

extern crate self as hugtak_core;

use std::any::Any;
use std::sync::{Arc, RwLock, Weak};

pub use hugtak_macros::{behavior, node, structure};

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

pub trait Node: Any + Send + Sync {
    fn relations(&self) -> &RelationList;
    fn clients(&self) -> &NodeClients;
    fn as_any(&self) -> &dyn Any;
}

pub trait Structure: Any + Send + Sync {
    fn parent(&self) -> &ParentRef;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &WeakNodeRef;
    fn clients(&self) -> &StructureClients;
    fn as_any(&self) -> &dyn Any;
}

pub trait Behavior: Any + Send + Sync {
    fn parent(&self) -> &ParentRef;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &WeakStructureRef;
    fn as_any(&self) -> &dyn Any;
}

/// Internal ownership anchor for the shared `Unbound` sentinel.
#[derive(Default)]
pub struct PlaceholderRoot;

/// The unique missing-node sentinel for one `Context`.
pub struct Undefined {
    relations: RelationList,
    clients: NodeClients,
}

impl Node for Undefined {
    fn relations(&self) -> &RelationList { &self.relations }
    fn clients(&self) -> &NodeClients { &self.clients }
    fn as_any(&self) -> &dyn Any { self }
}

/// The unique missing-structure sentinel for one `Context`.
///
/// It is context-owned rather than parent-owned, because it is intentionally
/// shared by any number of behaviors whose target has not been bound yet.
pub struct Unbound {
    parent: ParentRef,
    children: RelationList,
    other: WeakNodeRef,
    clients: StructureClients,
}

impl Structure for Unbound {
    fn parent(&self) -> &ParentRef { &self.parent }
    fn children(&self) -> &RelationList { &self.children }
    fn other(&self) -> &WeakNodeRef { &self.other }
    fn clients(&self) -> &StructureClients { &self.clients }
    fn as_any(&self) -> &dyn Any { self }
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
/// owning graph/application; `other` and `clients` links are non-owning.
#[derive(Clone)]
pub struct Context {
    inner: Arc<ContextInner>,
}

impl Default for Context {
    fn default() -> Self { Self::new() }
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
            parent: ParentRef::PlaceholderRoot(Arc::downgrade(&root)),
            children: RwLock::new(Vec::new()),
            other: Arc::downgrade(&undefined_ref),
            clients: RwLock::new(Vec::new()),
        });
        Self {
            inner: Arc::new(ContextInner {
                _placeholder_root: root,
                undefined,
                unbound,
            }),
        }
    }

    pub fn undefined(&self) -> NodeRef { self.inner.undefined.clone() }
    pub fn unbound(&self) -> StructureRef { self.inner.unbound.clone() }

    pub fn is_undefined(&self, node: &dyn Node) -> bool {
        node.as_any().is::<Undefined>()
    }

    pub fn is_unbound(&self, structure: &dyn Structure) -> bool {
        structure.as_any().is::<Unbound>()
    }
}

/// Register a structure as a client of its target node.
///
/// Call this together with assigning the structure's `other` field. The
/// mutation of both sides should be wrapped in a higher-level graph operation
/// when concurrent graph mutation is introduced.
pub fn register_structure_client(target: &NodeRef, client: &StructureRef) {
    let mut clients = target.clients().write().expect("node clients lock poisoned");
    let client_weak = Arc::downgrade(client);
    if !clients.iter().any(|existing| Weak::ptr_eq(existing, &client_weak)) {
        clients.push(client_weak);
    }
}

/// Register a behavior as a client of its target structure.
pub fn register_behavior_client(target: &StructureRef, client: &BehaviorRef) {
    let mut clients = target.clients().write().expect("structure clients lock poisoned");
    let client_weak = Arc::downgrade(client);
    if !clients.iter().any(|existing| Weak::ptr_eq(existing, &client_weak)) {
        clients.push(client_weak);
    }
}

/// Remove dead weak client entries. This does not change any `other` field.
pub fn prune_clients<T: ?Sized>(clients: &RwLock<Vec<Weak<T>>>) {
    clients.write().expect("clients lock poisoned").retain(|client| client.strong_count() > 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_exposes_one_shared_undefined_and_unbound() {
        let context = Context::new();
        let undefined_a = context.undefined();
        let undefined_b = context.undefined();
        let unbound_a = context.unbound();
        let unbound_b = context.unbound();
        assert!(Arc::ptr_eq(&undefined_a, &undefined_b));
        assert!(Arc::ptr_eq(&unbound_a, &unbound_b));
        assert!(context.is_undefined(undefined_a.as_ref()));
        assert!(context.is_unbound(unbound_a.as_ref()));
    }

    #[test]
    fn unbound_targets_undefined() {
        let context = Context::new();
        let unbound = context.unbound();
        let target = unbound.other().upgrade().expect("context owns Undefined");
        assert!(context.is_undefined(target.as_ref()));
    }
}
