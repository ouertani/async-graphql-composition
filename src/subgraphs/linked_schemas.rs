use super::*;

/// Schemas linked with `@link`.
#[derive(Default)]
pub(crate) struct LinkedSchemas {
    pub(super) schemas: Vec<LinkedSchemaRecord>,
    namespaces: HashMap<(SubgraphId, StringId), LinkedSchemaId>,
    /// Directives that have been `@import`ed, and can be used with their unqualified, maybe aliased name.
    pub(super) definitions: Vec<LinkedDefinitionRecord>,
    imported_definitions_by_name: HashMap<(SubgraphId, StringId), LinkedDefinitionId>,
}

/// A schema imported with `@link`.
pub(crate) struct LinkedSchemaRecord {
    /// The subgraph where the schema is @link'ed (imported).
    pub(crate) subgraph_id: SubgraphId,
    /// See [LinkedSchemaType]
    pub(crate) linked_schema_type: LinkedSchemaType,
    /// The url of the schema.
    pub(crate) url: StringId,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LinkedSchemaType {
    FederationSpec(FederationSpec),
    Other,
}

/// A definition from a schema imported with `@link`.
pub(crate) struct LinkedDefinitionRecord {
    pub(crate) linked_schema_id: LinkedSchemaId,
    pub(crate) original_name: StringId,
}

pub(crate) type LinkedSchema<'a> = View<'a, LinkedSchemaId, LinkedSchemaRecord>;

impl Subgraphs {
    pub(crate) fn iter_linked_schemas(&self) -> impl ExactSizeIterator<Item = LinkedSchema<'_>> {
        self.linked_schemas
            .schemas
            .iter()
            .enumerate()
            .map(|(idx, record)| View {
                id: idx.into(),
                record,
            })
    }

    pub(crate) fn get_linked_schema(
        &self,
        subgraph_id: SubgraphId,
        namespace: StringId,
    ) -> Option<LinkedSchemaId> {
        self.linked_schemas
            .namespaces
            .get(&(subgraph_id, namespace))
            .copied()
    }

    pub(crate) fn get_imported_definition(
        &self,
        subgraph_id: SubgraphId,
        name: StringId,
    ) -> Option<LinkedDefinitionId> {
        self.linked_schemas
            .imported_definitions_by_name
            .get(&(subgraph_id, name))
            .copied()
    }
}
