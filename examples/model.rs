use hugtak_core::{behavior, node, structure, Context, NodeRef, RelationList, attach_structure, set_structure_other};
use std::sync::{Arc, RwLock};

#[node]
pub struct Person {
    pub name: String,
}

#[structure]
pub struct Car {
    pub brand: String,
}

#[node]
pub struct CarType {
    pub name: String,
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

    let car_type = Arc::new(CarType {
        name: "Car".into(),
        relations: RwLock::new(Vec::new()),
        clients: RwLock::new(Vec::new()),
    });
    let car_type_ref: NodeRef = car_type.clone();

    let car = Arc::new(Car {
        brand: "Analytical Engine Motors".into(),
        parent: std::sync::RwLock::new(None),
        children: RelationList::default(),
        other: std::sync::RwLock::new(context.undefined()),
        clients: RwLock::new(Vec::new()),
    });

    let car_ref: hugtak_core::StructureRef = car.clone();
    attach_structure(&person_ref, &car_ref).expect("attach car to person");
    set_structure_other(&car_ref, &car_type_ref).expect("synchronize target and clients");
    let _car = car;
    let _missing_structure = context.unbound();
}
