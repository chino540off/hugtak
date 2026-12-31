//! Language front-ends for Hugtak.

#[cfg(feature = "java")]
pub mod java;

#[cfg(feature = "java")]
pub mod graph;

pub mod model;

#[cfg(feature = "java")]
pub mod utils;
