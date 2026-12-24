use hugtak_core::{behavior, node, structure, Context, ParentRef, RelationList, NodeRef};
use std::sync::{Arc, RwLock};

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

fn main() {
    let context = Context::new();

    // The macros add the graph fields and implement the corresponding traits.
    let person = Arc::new(Person {
        name: "Ada".into(),
        relations: RwLock::new(Vec::new()),
        clients: RwLock::new(Vec::new()),
    });
    let person_ref: NodeRef = person.clone();

    let car = Arc::new(Car {
        brand: "Analytical Engine Motors".into(),
        parent: ParentRef::node(&person_ref),
        children: RelationList::default(),
        other: Arc::downgrade(&context.undefined()),
        clients: RwLock::new(Vec::new()),
    });

    // In a complete graph API, construction and reverse-client registration
    // will be one atomic operation. This example shows the current primitives.
    let _car = car;
    let _missing_structure = context.unbound();
}
