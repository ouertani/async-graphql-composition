//! This is a separate module because we want to use only the public API of [Subgraphs] and avoid
//! mixing GraphQL parser logic and types with our internals.

mod context;
mod directive_definitions;
mod directives;
mod enums;
mod fields;
mod nested_key_fields;
mod schema_definitions;

use self::{
    directive_definitions::*, directives::*, nested_key_fields::ingest_nested_key_fields,
    schema_definitions::*,
};
use crate::{
    Subgraphs,
    subgraphs::{self, DefinitionId, DefinitionKind, DirectiveSiteId, SubgraphId},
};
use async_graphql_parser::types as ast;
use async_graphql_value::ConstValue;

/// _Service is a special type exposed by subgraphs. It should not be composed.
const SERVICE_TYPE_NAME: &str = "_Service";

/// _Entity is a special union type exposed by subgraphs. It should not be composed.
const ENTITY_UNION_NAME: &str = "_Entity";

struct Context<'a> {
    document: &'a ast::ServiceDocument,
    subgraph_id: SubgraphId,
    subgraphs: &'a mut Subgraphs,
    root_type_matcher: RootTypeMatcher<'a>,
}

pub(crate) fn ingest_subgraph(
    document: &ast::ServiceDocument,
    name: &str,
    url: Option<&str>,
    subgraphs: &mut Subgraphs,
) {
    let subgraph_id = subgraphs.push_subgraph(name, url);

    let mut ctx = Context {
        document,
        subgraph_id,
        subgraphs,
        root_type_matcher: Default::default(),
    };

    ingest_directive_definitions(&mut ctx);
    ingest_schema_definitions(&mut ctx);

    ingest_top_level_definitions(&mut ctx);
    ingest_definition_bodies(&mut ctx);
    ingest_nested_key_fields(&mut ctx);
}

fn ingest_top_level_definitions(ctx: &mut Context<'_>) {
    let subgraph_id = ctx.subgraph_id;

    for definition in &ctx.document.definitions {
        match definition {
            ast::TypeSystemDefinition::Type(type_definition) => {
                let type_definition = &type_definition.node;
                let type_name = &type_definition.name.node;

                let description = type_definition
                    .description
                    .as_ref()
                    .map(|description| ctx.subgraphs.strings.intern(&*description.node));

                let definition_id = match &type_definition.kind {
                    ast::TypeKind::Object(_) if *type_name == SERVICE_TYPE_NAME => continue,
                    ast::TypeKind::Union(_) if *type_name == ENTITY_UNION_NAME => continue,

                    ast::TypeKind::Object(_) => {
                        let definition_id = ctx.subgraphs.get_or_push_definition(
                            subgraph_id,
                            &type_definition.name.node,
                            DefinitionKind::Object,
                            description,
                        );

                        match ctx.root_type_matcher.match_name(&type_definition.name.node) {
                            RootTypeMatch::Query => {
                                ctx.subgraphs.set_query_type(subgraph_id, definition_id);
                            }
                            RootTypeMatch::Mutation => {
                                ctx.subgraphs.set_mutation_type(subgraph_id, definition_id);
                            }
                            RootTypeMatch::Subscription => {
                                ctx.subgraphs
                                    .set_subscription_type(subgraph_id, definition_id);
                            }
                            RootTypeMatch::NotRootButHasDefaultRootName => {
                                ctx.subgraphs.push_ingestion_diagnostic(subgraph_id, format!("The {type_name} type has the default name for a root but is itself not a root. This is not valid in a federation context."));
                            }
                            RootTypeMatch::NotRoot => (),
                        }

                        definition_id
                    }
                    ast::TypeKind::Interface(_) => ctx.subgraphs.get_or_push_definition(
                        subgraph_id,
                        &type_definition.name.node,
                        DefinitionKind::Interface,
                        description,
                    ),
                    ast::TypeKind::Union(_) => ctx.subgraphs.get_or_push_definition(
                        subgraph_id,
                        &type_definition.name.node,
                        DefinitionKind::Union,
                        description,
                    ),
                    ast::TypeKind::InputObject(_) => ctx.subgraphs.get_or_push_definition(
                        subgraph_id,
                        &type_definition.name.node,
                        DefinitionKind::InputObject,
                        description,
                    ),

                    ast::TypeKind::Scalar => ctx.subgraphs.get_or_push_definition(
                        subgraph_id,
                        &type_definition.name.node,
                        DefinitionKind::Scalar,
                        description,
                    ),

                    ast::TypeKind::Enum(_) => ctx.subgraphs.get_or_push_definition(
                        subgraph_id,
                        &type_definition.name.node,
                        DefinitionKind::Enum,
                        description,
                    ),
                };

                let directive_site_id = ctx.subgraphs.at(definition_id).directives;
                directives::ingest_directives(
                    ctx,
                    directive_site_id,
                    &type_definition.directives,
                    |_| type_definition.name.node.to_string(),
                );

                directives::ingest_keys(definition_id, &type_definition.directives, ctx);
            }
            ast::TypeSystemDefinition::Directive(_) | ast::TypeSystemDefinition::Schema(_) => (),
        }
    }
}

fn ingest_definition_bodies(ctx: &mut Context<'_>) {
    let document = ctx.document;
    let subgraph_id = ctx.subgraph_id;

    let type_definitions = document.definitions.iter().filter_map(|def| match def {
        ast::TypeSystemDefinition::Type(ty) => Some(ty),
        _ => None,
    });

    for definition in type_definitions {
        let definition = &definition.node;
        let type_name = &definition.name.node;

        match &definition.kind {
            ast::TypeKind::Union(_) if *type_name == ENTITY_UNION_NAME => continue,
            ast::TypeKind::Union(union) => {
                let Some(union_id) = ctx.subgraphs.definition_by_name(type_name, subgraph_id)
                else {
                    ctx.subgraphs.push_ingestion_diagnostic(
                        subgraph_id,
                        format!(
                            "Union type `{}` is used but not defined in the subgraph.",
                            type_name
                        ),
                    );
                    continue;
                };

                for member in &union.members {
                    let Some(member_id) =
                        ctx.subgraphs.definition_by_name(&member.node, subgraph_id)
                    else {
                        ctx.subgraphs.push_ingestion_diagnostic(
                            subgraph_id,
                            format!(
                                "Union member `{}` is used but not defined in the subgraph.",
                                member.node
                            ),
                        );
                        continue;
                    };
                    ctx.subgraphs.push_union_member(union_id, member_id);
                }
            }
            ast::TypeKind::InputObject(input_object) => {
                let Some(definition_id) = ctx.subgraphs.definition_by_name(type_name, subgraph_id)
                else {
                    ctx.subgraphs.push_ingestion_diagnostic(
                        subgraph_id,
                        format!(
                            "Input object type `{}` is used but not defined in the subgraph.",
                            type_name
                        ),
                    );
                    continue;
                };
                fields::ingest_input_fields(ctx, definition_id, &input_object.fields);
            }
            ast::TypeKind::Interface(interface) => {
                let Some(definition_id) = ctx.subgraphs.definition_by_name(type_name, subgraph_id)
                else {
                    ctx.subgraphs.push_ingestion_diagnostic(
                        subgraph_id,
                        format!(
                            "Interface type `{}` is used but not defined in the subgraph.",
                            type_name
                        ),
                    );
                    continue;
                };

                for implemented_interface in &interface.implements {
                    let Some(implemented_interface_id) = ctx
                        .subgraphs
                        .definition_by_name(&implemented_interface.node, subgraph_id)
                    else {
                        ctx.subgraphs.push_ingestion_diagnostic(
                            subgraph_id,
                            format!(
                                "Interface `{}` implements `{}`, but `{}` is not defined in the subgraph.",
                                type_name,
                                implemented_interface.node,
                                implemented_interface.node
                            ),
                        );
                        continue;
                    };

                    ctx.subgraphs
                        .push_interface_impl(definition_id, implemented_interface_id);
                }

                let is_query_root_type = false; // interfaces can't be at the root

                fields::ingest_fields(ctx, definition_id, &interface.fields, is_query_root_type);
            }
            ast::TypeKind::Object(_) if *type_name == SERVICE_TYPE_NAME => continue,
            ast::TypeKind::Object(object_type) => {
                let Some(definition_id) = ctx.subgraphs.definition_by_name(type_name, subgraph_id)
                else {
                    ctx.subgraphs.push_ingestion_diagnostic(
                        subgraph_id,
                        format!(
                            "Object type `{}` is used but not defined in the subgraph.",
                            type_name
                        ),
                    );
                    continue;
                };

                for implemented_interface in &object_type.implements {
                    let Some(implemented_interface_id) = ctx
                        .subgraphs
                        .definition_by_name(&implemented_interface.node, subgraph_id)
                    else {
                        ctx.subgraphs.push_ingestion_diagnostic(
                            subgraph_id,
                            format!(
                                "Object type `{}` implements `{}`, but `{}` is not defined in the subgraph.",
                                type_name,
                                implemented_interface.node,
                                implemented_interface.node
                            ),
                        );
                        continue;
                    };

                    ctx.subgraphs
                        .push_interface_impl(definition_id, implemented_interface_id);
                }

                let is_query_root_type = ctx.root_type_matcher.is_query(type_name);

                fields::ingest_fields(ctx, definition_id, &object_type.fields, is_query_root_type);
            }
            ast::TypeKind::Enum(enum_definition) => {
                let Some(enum_id) = ctx.subgraphs.definition_by_name(type_name, subgraph_id) else {
                    ctx.subgraphs.push_ingestion_diagnostic(
                        subgraph_id,
                        format!(
                            "Union type `{}` is used but not defined in the subgraph.",
                            type_name
                        ),
                    );
                    continue;
                };

                enums::ingest_enum_values(ctx, enum_id, enum_definition);
            }
            _ => (),
        }
    }
}

pub(super) fn ast_value_to_subgraph_value(
    value: ConstValue,
    subgraphs: &mut Subgraphs,
) -> subgraphs::Value {
    match &value {
        ConstValue::Null => subgraphs::Value::Null,
        ConstValue::Number(n) if n.is_i64() => subgraphs::Value::Int(n.as_i64().unwrap()),
        ConstValue::Number(n) if n.is_f64() => subgraphs::Value::Float(n.as_f64().unwrap()),
        ConstValue::String(s) => subgraphs::Value::String(subgraphs.strings.intern(s.as_str())),
        ConstValue::Boolean(b) => subgraphs::Value::Boolean(*b),
        ConstValue::Enum(e) => subgraphs::Value::Enum(subgraphs.strings.intern(e.as_str())),
        ConstValue::List(l) => subgraphs::Value::List(
            l.iter()
                .map(|v| ast_value_to_subgraph_value(v.clone(), subgraphs))
                .collect(),
        ),
        ConstValue::Object(o) => subgraphs::Value::Object(
            o.iter()
                .map(|(name, val)| {
                    (
                        subgraphs.strings.intern(name.as_str()),
                        ast_value_to_subgraph_value(val.clone(), subgraphs),
                    )
                })
                .collect(),
        ),
        _ => subgraphs::Value::Null,
    }
}
