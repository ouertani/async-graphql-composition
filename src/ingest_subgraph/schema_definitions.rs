mod link;

use super::*;
use crate::ingest_subgraph::fields::ingest_extra_directive_arguments;

pub(super) fn ingest_schema_definitions(ctx: &mut Context<'_>) {
    let schema_definitions =
        ctx.document
            .definitions
            .iter()
            .filter_map(|definition| match definition {
                ast::TypeSystemDefinition::Schema(schema_definition) => {
                    Some(&schema_definition.node)
                }
                _ => None,
            });

    let mut matcher = RootTypeMatcher::default();

    for schema_definition in schema_definitions {
        matcher.query = matcher
            .query
            .or(schema_definition.query.as_ref().map(|q| &*q.node));
        matcher.mutation = matcher
            .mutation
            .or(schema_definition.mutation.as_ref().map(|m| &*m.node));
        matcher.subscription = matcher
            .subscription
            .or(schema_definition.subscription.as_ref().map(|s| &*s.node));

        for directive in &schema_definition.directives {
            if &*directive.node.name.node == "link" {
                link::ingest_link_directive(directive, ctx.subgraph_id, ctx.subgraphs);
            }
        }
    }

    ctx.root_type_matcher = matcher;

    for schema_definition in
        ctx.document
            .definitions
            .iter()
            .filter_map(|definition| match definition {
                ast::TypeSystemDefinition::Schema(schema_definition) => {
                    Some(&schema_definition.node)
                }
                _ => None,
            })
    {
        for directive in &schema_definition.directives {
            let ast::ConstDirective { name, .. } = &directive.node;
            let (_directive_name_id, match_result) = match_directive_name(ctx, &name.node);

            if let DirectiveNameMatch::ComposeDirective = match_result {
                for (arg_name, arg_value) in &directive.node.arguments {
                    if &*arg_name.node == "name" {
                        let name = match &arg_value.node {
                            async_graphql_value::ConstValue::String(s) => Some(&**s),
                            _ => None,
                        };
                        let Some(name) = name else {
                            ctx.subgraphs.push_ingestion_diagnostic(
                                ctx.subgraph_id,
                                "Invalid `@composeDirective` directive: `name` argument must be a string".to_owned(),
                            );
                            continue;
                        };

                        if !name.starts_with('@') {
                            ctx.subgraphs.push_ingestion_diagnostic(
                                ctx.subgraph_id,
                                "Invalid `@composeDirective` directive: `name` argument must start with `@`".to_owned(),
                            );
                            continue;
                        }

                        let name = name.trim_start_matches('@');
                        let (name, _) = match_directive_name(ctx, name);
                        ctx.subgraphs
                            .insert_composed_directive(ctx.subgraph_id, name);
                    }
                }
            }
        }
    }

    for schema_definition in
        ctx.document
            .definitions
            .iter()
            .filter_map(|definition| match definition {
                ast::TypeSystemDefinition::Schema(schema_definition) => {
                    Some(&schema_definition.node)
                }
                _ => None,
            })
    {
        for directive in &schema_definition.directives {
            let ast::ConstDirective { name, .. } = &directive.node;
            let (directive_name_id, match_result) = match_directive_name(ctx, &name.node);

            match match_result {
                DirectiveNameMatch::Qualified {
                    linked_schema_id,
                    directive_unqualified_name,
                } => {
                    let directive_site = ctx.subgraphs.new_directive_site();
                    let arguments = ingest_extra_directive_arguments(
                        ctx,
                        directive_site,
                        &directive.node.arguments,
                    );

                    ctx.subgraphs.push_extra_directive_on_schema_definition(
                        ctx.subgraph_id,
                        subgraphs::ExtraDirectiveRecord {
                            directive_site_id: directive_site,
                            name: directive_unqualified_name,
                            arguments,
                            provenance: subgraphs::DirectiveProvenance::Linked {
                                linked_schema_id,
                                is_composed_directive: ctx
                                    .subgraphs
                                    .is_composed_directive(ctx.subgraph_id, directive_name_id),
                            },
                        },
                    );
                }
                DirectiveNameMatch::Imported {
                    linked_definition_id,
                } => {
                    let directive_site = ctx.subgraphs.new_directive_site();
                    let arguments = ingest_extra_directive_arguments(
                        ctx,
                        directive_site,
                        &directive.node.arguments,
                    );
                    let linked_definition = ctx.subgraphs.at(linked_definition_id);

                    ctx.subgraphs.push_extra_directive_on_schema_definition(
                        ctx.subgraph_id,
                        subgraphs::ExtraDirectiveRecord {
                            directive_site_id: directive_site,
                            name: linked_definition.original_name,
                            arguments,
                            provenance: subgraphs::DirectiveProvenance::Linked {
                                linked_schema_id: linked_definition.linked_schema_id,
                                is_composed_directive: ctx
                                    .subgraphs
                                    .is_composed_directive(ctx.subgraph_id, directive_name_id),
                            },
                        },
                    );
                }

                DirectiveNameMatch::NoMatch => {
                    let directive_name = ctx.subgraphs.at(directive_name_id);
                    ctx.subgraphs.push_ingestion_warning(
                        ctx.subgraph_id,
                        format!(
                            "Unknown directive `@{}` on schema definition or extension.",
                            directive_name.as_ref()
                        ),
                    );
                }

                _ => (),
            }
        }
    }
}

#[derive(Default)]
pub(super) struct RootTypeMatcher<'a> {
    query: Option<&'a str>,
    mutation: Option<&'a str>,
    subscription: Option<&'a str>,
}

impl RootTypeMatcher<'_> {
    pub(crate) fn is_query(&self, name: &str) -> bool {
        matches!(self.match_name(name), RootTypeMatch::Query)
    }

    pub(crate) fn match_name(&self, name: &str) -> RootTypeMatch {
        for (name_from_definition, default_name, match_case) in [
            (self.query, "Query", RootTypeMatch::Query),
            (self.mutation, "Mutation", RootTypeMatch::Mutation),
            (
                self.subscription,
                "Subscription",
                RootTypeMatch::Subscription,
            ),
        ] {
            match name_from_definition {
                Some(root_name) if root_name == name => return match_case,
                None if name == default_name => return match_case,

                Some(_) if name == default_name => {
                    return RootTypeMatch::NotRootButHasDefaultRootName;
                }
                Some(_) | None => continue,
            }
        }

        RootTypeMatch::NotRoot
    }
}

pub(crate) enum RootTypeMatch {
    Query,
    Mutation,
    Subscription,
    NotRootButHasDefaultRootName,
    NotRoot,
}
