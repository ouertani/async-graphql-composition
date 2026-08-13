mod consts;
mod match_name;

pub(super) use match_name::*;

use self::consts::*;
use super::*;
use crate::composition_ir as ir;

pub(super) fn ingest_directives(
    ctx: &mut Context<'_>,
    directive_site_id: DirectiveSiteId,
    directives_node: &[async_graphql_parser::Positioned<
        async_graphql_parser::types::ConstDirective,
    >],
    location: impl Fn(&mut Subgraphs) -> String,
) {
    for directive_node in directives_node {
        let directive = &directive_node.node;
        let directive_name = &*directive.name.node;
        let (directive_name_id, match_result) = match_directive_name(ctx, directive_name);

        let _is_composed_directive = ctx
            .subgraphs
            .is_composed_directive(ctx.subgraph_id, directive_name_id);

        match match_result {
            DirectiveNameMatch::Cost => {}
            DirectiveNameMatch::ListSize => {}
            DirectiveNameMatch::Authenticated => {
                ctx.subgraphs.insert_authenticated(directive_site_id);
            }
            DirectiveNameMatch::Deprecated => {}
            DirectiveNameMatch::External => {
                ctx.subgraphs.set_external(directive_site_id);
            }
            DirectiveNameMatch::Inaccessible => {
                ctx.subgraphs.set_inaccessible(directive_site_id);
            }
            DirectiveNameMatch::Internal => {
                ctx.subgraphs.push_ir_directive(
                    directive_site_id,
                    ir::Directive::CompositeInternal(ctx.subgraph_id.idx().into()),
                );
            }
            DirectiveNameMatch::OneOf => {
                ctx.subgraphs.set_one_of(directive_site_id);
            }
            DirectiveNameMatch::InterfaceObject => {
                ctx.subgraphs.set_interface_object(directive_site_id);
            }
            DirectiveNameMatch::Override => {
                let from = directive
                    .arguments
                    .iter()
                    .find(|(n, _)| &*n.node == "from")
                    .and_then(|(_, v)| match &v.node {
                        async_graphql_value::ConstValue::String(s) => Some(&**s),
                        _ => None,
                    });
                let Some(from_s) = from else { continue };
                let from_id = ctx.subgraphs.strings.intern(from_s);

                let label = directive
                    .arguments
                    .iter()
                    .find(|(n, _)| &*n.node == "label")
                    .and_then(|(_, v)| match &v.node {
                        async_graphql_value::ConstValue::String(s) => Some(&**s),
                        _ => None,
                    });
                let label_id = label.map(|s| ctx.subgraphs.strings.intern(s));

                ctx.subgraphs.set_override(
                    directive_site_id,
                    subgraphs::OverrideDirective {
                        from: from_id,
                        label: label_id,
                    },
                );
            }
            DirectiveNameMatch::Provides => {}
            DirectiveNameMatch::Requires => {}
            DirectiveNameMatch::Shareable => {
                ctx.subgraphs.set_shareable(directive_site_id);
            }
            DirectiveNameMatch::Tag => {}

            DirectiveNameMatch::Lookup => {
                ctx.subgraphs.push_ir_directive(
                    directive_site_id,
                    crate::composition_ir::Directive::CompositeLookup(ctx.subgraph_id.idx().into()),
                );
            }
            DirectiveNameMatch::Derive => {
                ctx.subgraphs.push_ir_directive(
                    directive_site_id,
                    crate::composition_ir::Directive::CompositeDerive(ctx.subgraph_id.idx().into()),
                );
            }
            DirectiveNameMatch::Require => {
                let field = ctx.subgraphs.strings.intern("someField");

                ctx.subgraphs.push_ir_directive(
                    directive_site_id,
                    crate::composition_ir::Directive::CompositeRequire {
                        subgraph_id: ctx.subgraph_id.idx().into(),
                        field,
                    },
                )
            }
            DirectiveNameMatch::Is => {
                let field = ctx.subgraphs.strings.intern("someField");

                ctx.subgraphs.push_ir_directive(
                    directive_site_id,
                    crate::composition_ir::Directive::CompositeIs {
                        subgraph_id: ctx.subgraph_id.idx().into(),
                        field,
                    },
                )
            }

            DirectiveNameMatch::LocallyDefined(_) => {
                // do nothing
            }

            DirectiveNameMatch::NoMatch => {
                let location = location(ctx.subgraphs);
                let directive_name = ctx.subgraphs.at(directive_name_id);

                ctx.subgraphs.push_ingestion_warning(
                    ctx.subgraph_id,
                    format!(
                        "Unknown directive `@{}` at `{}`",
                        directive_name.as_ref(),
                        location,
                    ),
                );
            }

            DirectiveNameMatch::ComposeDirective
            | DirectiveNameMatch::Extends
            | DirectiveNameMatch::Key
            | DirectiveNameMatch::KeyFromCompositeSchemas
            | DirectiveNameMatch::Link
            | DirectiveNameMatch::Policy
            | DirectiveNameMatch::RequiresScopes
            | DirectiveNameMatch::SpecifiedBy => (),

            _ => {}
        }
    }
}

pub(super) fn ingest_keys(
    _definition_id: DefinitionId,
    _directives_node: &[async_graphql_parser::Positioned<
        async_graphql_parser::types::ConstDirective,
    >],
    ctx: &mut Context<'_>,
) {
    for _directives_node in _directives_node {
        let _definition_name_fmt = "";
        let _is_resolvable = true;
        let _ = ctx;
        // Placeholder — original key parsing logic requires AST nodes
    }
}
