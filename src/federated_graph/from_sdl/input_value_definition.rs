use super::*;

pub(super) fn convert_input_value_definition<'a>(
    input_value_definition: ast::InputValueDefinition,
    state: &mut State<'a>,
) -> Result<InputValueDefinition, DomainError> {
    let name = state.insert_string(&input_value_definition.name.node);
    let r#type = state.field_type(&input_value_definition.ty.node)?;
    let directives = collect_input_value_directives(&input_value_definition.directives, state)?;
    let description = input_value_definition
        .description
        .map(|d| state.insert_string(&*d.node));
    let default = input_value_definition
        .default_value
        .map(|d| state.insert_value(d.node, r#type.definition.as_enum()));

    Ok(InputValueDefinition {
        name,
        r#type,
        directives,
        description,
        default,
    })
}

pub(super) fn ingest_input_value_definition<'a>(
    input_value_definition: ast::InputValueDefinition,
    state: &mut State<'a>,
) -> Result<InputValueDefinitionId, DomainError> {
    let input_value_definition = convert_input_value_definition(input_value_definition, state)?;
    let id = state
        .graph
        .push_input_value_definition(input_value_definition);

    Ok(id)
}
