use super::*;

impl Context<'_> {
    pub(crate) fn ingest_extra_directive_arguments(
        &mut self,
        arguments: &[(
            async_graphql_parser::Positioned<async_graphql_value::Name>,
            async_graphql_parser::Positioned<ConstValue>,
        )],
    ) -> Vec<(subgraphs::StringId, subgraphs::Value)> {
        arguments
            .iter()
            .map(|(arg_name, arg_value)| {
                (
                    self.subgraphs.strings.intern(&*arg_name.node),
                    ast_value_to_subgraph_value(arg_value.node.clone(), self.subgraphs),
                )
            })
            .collect()
    }
}
