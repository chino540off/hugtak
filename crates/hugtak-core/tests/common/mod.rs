//! Helpers shared by the core integration tests.
//!
//! Each integration test crate uses a different subset of these helpers.
#![allow(dead_code)]

use std::sync::Arc;

use hugtak_core::{behavior, node, structure, BehaviorRef, Context, NodeRef, StructureRef};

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
