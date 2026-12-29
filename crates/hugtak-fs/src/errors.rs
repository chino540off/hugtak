//! Errors shared by filesystem traversal backends.

use std::io;

use hugtak_core::GraphError;

/// Errors that can occur while building a filesystem graph.
#[derive(Debug)]
pub enum WalkError {
    Io(io::Error),
    Graph(GraphError),
}

impl std::fmt::Display for WalkError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "filesystem traversal failed: {error}"),
            Self::Graph(error) => write!(formatter, "could not build Hugtak graph: {error:?}"),
        }
    }
}

impl std::error::Error for WalkError {}

impl From<io::Error> for WalkError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<GraphError> for WalkError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}
