//! A minimal Hugtak model: a person owns a car (a structure) whose target is
//! a car type (a node), and a driving behavior targets the car.
//!
//! Run with `cargo run -p hugtak-core --example model`.

// The model fields are illustrative and never read back.
#![allow(dead_code)]

use hugtak_core::{
    attach_behavior, attach_structure, behavior, node, set_behavior_other, set_structure_other,
    structure, BehaviorRef, Context, GraphError, NodeRef, StructureRef,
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
    let context = Context::new();

    // The macros inject the graph fields and generate these constructors.
    let person: NodeRef = Person::new("Ada".into());
    let car_type: NodeRef = CarType::new("Car".into());

    // A new structure targets `Undefined` until it is retargeted.
    let car: StructureRef = Car::new(&context, "Analytical Engine Motors".into())?;
    attach_structure(&person, &car)?;
    set_structure_other(&car, &car_type)?;

    // A new behavior targets `Unbound` until it is retargeted.
    let driving: BehaviorRef = Driving::new(&context, 88.0)?;
    attach_behavior(&person, &driving)?;
    set_behavior_other(&driving, &car)?;

    let relations = person.relations().read().map_err(poisoned)?.len();
    let car_type_clients = car_type.clients().read().map_err(poisoned)?.len();
    let car_clients = car.clients().read().map_err(poisoned)?.len();
    println!(
        "person has {relations} relation(s); car type has {car_type_clients} client(s); \
         car has {car_clients} client(s)"
    );
    Ok(())
}
