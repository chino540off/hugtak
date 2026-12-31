//! A minimal Hugtak model: a person owns a car (a structure) whose target is
//! a car type (a node), and a driving behavior targets the car.
//!
//! Run with `cargo run -p hugtak-core --example model`.

// The model fields are illustrative and never read back.
#![allow(dead_code)]

use hugtak_core::{
    behavior, node, structure, BehaviorRef, GraphError, NodeRef, Parent, StructureRef,
};

#[node]
pub struct Person {
    pub name: String,
}

#[node]
pub struct CarType {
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

fn poisoned<T>(_: T) -> GraphError {
    GraphError::LockPoisoned
}

fn main() -> Result<(), GraphError> {
    // The macros inject the graph fields and generate these constructors.
    let person: NodeRef = Person::new("Ada".into());
    let car_type: NodeRef = CarType::new("Car".into());

    // When the target is known, create the relation pointing at it directly.
    let car: StructureRef = Car::new_with_other(&car_type, "Analytical Engine Motors".into())?;
    person.attach(&car)?;

    // `attach` (from the `Parent` trait) works on nodes, structures and behaviors.
    let driving: BehaviorRef = Driving::new_with_other(&car, 88.0)?;
    person.attach(&driving)?;

    let relations = person.relations().read().map_err(poisoned)?.len();
    let car_type_clients = car_type.clients().read().map_err(poisoned)?.len();
    let car_clients = car.clients().read().map_err(poisoned)?.len();
    println!(
        "person has {relations} relation(s); car type has {car_type_clients} client(s); \
         car has {car_clients} client(s)"
    );
    Ok(())
}
