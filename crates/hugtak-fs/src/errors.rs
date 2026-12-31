//! Errors shared by filesystem traversal backends.

use std::io;

use hugtak_core::GraphError;

/// Errors that can occur while building a filesystem graph.
#[derive(Debug)]
pub enum WalkError {
    Io(io::Error),
    #[cfg(feature = "git")]
    Git(git2::Error),
    Graph(GraphError),
}

impl std::fmt::Display for WalkError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "filesystem traversal failed: {error}"),
            #[cfg(feature = "git")]
            Self::Git(error) => write!(formatter, "Git repository traversal failed: {error}"),
            Self::Graph(error) => write!(formatter, "could not build Hugtak graph: {error}"),
        }
    }
}

impl std::error::Error for WalkError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            #[cfg(feature = "git")]
            Self::Git(error) => Some(error),
            Self::Graph(error) => Some(error),
        }
    }
}

impl From<io::Error> for WalkError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(feature = "git")]
impl From<git2::Error> for WalkError {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

impl From<GraphError> for WalkError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}
