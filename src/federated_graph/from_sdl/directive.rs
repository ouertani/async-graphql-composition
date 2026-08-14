use super::*;
use crate::federated_graph::from_sdl::directive_helpers as dh;
use crate::federated_graph::from_sdl::value::IntoJson;
use async_graphql_parser::{Positioned, types::ConstDirective as AstDirective};
use async_graphql_value::ConstValue as CVal;
use std::str::FromStr;

pub(super) fn collect_definition_directives<'a>(
    definition_id: Definition,
    directives: &[Positioned<AstDirective>],
    state: &mut State<'a>,
) -> Result<Vec<Directive>, DomainError> {
    let mut out = Vec::new();
    for directive in directives {
        match directive.node.name.node.as_str() {
            "join__type" => {
                out.push(parse_join_type_directive(
                    definition_id,
                    &directive.node,
                    state,
                )?);
            }
            "join__implements" => out.push(parse_join_implements(&directive.node, state)?),
            "join__unionMember" => out.push(parse_join_union_member(&directive.node, state)?),
            _ => out.extend(parse_common_directives(&directive.node, state)?),
        }
    }
    Ok(out)
}

pub(super) fn collect_field_directives<'a>(
    parent_id: Definition,
    field_id: FieldId,
    directives: &[Positioned<AstDirective>],
    state: &mut State<'a>,
) -> Result<Vec<Directive>, DomainError> {
    let mut out = Vec::new();
    for directive in directives {
        match directive.node.name.node.as_str() {
            "join__field" => {
                out.extend(parse_join_field_directive(
                    parent_id,
                    field_id,
                    &directive.node,
                    state,
                )?);
            }
            "listSize" => {
                out.extend(parse_list_size_directive(field_id, &directive.node, state)?);
            }
            _ => out.extend(parse_common_directives(&directive.node, state)?),
        }
    }
    Ok(out)
}

pub(super) fn collect_input_value_directives<'a>(
    directives: &[Positioned<AstDirective>],
    state: &mut State<'a>,
) -> Result<Vec<Directive>, DomainError> {
    directives
        .iter()
        .filter_map(|directive| parse_common_directives(&directive.node, state).transpose())
        .collect()
}

pub(super) fn collect_enum_value_directives<'a>(
    directives: &[Positioned<AstDirective>],
    state: &mut State<'a>,
) -> Result<Vec<Directive>, DomainError> {
    directives
        .iter()
        .filter_map(|directive| parse_common_directives(&directive.node, state).transpose())
        .collect()
}

enum ExprOrSelection {
    Expr(Directive),
    Selection(Vec<(FieldId, Vec<(InputValueDefinitionId, Value)>)>),
}

impl ExprOrSelection {
    fn selections(self) -> Option<Vec<(FieldId, Vec<(InputValueDefinitionId, Value)>)>> {
        match self {
            ExprOrSelection::Selection(fields) => Some(fields),
            ExprOrSelection::Expr(_) => None,
        }
    }

    fn directives(self) -> Option<Directive> {
        match self {
            ExprOrSelection::Expr(d) => Some(d),
            ExprOrSelection::Selection(_) => None,
        }
    }
}

fn parse_common_directives<'a>(
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Option<Directive>, DomainError> {
    match directive.name.node.as_str() {
        "inaccessible" => Ok(Some(Directive::Inaccessible)),
        "deprecated" => Ok(Some(parse_deprecated(directive, state))),
        "requiresScopes" => Ok(parse_requires_scopes(directive, state)),
        "policy" => Ok(parse_policy(directive, state)),
        "authenticated" => Ok(Some(Directive::Authenticated)),
        "cost" => {
            let weight = parse_cost_weight(directive, state)?;
            Ok(Some(Directive::Cost {
                weight: weight as i32,
            }))
        }
        EXTENSION_DIRECTIVE_DIRECTIVE if state.extensions_loaded => {
            parse_extension_directive(directive, state).map(Some)
        }
        _ => Ok(Some(parse_other(directive, state))),
    }
}

fn parse_join_implements<'a>(
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Directive, DomainError> {
    let Some(graph) = dh::get_argument(directive, "graph") else {
        let error = DomainError("Missing graph argument in join__implements directive".to_owned());
        return Err(error);
    };
    let Some(graph_name) = dh::extract_enum_name(graph) else {
        return Err(DomainError(
            "graph argument must be an enum value".to_owned(),
        ));
    };
    let Some(interface) = dh::get_argument(directive, "interface") else {
        let error =
            DomainError("Missing interface argument in join__implements directive".to_owned());
        return Err(error);
    };
    let Some(interface_name) = dh::extract_str(interface) else {
        return Err(DomainError(
            "interface argument must be a string".to_owned(),
        ));
    };

    let Some(subgraph_id) = state.graph_by_enum_str.get(graph_name).copied() else {
        let error = DomainError("Unknown graph in join__implements directive".to_owned());
        return Err(error);
    };

    let Some(&Definition::Interface(interface_id)) = state.definition_names.get(interface_name)
    else {
        return Err(DomainError(
            "Broken invariant: join__implements points to a non-interface type".to_owned(),
        ));
    };

    Ok(Directive::JoinImplements(JoinImplementsDirective {
        subgraph_id,
        interface_id,
    }))
}

fn parse_join_union_member<'a>(
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Directive, DomainError> {
    let Some(graph) = dh::get_argument(directive, "graph").and_then(|a| dh::extract_enum_name(a))
    else {
        let error = DomainError("Missing graph argument in join__unionMember directive".to_owned());
        return Err(error);
    };
    let Some(member) = dh::get_argument(directive, "member").and_then(|a| dh::extract_str(a))
    else {
        let error =
            DomainError("Missing member argument in join__unionMember directive".to_owned());
        return Err(error);
    };
    let Some(subgraph_id) = state.graph_by_enum_str.get(graph).copied() else {
        let error = DomainError("Unknown graph in join__unionMember directive".to_owned());
        return Err(error);
    };
    let Some(&Definition::Object(object_id)) = state.definition_names.get(member) else {
        return Err(DomainError(
            "Broken invariant: join__unionMember points to a non-existing type".to_owned(),
        ));
    };

    Ok(Directive::JoinUnionMember(JoinUnionMemberDirective {
        subgraph_id,
        object_id,
    }))
}

fn parse_deprecated<'a>(directive: &AstDirective, state: &mut State<'a>) -> Directive {
    if let Some(reason_arg) = dh::get_argument(directive, "reason") {
        if let Some(reason_str) = dh::extract_str(reason_arg) {
            Directive::Deprecated {
                reason: Some(state.insert_string(reason_str)),
            }
        } else {
            Directive::Deprecated { reason: None }
        }
    } else {
        Directive::Deprecated { reason: None }
    }
}

fn parse_requires_scopes<'a>(directive: &AstDirective, state: &mut State<'a>) -> Option<Directive> {
    let Some(arg) = dh::get_argument(directive, "scopes") else {
        return None;
    };
    let scopes: Option<Vec<Vec<String>>> = dh::extract_list(arg)
        .and_then(|list| list.into_json())
        .and_then(|val| serde_json::from_value(val).ok());
    let transformed = scopes?
        .into_iter()
        .map(|scopes| {
            scopes
                .into_iter()
                .map(|scope| state.insert_string(&scope))
                .collect()
        })
        .collect();
    Some(Directive::RequiresScopes(transformed))
}

fn parse_policy<'a>(directive: &AstDirective, state: &mut State<'a>) -> Option<Directive> {
    let Some(arg) = dh::get_argument(directive, "policies") else {
        return None;
    };
    let policies: Option<Vec<Vec<String>>> = dh::extract_list(arg)
        .and_then(|list| list.into_json())
        .and_then(|val| serde_json::from_value(val).ok());
    let transformed = policies?
        .into_iter()
        .map(|policies| {
            policies
                .into_iter()
                .map(|policy| state.insert_string(&policy))
                .collect()
        })
        .collect();
    Some(Directive::Policy(transformed))
}

fn parse_cost_weight<'a>(
    directive: &AstDirective,
    _state: &mut State<'a>,
) -> Result<usize, DomainError> {
    let Some(arg) = dh::get_argument(directive, "weight") else {
        return Err(DomainError("Missing 'weight' argument in directive".into()));
    };
    match arg {
        CVal::Number(n) => n
            .as_u64()
            .ok_or_else(|| DomainError("weight must be a positive integer".into()))
            .map(|v| v as usize),
        CVal::String(s) => s
            .parse::<usize>()
            .map_err(|_| DomainError("weight must be a valid integer ".into())),
        other => Err(DomainError(format!(
            "Invalid weight argument value: {:?}",
            other
        ))),
    }
}

fn parse_other<'a>(directive: &AstDirective, state: &mut State<'a>) -> Directive {
    let name = state.insert_string(directive.name.node.as_str());
    let arguments = directive
        .arguments
        .iter()
        .map(|arg| {
            let name = state.insert_string(&arg.0.node.as_str());
            let value = state.insert_value(arg.1.node.clone(), None);
            (name, value)
        })
        .collect();
    Directive::Other(OtherDirective { name, arguments })
}

fn parse_join_type_directive<'a>(
    definition_id: Definition,
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Directive, DomainError> {
    let subgraph_id = dh::get_argument(directive, "graph")
        .and_then(|a| dh::extract_enum_name(a))
        .and_then(|name| state.graph_by_enum_str.get(name).copied())
        .ok_or_else(|| DomainError("Missing graph argument in @join__type".to_owned()))?;

    let resolvable = match dh::get_argument(directive, "resolvable").map(|a| a) {
        Some(CVal::Boolean(b)) => b,
        _ => &true,
    };

    let is_interface_object = matches!(
        dh::get_argument(directive, "isInterfaceObject").map(|a| a),
        Some(CVal::Boolean(true))
    );

    let key = dh::get_argument(directive, "key")
        .and_then(|a| dh::extract_str(a))
        .map(|key| state.parse_selection_set(key).map(SelectionSet))
        .transpose()?
        .filter(|key| !key.is_empty());

    Ok(Directive::JoinType(JoinTypeDirective {
        subgraph_id,
        key,
        resolvable: *resolvable,
        is_interface_object,
    }))
}

fn parse_join_field_directive<'a>(
    parent_id: Definition,
    field_id: FieldId,
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Option<Directive>, DomainError> {
    let field_type = state.graph[field_id].r#type;
    let external = matches!(
        dh::get_argument(directive, "external").map(|a| a),
        Some(CVal::Boolean(true))
    );

    let subgraph_id = dh::get_argument(directive, "graph")
        .and_then(|a| dh::extract_enum_name(a))
        .and_then(|name| state.graph_by_enum_str.get(name).copied());

    let requires = dh::get_argument(directive, "requires")
        .and_then(|a| dh::extract_str(a))
        .map(|requires| state.parse_selection_set(requires).map(SelectionSet))
        .transpose()?
        .filter(|requires| !requires.0.is_empty());

    let provides = dh::get_argument(directive, "provides")
        .and_then(|a| dh::extract_str(a))
        .map(|provides| state.parse_selection_set(provides).map(SelectionSet))
        .transpose()?
        .filter(|provides| !provides.0.is_empty());

    let r#type = dh::get_argument(directive, "type")
        .and_then(|a| dh::extract_str(a))
        .map(|ty| state.field_type_from_str(ty))
        .transpose()?;

    let r#override = dh::get_argument(directive, "override")
        .and_then(|a| dh::extract_str(a))
        .map(|name| {
            state
                .graph_by_name
                .get(name)
                .copied()
                .map(OverrideSource::Subgraph)
                .unwrap_or_else(|| OverrideSource::Missing(state.insert_string(name)))
        });

    let override_label = dh::get_argument(directive, "overrideLabel")
        .filter(|_| r#override.is_some())
        .and_then(|a| dh::extract_str(a))
        .and_then(|s| OverrideLabel::from_str(s).ok());

    Ok(Some(Directive::JoinField(JoinFieldDirective {
        subgraph_id,
        requires,
        provides,
        r#type,
        external,
        r#override,
        override_label,
    })))
}

fn parse_list_size_directive<'a>(
    field_id: FieldId,
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Option<Directive>, DomainError> {
    let field = &state.graph[field_id];

    let assumed_size = dh::get_argument(directive, "assumedSize")
        .and_then(|a| dh::extract_str(a))
        .and_then(|s| s.parse().ok())
        .unwrap_or(25);

    let require_one_slicing_argument = dh::get_argument(directive, "requireOneSlicingArgument")
        .map(|a| matches!(a, CVal::Boolean(true)))
        .unwrap_or(false);

    let slicing_arguments: Vec<String> = dh::get_argument(directive, "slicingArguments")
        .and_then(|a| dh::extract_list(a))
        .and_then(|list| list.into_json())
        .and_then(|val| serde_json::from_value(val).ok())
        .unwrap_or_default();

    let sized_fields: Vec<String> = dh::get_argument(directive, "sizedFields")
        .and_then(|a| dh::extract_list(a))
        .and_then(|list| list.into_json())
        .and_then(|val| serde_json::from_value(val).ok())
        .unwrap_or_default();

    let argument_base_index = usize::from(field.arguments.0);
    let arguments = &state.graph.input_value_definitions
        [argument_base_index..argument_base_index + field.arguments.1];
    let slicing_args = slicing_arguments
        .iter()
        .filter_map(|argument| {
            let (index, _) = arguments
                .iter()
                .enumerate()
                .find(|(_, value)| state[value.name] == *argument)?;
            Some(InputValueDefinitionId::from(index + argument_base_index))
        })
        .collect();

    let child_type_id = field.r#type.definition;
    let sized_fields = sized_fields
        .iter()
        .filter_map(|field| state.selection_map.get(&(child_type_id, field)).copied())
        .collect();

    Ok(Some(Directive::ListSize(ListSize {
        assumed_size: Some(assumed_size),
        slicing_arguments: slicing_args,
        sized_fields,
        require_one_slicing_argument,
    })))
}

pub(super) fn parse_extension_link<'a>(
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<ExtensionLink, DomainError> {
    let url = dh::get_argument(directive, "url")
        .and_then(|a| dh::extract_str(a))
        .ok_or_else(|| {
            DomainError("Missing or invalid 'url' argument in @extension__link".to_owned())
        })?
        .to_string();

    let schema_directives = dh::get_argument(directive, "schemaDirectives")
        .and_then(|a| dh::extract_list(a))
        .map(|directives| {
            directives
                .iter()
                .map(|dir| {
                    let obj = match dir {
                        CVal::Object(map) => map,
                        other => return Err(DomainError(format!("Expected SchemaDirective object, got: {:?}", other))),
                    };
                    let subgraph_id = dh::get_argument_from_object(obj, "graph")
                        .and_then(|a| dh::extract_enum_name(a))
                        .and_then(|name| state.graph_by_enum_str.get(name).copied())
                        .ok_or_else(|| DomainError("Missing or invalid 'graph' argument in schema directive for @extension__link".to_owned()))?;

                    let name = dh::get_argument_from_object(obj, "name")
                        .and_then(|a| dh::extract_str(a))
                        .ok_or_else(|| DomainError("Missing or invalid 'name' in SchemaDirective".to_owned()))?;

                    let arguments = parse_directive_arguments(state, dh::get_argument_from_object(obj, "arguments").and_then(dh::extract_object))?;

                    Ok(ExtensionLinkSchemaDirective {
                        subgraph_id,
                        name: state.insert_string(name),
                        arguments,
                    })
                })
                .collect::<Result<Vec<_>, DomainError>>()
        })
        .transpose()?
        .unwrap_or_default();

    Ok(ExtensionLink {
        url,
        schema_directives,
    })
}

pub(crate) struct ExtensionLink {
    pub(crate) url: String,
    pub(crate) schema_directives: Vec<ExtensionLinkSchemaDirective>,
}

fn parse_extension_directive<'a>(
    directive: &AstDirective,
    state: &mut State<'a>,
) -> Result<Directive, DomainError> {
    let subgraph_id = dh::get_argument(directive, "graph")
        .and_then(|a| dh::extract_enum_name(a))
        .and_then(|name| state.graph_by_enum_str.get(name).copied())
        .ok_or_else(|| {
            DomainError("Missing or invalid 'graph' argument in @extension__directive".to_owned())
        })?;

    let extension_id = dh::get_argument(directive, "extension")
        .and_then(|a| dh::extract_enum_name(a))
        .and_then(|name| state.extension_by_enum_value_str.get(name).copied())
        .ok_or_else(|| {
            DomainError(
                "Missing or invalid 'extension' argument in @extension__directive".to_owned(),
            )
        })?;

    let name = dh::get_argument(directive, "name")
        .and_then(|a| dh::extract_str(a))
        .map(|name| state.insert_string(name))
        .ok_or_else(|| {
            DomainError("Missing or invalid 'name' argument in @extension__directive".to_owned())
        })?;

    let arguments = parse_directive_arguments(
        state,
        dh::get_argument(directive, "arguments").and_then(dh::extract_object),
    )?;

    Ok(Directive::ExtensionDirective(ExtensionDirective {
        subgraph_id,
        extension_id,
        name,
        arguments,
    }))
}

fn parse_directive_arguments<'a>(
    state: &mut State<'a>,
    arguments: Option<&indexmap::IndexMap<async_graphql_value::Name, CVal>>,
) -> Result<Option<Vec<(StringId, Value)>>, DomainError> {
    let Some(arguments) = arguments else {
        return Ok(None);
    };

    Ok(Some(
        arguments
            .iter()
            .map(|(name, value)| {
                let name = state.insert_string(name.as_str());
                let value = state.insert_value(value.clone(), None);
                (name, value)
            })
            .collect(),
    ))
}
