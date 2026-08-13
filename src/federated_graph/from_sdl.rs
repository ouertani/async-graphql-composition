// Stubbed: async_graphql_parser AST types differ significantly from cynic_parser
// TODO: Full migration of from_sdl.rs

use crate::federated_graph::FederatedGraph;

pub struct DomainError(pub String);

impl std::fmt::Debug for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DomainError({:?})", self.0)
    }
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub(crate) fn from_sdl(_sdl: &str) -> Result<FederatedGraph, DomainError> {
    Err(DomainError(
        "from_sdl: stubbed - not yet migrated to async_graphql_parser".to_string(),
    ))
}
