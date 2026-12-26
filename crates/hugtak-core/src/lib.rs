//! Hugtak's foundational typed graph model.
//!
//! This is an initial architecture draft. The graph deliberately uses direct
//! typed references rather than numeric identifiers.

extern crate self as hugtak_core;

use std::any::Any;
use std::sync::{Arc, Mutex, OnceLock, RwLock, Weak};

pub use hugtak_core_macros::{behavior, node, structure};

pub mod visitor;
pub use visitor::{walk_behavior, walk_node, walk_structure, Visitable, Visitor};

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
}

pub trait Structure: Visitable + Any + Send + Sync {
    fn parent(&self) -> &RwLock<Option<ParentRef>>;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &RwLock<WeakNodeRef>;
    fn clients(&self) -> &StructureClients;
    fn as_any(&self) -> &dyn Any;
}

pub trait Behavior: Visitable + Any + Send + Sync {
    fn parent(&self) -> &RwLock<Option<ParentRef>>;
    fn children(&self) -> &RelationList;
    fn other(&self) -> &RwLock<WeakStructureRef>;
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
    other: RwLock<WeakNodeRef>,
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
    fn other(&self) -> &RwLock<WeakNodeRef> {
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
/// owning graph/application; `other` and `clients` links are non-owning.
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
            other: RwLock::new(Arc::downgrade(&undefined_ref)),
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

    pub fn undefined(&self) -> NodeRef {
        self.inner.undefined.clone()
    }
    pub fn unbound(&self) -> StructureRef {
        self.inner.unbound.clone()
    }

    pub fn is_undefined(&self, node: &dyn Node) -> bool {
        node.as_any().is::<Undefined>()
    }

    pub fn is_unbound(&self, structure: &dyn Structure) -> bool {
        structure.as_any().is::<Unbound>()
    }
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

enum ParentChildren {
    Node(NodeRef),
    Structure(StructureRef),
    Behavior(BehaviorRef),
}

impl ParentChildren {
    fn list(&self) -> &RelationList {
        match self {
            Self::Node(parent) => parent.relations(),
            Self::Structure(parent) => parent.children(),
            Self::Behavior(parent) => parent.children(),
        }
    }
}

fn parent_children(parent: &ParentRef) -> Option<ParentChildren> {
    match parent {
        ParentRef::Node(value) => value.upgrade().map(ParentChildren::Node),
        ParentRef::Structure(value) => value.upgrade().map(ParentChildren::Structure),
        ParentRef::Behavior(value) => value.upgrade().map(ParentChildren::Behavior),
        ParentRef::PlaceholderRoot(_) => None,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    AlreadyAttached,
    NotAttached,
    ParentDropped,
    LockPoisoned,
}

/// Attach a structure to a node. Parent-to-child ownership is strong.
pub fn attach_structure(parent: &NodeRef, child: &StructureRef) -> Result<(), GraphError> {
    attach_relation(
        ParentRef::node(parent),
        RelationRef::Structure(child.clone()),
    )
}

/// Attach a relation as a child of a structure.
pub fn attach_to_structure(parent: &StructureRef, child: RelationRef) -> Result<(), GraphError> {
    attach_relation(ParentRef::structure(parent), child)
}

/// Attach a relation as a child of a behavior.
pub fn attach_to_behavior(parent: &BehaviorRef, child: RelationRef) -> Result<(), GraphError> {
    attach_relation(ParentRef::behavior(parent), child)
}

/// Attach a behavior directly to a node.
pub fn attach_behavior(parent: &NodeRef, child: &BehaviorRef) -> Result<(), GraphError> {
    attach_relation(
        ParentRef::node(parent),
        RelationRef::Behavior(child.clone()),
    )
}

fn attach_relation(parent: ParentRef, relation: RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(&relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if current.is_some() {
        return Err(GraphError::AlreadyAttached);
    }
    append_child(&parent, relation.clone())?;
    *current = Some(parent);
    Ok(())
}

/// Move an attached or unattached relation to a new parent while keeping both
/// parent/children sides consistent. The operation is serialized with all
/// other core graph mutations.
pub fn reparent_relation(parent: ParentRef, relation: RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(&relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if let Some(old_parent) = current.as_ref() {
        remove_child(old_parent, &relation)?;
    }
    if let Err(error) = append_child(&parent, relation.clone()) {
        if let Some(old_parent) = current.as_ref() {
            let _ = append_child(old_parent, relation.clone());
        }
        return Err(error);
    }
    *current = Some(parent);
    Ok(())
}

/// Detach a relation from its current parent. The relation remains alive for its caller.
pub fn detach_relation(relation: &RelationRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let parent_slot = relation_parent(relation);
    let mut current = parent_slot.write().map_err(|_| GraphError::LockPoisoned)?;
    let parent = current.as_ref().ok_or(GraphError::NotAttached)?;
    remove_child(parent, relation)?;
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

/// Change a structure's target and keep `Node.clients` synchronized.
pub fn set_structure_other(client: &StructureRef, target: &NodeRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let slot = client.other();
    let mut other = slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if let Some(old) = other.upgrade() {
        remove_structure_client(&old, client)?;
    }
    let weak = Arc::downgrade(target);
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
    *other = weak;
    Ok(())
}

/// Change a behavior's target and keep `Structure.clients` synchronized.
pub fn set_behavior_other(client: &BehaviorRef, target: &StructureRef) -> Result<(), GraphError> {
    let _guard = mutation_lock()
        .lock()
        .map_err(|_| GraphError::LockPoisoned)?;
    let slot = client.other();
    let mut other = slot.write().map_err(|_| GraphError::LockPoisoned)?;
    if let Some(old) = other.upgrade() {
        remove_behavior_client(&old, client)?;
    }
    let weak = Arc::downgrade(target);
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
    *other = weak;
    Ok(())
}

/// Register a structure as a client of its target node (legacy convenience).
pub fn register_structure_client(target: &NodeRef, client: &StructureRef) {
    let _ = set_structure_other(client, target);
}

/// Register a behavior as a client of its target structure (legacy convenience).
pub fn register_behavior_client(target: &StructureRef, client: &BehaviorRef) {
    let _ = set_behavior_other(client, target);
}

/// Remove dead weak client entries.
pub fn prune_clients<T: ?Sized>(clients: &RwLock<Vec<Weak<T>>>) {
    clients
        .write()
        .expect("clients lock poisoned")
        .retain(|client| client.strong_count() > 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{behavior, node, structure};

    #[node]
    struct TestNode {
        name: String,
    }

    #[structure]
    struct TestStructure {
        name: String,
    }

    #[behavior]
    struct TestBehavior {
        name: String,
    }

    #[test]
    fn attachment_works_for_each_parent_kind() {
        let context = Context::new();
        let undefined = context.undefined();
        let unbound = context.unbound();

        let node = Arc::new(TestNode {
            name: "root".into(),
            relations: RwLock::new(vec![]),
            clients: RwLock::new(vec![]),
        });
        let node_ref: NodeRef = node.clone();

        let structure = Arc::new(TestStructure {
            name: "structure".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&undefined)),
            clients: RwLock::new(vec![]),
        });
        let structure_ref: StructureRef = structure.clone();

        let behavior = Arc::new(TestBehavior {
            name: "behavior".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&unbound)),
        });
        let behavior_ref: BehaviorRef = behavior.clone();

        let nested_behavior = Arc::new(TestBehavior {
            name: "nested behavior".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&unbound)),
        });
        let nested_behavior_ref: BehaviorRef = nested_behavior.clone();

        let nested_structure = Arc::new(TestStructure {
            name: "nested structure".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&undefined)),
            clients: RwLock::new(vec![]),
        });
        let nested_structure_ref: StructureRef = nested_structure.clone();

        attach_structure(&node_ref, &structure_ref).unwrap();
        attach_behavior(&node_ref, &behavior_ref).unwrap();
        attach_to_structure(
            &structure_ref,
            RelationRef::Behavior(nested_behavior_ref.clone()),
        )
        .unwrap();
        attach_to_behavior(
            &behavior_ref,
            RelationRef::Structure(nested_structure_ref.clone()),
        )
        .unwrap();

        assert_eq!(node_ref.relations().read().unwrap().len(), 2);
        assert_eq!(structure_ref.children().read().unwrap().len(), 1);
        assert_eq!(behavior_ref.children().read().unwrap().len(), 1);
        assert!(nested_behavior_ref.parent().read().unwrap().is_some());
        assert!(nested_structure_ref.parent().read().unwrap().is_some());

        detach_relation(&RelationRef::Behavior(nested_behavior_ref)).unwrap();
        detach_relation(&RelationRef::Structure(nested_structure_ref)).unwrap();
        detach_relation(&RelationRef::Structure(structure_ref)).unwrap();
        detach_relation(&RelationRef::Behavior(behavior_ref)).unwrap();

        assert!(node_ref.relations().read().unwrap().is_empty());
    }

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
    fn attaching_updates_parent_and_children() {
        let n = Arc::new(TestNode {
            name: "n".into(),
            relations: RwLock::new(vec![]),
            clients: RwLock::new(vec![]),
        });
        let nr: NodeRef = n.clone();
        let ctx = Context::new();
        let s = Arc::new(TestStructure {
            name: "s".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&ctx.undefined())),
            clients: RwLock::new(vec![]),
        });
        let sr: StructureRef = s.clone();
        attach_structure(&nr, &sr).unwrap();
        assert_eq!(nr.relations().read().unwrap().len(), 1);
        assert!(sr.parent().read().unwrap().is_some());
        assert_eq!(attach_structure(&nr, &sr), Err(GraphError::AlreadyAttached));
        detach_relation(&RelationRef::Structure(sr.clone())).unwrap();
        assert!(nr.relations().read().unwrap().is_empty());
        assert!(sr.parent().read().unwrap().is_none());
    }

    #[test]
    fn changing_other_keeps_clients_in_sync() {
        let make_node = || {
            Arc::new(TestNode {
                name: "n".into(),
                relations: RwLock::new(vec![]),
                clients: RwLock::new(vec![]),
            })
        };
        let a = make_node();
        let b = make_node();
        let ar: NodeRef = a.clone();
        let br: NodeRef = b.clone();
        let ctx = Context::new();
        let s = Arc::new(TestStructure {
            name: "s".into(),
            parent: RwLock::new(None),
            children: RwLock::new(vec![]),
            other: RwLock::new(Arc::downgrade(&ctx.undefined())),
            clients: RwLock::new(vec![]),
        });
        let sr: StructureRef = s.clone();
        set_structure_other(&sr, &ar).unwrap();
        assert_eq!(ar.clients().read().unwrap().len(), 1);
        set_structure_other(&sr, &br).unwrap();
        assert!(ar.clients().read().unwrap().is_empty());
        assert_eq!(br.clients().read().unwrap().len(), 1);
        assert!(sr
            .other()
            .read()
            .unwrap()
            .upgrade()
            .is_some_and(|v| Arc::ptr_eq(&v, &br)));
    }

    #[test]
    fn unbound_targets_undefined() {
        let context = Context::new();
        let unbound = context.unbound();
        let target = unbound
            .other()
            .read()
            .unwrap()
            .upgrade()
            .expect("context owns Undefined");
        assert!(context.is_undefined(target.as_ref()));
    }
}
