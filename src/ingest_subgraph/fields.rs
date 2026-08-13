// Stub file - awaiting full `async_graphql_parser` AST migration
// Placeholder for field ingestion functions to pass compiler during migration

use super::*;

pub(super) fn ingest_fields(
    _ctx: &mut Context<'_>,
    _definition_id: DefinitionId,
    _fields: &[async_graphql_parser::Positioned<async_graphql_parser::types::FieldDefinition>],
    _parent_is_query_root_type: bool,
) {
    // Stubbed during migration to async_graphql_parser
}

pub(super) fn ingest_input_fields(
    _ctx: &mut Context<'_>,
    _parent_definition_id: DefinitionId,
    _fields: &[async_graphql_parser::Positioned<
        async_graphql_parser::types::InputValueDefinition,
    >],
) {
    // Stubbed during migration to async_graphql_parser
}

pub(super) fn ingest_extra_directive_arguments(
    _ctx: &mut Context<'_>,
    _directive_site: DirectiveSiteId,
    _arguments: &[(
        async_graphql_parser::Positioned<async_graphql_value::Name>,
        async_graphql_parser::Positioned<async_graphql_value::ConstValue>,
    )],
) -> Vec<(subgraphs::StringId, subgraphs::Value)> {
    // Stubbed during migration to async_graphql_parser
    Vec::new()
}
