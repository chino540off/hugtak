//! Helpers shared by the core integration tests.
//!
//! Each integration test crate uses a different subset of these helpers.
#![allow(dead_code)]

use std::sync::{Arc, Weak};

use hugtak_core::{
    behavior, node, set_behavior_other, set_structure_other, structure, Behavior, BehaviorRef,
    Context, Node, NodeRef, Parent, Structure, StructureRef,
};

#[node]
pub struct TestNode {
    pub name: &'static str,
}

#[structure]
pub struct TestStructure {
    pub name: &'static str,
}

#[behavior]
pub struct TestBehavior {
    pub name: &'static str,
}

pub fn make_node(name: &'static str) -> (Arc<TestNode>, NodeRef) {
    let value = TestNode::new(name);
    let reference: NodeRef = value.clone();
    (value, reference)
}

pub fn make_structure(name: &'static str, context: &Context) -> (Arc<TestStructure>, StructureRef) {
    let value = TestStructure::new(context, name).expect("create structure");
    let reference: StructureRef = value.clone();
    (value, reference)
}

pub fn make_behavior(name: &'static str, context: &Context) -> (Arc<TestBehavior>, BehaviorRef) {
    let value = TestBehavior::new(context, name).expect("create behavior");
    let reference: BehaviorRef = value.clone();
    (value, reference)
}

#[rstest::fixture]
pub fn context() -> Context {
    Context::new()
}

#[rstest::fixture]
pub fn test_node() -> (Arc<TestNode>, NodeRef) {
    make_node("node")
}

/// `class MyType { MyType create() { var ret = new MyType(); return ret; } }`
///
/// `create` (return type) and `ret` (declared type) target the class they are
/// contained in, and the `return ret` reference targets `ret`: cycles through
/// `other` that are only freed by a release.
///
/// ```text
/// MyType
/// └── create ──other──▶ MyType
///     ├── ret ──other──▶ MyType
///     └── return ret ──other──▶ ret
/// ```
pub struct MyType {
    pub class: NodeRef,
    pub create: StructureRef,
    pub ret: StructureRef,
    pub reference: BehaviorRef,
}

impl MyType {
    /// Builds and attaches the whole example.
    pub fn build(context: &Context) -> Self {
        let (_class, class) = make_node("MyType");
        let (_create, create) = make_structure("create", context);
        let (_ret, ret) = make_structure("ret", context);
        let (_reference, reference) = make_behavior("return ret", context);
        set_structure_other(&create, &class).unwrap();
        set_structure_other(&ret, &class).unwrap();
        set_behavior_other(&reference, &ret).unwrap();
        class.attach(&create).unwrap();
        create.attach(&ret).unwrap();
        create.attach(&reference).unwrap();
        Self {
            class,
            create,
            ret,
            reference,
        }
    }

    /// Weak handles to every object, to check what has been freed.
    pub fn downgrade(&self) -> WeakMyType {
        WeakMyType {
            class: Arc::downgrade(&self.class),
            create: Arc::downgrade(&self.create),
            ret: Arc::downgrade(&self.ret),
            reference: Arc::downgrade(&self.reference),
        }
    }

    /// Drops every handle but the class.
    pub fn into_class(self) -> NodeRef {
        self.class
    }
}

/// Weak handles to every object of a [`MyType`] example.
pub struct WeakMyType {
    pub class: Weak<dyn Node>,
    pub create: Weak<dyn Structure>,
    pub ret: Weak<dyn Structure>,
    pub reference: Weak<dyn Behavior>,
}

impl WeakMyType {
    /// Whether every object of the example has been freed.
    pub fn all_freed(&self) -> bool {
        self.class.upgrade().is_none()
            && self.create.upgrade().is_none()
            && self.ret.upgrade().is_none()
            && self.reference.upgrade().is_none()
    }
}
