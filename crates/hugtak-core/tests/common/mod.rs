//! Helpers shared by the core integration tests.
//!
//! Each integration test crate uses a different subset of these helpers.
#![allow(dead_code)]

use std::sync::{Arc, RwLock};

use hugtak_core::{behavior, node, structure, BehaviorRef, Context, NodeRef, StructureRef};

#[node]
pub struct TestNode {
    name: &'static str,
}

#[structure]
pub struct TestStructure {
    name: &'static str,
}

#[behavior]
pub struct TestBehavior {
    name: &'static str,
}

pub fn make_node(name: &'static str) -> (Arc<TestNode>, NodeRef) {
    let value = Arc::new(TestNode {
        name,
        relations: RwLock::new(Vec::new()),
        clients: RwLock::new(Vec::new()),
    });
    let reference: NodeRef = value.clone();
    (value, reference)
}

pub fn make_structure(name: &'static str, context: &Context) -> (Arc<TestStructure>, StructureRef) {
    let undefined = context.undefined();
    let value = Arc::new(TestStructure {
        name,
        parent: RwLock::new(None),
        children: RwLock::new(Vec::new()),
        other: RwLock::new(undefined),
        clients: RwLock::new(Vec::new()),
    });
    let reference: StructureRef = value.clone();
    (value, reference)
}

pub fn make_behavior(name: &'static str, context: &Context) -> (Arc<TestBehavior>, BehaviorRef) {
    let unbound = context.unbound();
    let value = Arc::new(TestBehavior {
        name,
        parent: RwLock::new(None),
        children: RwLock::new(Vec::new()),
        other: RwLock::new(unbound.clone()),
    });
    let reference: BehaviorRef = value.clone();
    hugtak_core::set_behavior_other(&reference, &unbound).expect("register behavior with Unbound");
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
