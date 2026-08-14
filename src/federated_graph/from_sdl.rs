mod arguments;
mod directive;
mod directive_definition;
mod directive_helpers;
mod input_value_definition;
mod value;


pub(super) use crate::federated_graph::*;
use async_graphql_parser::Positioned;
use async_graphql_parser::types::{self as ast};
use async_graphql_parser::{parse_schema, types::ServiceDocument};
use async_graphql_value::ConstValue as ParserValue;
use directive::{
    collect_definition_directives, collect_enum_value_directives, collect_field_directives,
    collect_input_value_directives,
};
use directive_definition::ingest_directive_definition;
use crate::federated_graph::from_sdl::directive_helpers as dh;
use indexmap::IndexSet;
use input_value_definition::ingest_input_value_definition;
use std::{collections::HashMap, error::Error as StdError, fmt, ops::Range};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrappingType {
    NonNull,
    List,
}

const JOIN_GRAPH_DIRECTIVE_NAME: &str = "join__graph";
pub(crate) const JOIN_GRAPH_ENUM_NAME: &str = "join__Graph";

#[derive(Debug)]
pub struct DomainError(pub(crate) String);

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl StdError for DomainError {}

#[derive(Default)]
pub(crate) struct State<'a> {
    graph: FederatedGraph,
    extensions_loaded: bool,
    extension_by_enum_value_str: HashMap<&'a str, ExtensionId>,

    strings: IndexSet<String>,
    query_type_name: Option<String>,
    mutation_type_name: Option<String>,
    subscription_type_name: Option<String>,

    definition_names: HashMap<&'a str, Definition>,
    selection_map: HashMap<(Definition, &'a str), FieldId>,
    input_values_map: HashMap<(InputObjectId, &'a str), InputValueDefinitionId>,
    enum_values_map: HashMap<(EnumDefinitionId, StringId), EnumValueId>,

    graph_by_enum_str: HashMap<&'a str, SubgraphId>,
    graph_by_name: HashMap<&'a str, SubgraphId>,

    type_wrappers: Vec<WrappingType>,
}

impl std::ops::Index<StringId> for State<'_> {
    type Output = str;

    fn index(&self, index: StringId) -> &Self::Output {
        &self.strings[usize::from(index)]
    }
}

impl<'a> State<'a> {
    fn field_type(&mut self, field_type: &ast::Type) -> Result<Type, DomainError> {
        let mut wrappers = Vec::new();
        let mut inner = field_type;
        loop {
            if !inner.nullable {
                wrappers.push(WrappingType::NonNull);
            }
            match &inner.base {
                ast::BaseType::Named(name) => {
                    return self.field_type_from_name_and_wrapping(&*name, wrappers);
                }
                ast::BaseType::List(list_type) => {
                    wrappers.push(WrappingType::List);
                    inner = list_type;
                }
            }
        }
    }

    fn field_type_from_str(&mut self, ty: &str) -> Result<Type, DomainError> {
        let mut wrappers = Vec::new();
        let mut chars = ty.chars().rev();

        let mut start = 0;
        let mut end = ty.len();
        loop {
            match chars.next() {
                Some('!') => {
                    wrappers.push(WrappingType::NonNull);
                }
                Some(']') => {
                    wrappers.push(WrappingType::List);
                    start += 1;
                }
                _ => break,
            }
            end -= 1;
        }
        self.field_type_from_name_and_wrapping(&ty[start..end], wrappers)
    }

    fn field_type_from_name_and_wrapping(
        &mut self,
        name: &str,
        wrappers: impl IntoIterator<Item = WrappingType>,
    ) -> Result<Type, DomainError> {
        self.type_wrappers.clear();
        self.type_wrappers.extend(wrappers);
        self.type_wrappers.reverse();

        let mut wrappers = self.type_wrappers.iter().peekable();

        let mut wrapping = match wrappers.peek() {
            Some(WrappingType::NonNull) => {
                wrappers.next();
                crate::wrapping::Wrapping::default().non_null()
            }
            _ => crate::wrapping::Wrapping::default(),
        };

        while let Some(next) = wrappers.next() {
            debug_assert!(
                matches!(next, WrappingType::List),
                "double non-null wrapping type not possible"
            );

            wrapping = match wrappers.peek() {
                Some(WrappingType::NonNull) => {
                    wrappers.next();
                    wrapping.list_non_null()
                }
                None | Some(WrappingType::List) => wrapping.list(),
            }
        }

        let definition = *self
            .definition_names
            .get(name)
            .ok_or_else(|| DomainError(format!("Unknown type '{name}'")))?;

        Ok(Type {
            definition,
            wrapping,
        })
    }

    fn insert_string(&mut self, s: &str) -> StringId {
        if let Some(idx) = self.strings.get_index_of(s) {
            return StringId::from(idx);
        }

        StringId::from(self.strings.insert_full(s.to_owned()).0)
    }

    fn insert_value(
        &mut self,
        node: ParserValue,
        expected_enum_type: Option<EnumDefinitionId>,
    ) -> Value {
        match node {
            ParserValue::Null => Value::Null,
            ParserValue::Number(n) => match n.as_i64() {
                Some(int) => Value::Int(int),
                None => Value::Float(n.as_f64().unwrap_or(0.0)),
            },
            ParserValue::String(s) => Value::String(self.insert_string(&s)),
            ParserValue::Boolean(b) => Value::Boolean(b),
            ParserValue::Enum(enm) => {
                let enum_name = self.insert_string(&*enm);
                expected_enum_type
                    .and_then(|enum_id| {
                        let enum_value_id = self.enum_values_map.get(&(enum_id, enum_name))?;
                        Some(Value::EnumValue(*enum_value_id))
                    })
                    .unwrap_or(Value::UnboundEnumValue(enum_name))
            }
            ParserValue::List(list) => Value::List(
                list.into_iter()
                    .map(|value| self.insert_value(value, expected_enum_type))
                    .collect(),
            ),
            ParserValue::Object(obj) => Value::Object(
                obj.into_iter()
                    .map(|(k, v)| {
                        (
                            self.insert_string(&*k),
                            self.insert_value(v, expected_enum_type),
                        )
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
            ParserValue::Binary(_) => Value::Null,
        }
    }

    fn get_definition_name(&self, definition: Definition) -> &str {
        let name = match definition {
            Definition::Object(object_id) => self.graph.at(object_id).name,
            Definition::Interface(interface_id) => self.graph.at(interface_id).name,
            Definition::Scalar(scalar_id) => self.graph[scalar_id].name,
            Definition::Enum(enum_id) => self.graph[enum_id].name,
            Definition::Union(union_id) => self.graph[union_id].name,
            Definition::InputObject(input_object_id) => self.graph[input_object_id].name,
        };
        &self.strings[usize::from(name)]
    }

    fn parse_selection_set<'s>(
        &mut self,
        keys_str: &'s str,
    ) -> Result<Vec<Selection>, DomainError> {
        let selections_str = &keys_str[1..keys_str.len() - 1];
        let selections_str = selections_str.trim();

        let fields: Vec<&str> = selections_str
            .split([' ', '\n', '\t'])
            .filter(|s| !s.is_empty() && !s.starts_with('@'))
            .collect();

        let mut result = Vec::new();
        for field_name in fields {
            let matched = self.selection_map.iter().find(|((_, fname), _)| *fname == field_name);
            if let Some((_, &fid)) = matched {
                result.push(Selection::Field(FieldSelection {
                    field_id: fid,
                    arguments: Vec::new(),
                    subselection: SelectionSet(vec![]),
                }));
            }
        }

        Ok(result)
    }
}

pub(crate) fn from_sdl(sdl: &str) -> Result<FederatedGraph, DomainError> {
    let parsed = parse_schema(sdl)
        .map_err(|err| crate::DomainError(err.to_string()))?;
    let mut state = State::default();

    ingest_definitions(&parsed, &mut state)?;
    ingest_schema_and_directive_definitions(&parsed, &mut state)?;

    ingest_fields(&parsed, &mut state)?;

    ingest_directives_after_graph(&parsed, &mut state)?;

    let mut graph = FederatedGraph {
        directive_definitions: std::mem::take(&mut state.graph.directive_definitions),
        directive_definition_arguments: std::mem::take(
            &mut state.graph.directive_definition_arguments,
        ),
        strings: state.strings.into_iter().collect(),
        ..state.graph
    };

    graph.enum_values.sort_unstable_by_key(|v| v.enum_id);

    Ok(graph)
}

fn ingest_schema_and_directive_definitions<'a>(
    parsed: &'a ServiceDocument,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    for definition in &parsed.definitions {
        match definition {
            ast::TypeSystemDefinition::Schema(schema) => {
                ingest_schema_definition(&schema.node, state)?;
            }
            ast::TypeSystemDefinition::Directive(directive_definition) => {
                ingest_directive_definition(directive_definition.node.clone(), state)?;
            }
            ast::TypeSystemDefinition::Type(_) => (),
        }
    }

    Ok(())
}

fn ingest_fields<'a>(
    parsed: &'a ServiceDocument,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    for definition in &parsed.definitions {
        match definition {
            ast::TypeSystemDefinition::Schema(_)
            | ast::TypeSystemDefinition::Directive(_) => (),
            ast::TypeSystemDefinition::Type(typedef) => match &typedef.node.kind {
                ast::TypeKind::Scalar => (),
                ast::TypeKind::Object(object) => {
                    let name_str = &*typedef.node.name.node;
                    let Definition::Object(object_id) = state.definition_names[name_str]
                    else {
                        return Err(DomainError(
                            "Broken invariant: object id behind object name.".to_owned(),
                        ));
                    };
                    ingest_object_interfaces(object_id, object, state)?;
                    ingest_object_fields(object_id, &object.fields, state)?;
                }
                ast::TypeKind::Interface(interface) => {
                    let name_str = &*typedef.node.name.node;
                    let Definition::Interface(interface_id) =
                        state.definition_names[name_str]
                    else {
                        return Err(DomainError(
                            "Broken invariant: interface id behind interface name.".to_owned(),
                        ));
                    };
                    ingest_interface_interfaces(interface_id, interface, state)?;
                    ingest_interface_fields(interface_id, &interface.fields, state)?;
                }
                ast::TypeKind::Union(union) => {
                    let name_str = &*typedef.node.name.node;
                    let Definition::Union(union_id) = state.definition_names[name_str]
                    else {
                        return Err(DomainError(
                            "Broken invariant: UnionId behind union name.".to_owned(),
                        ));
                    };
                    ingest_union_members(union_id, union, state)?;
                }
                ast::TypeKind::Enum(_) => {}
                ast::TypeKind::InputObject(input_object) => {
                    let name_str = &*typedef.node.name.node;
                    let Definition::InputObject(input_object_id) =
                        state.definition_names[name_str]
                    else {
                        return Err(DomainError(
                            "Broken invariant: InputObjectId behind input object name.".to_owned(),
                        ));
                    };
                    ingest_input_object(input_object_id, input_object, state)?;
                }
            }
        }
    }

    Ok(())
}

fn ingest_schema_definition(
    schema: &ast::SchemaDefinition,
    state: &mut State<'_>,
) -> Result<(), DomainError> {
    for directive in &schema.directives {
        let name_str = &*directive.node.name.node;

        match name_str {
            "link" => {
                let url = get_const_directive_argument_string(directive, "url", state)?;
                if let Some(url) = url {
                    if url.starts_with("https://specs.apollo.dev") {
                        continue;
                    }

                    let url = state.insert_string(&url);
                    let imports =
                        get_const_directive_argument_string_list(directive, "import", state)?;

                    state
                        .graph
                        .linked_schemas
                        .push(LinkDirective { url, imports });
                }
            }
            _ => {
                let name = state.insert_string(name_str);
                let arguments = get_const_directive_arguments(directive, state)?;

                state
                    .graph
                    .composed_directives_on_schema_definition
                    .push(OtherDirective { name, arguments });
            }
        }
    }

    state.query_type_name = schema.query.as_ref().map(|q| q.node.to_string());
    state.mutation_type_name = schema.mutation.as_ref().map(|m| m.node.to_string());
    state.subscription_type_name = schema.subscription.as_ref().map(|s| s.node.to_string());

    Ok(())
}

fn ingest_interface_interfaces(
    interface_id: InterfaceId,
    interface: &ast::InterfaceType,
    state: &mut State<'_>,
) -> Result<(), DomainError> {
    state.graph.interfaces[usize::from(interface_id)].implements_interfaces = interface
        .implements
        .iter()
        .map(|name| {
            let name_str = &*name.node;
            match state.definition_names[name_str] {
                Definition::Interface(interface_id) => Ok(interface_id),
                _ => Err(DomainError(
                    "Broken invariant: object implements non-interface type".to_owned(),
                )),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(())
}

fn ingest_object_interfaces(
    object_id: ObjectId,
    object: &ast::ObjectType,
    state: &mut State<'_>,
) -> Result<(), DomainError> {
    state.graph.objects[usize::from(object_id)].implements_interfaces = object
        .implements
        .iter()
        .map(|name| {
            let name_str = &*name.node;
            match state.definition_names[name_str] {
                Definition::Interface(interface_id) => Ok(interface_id),
                _ => Err(DomainError(
                    "Broken invariant: object implements non-interface type".to_owned(),
                )),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(())
}

fn ingest_directives_after_graph<'a>(
    parsed: &'a ServiceDocument,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    for definition in &parsed.definitions {
        let typedef = match definition {
            ast::TypeSystemDefinition::Type(t) => t,
            _ => continue,
        };

        let type_name = &*typedef.node.name.node;

        let Some(definition_id) = state.definition_names.get(type_name).copied() else {
            continue;
        };
        let directives = collect_definition_directives(definition_id, &typedef.node.directives, state)?;

        match definition_id {
            Definition::Scalar(id) => state.graph[id].directives = directives,
            Definition::Object(id) => state.graph[id].directives = directives,
            Definition::Interface(id) => state.graph[id].directives = directives,
            Definition::Union(id) => state.graph[id].directives = directives,
            Definition::Enum(id) => state.graph[id].directives = directives,
            Definition::InputObject(id) => state.graph[id].directives = directives,
        }

        let fields = match &typedef.node.kind {
            ast::TypeKind::Object(object) => Some(&object.fields),
            ast::TypeKind::Interface(iface) => Some(&iface.fields),
            _ => None,
        };
        if let Some(fields) = fields {
            for field in fields {
                let field_name_str = &*field.node.name.node;
                let field_id = state.selection_map[&(definition_id, field_name_str)];
                state.graph[field_id].directives =
                    collect_field_directives(definition_id, field_id, &field.node.directives, state)?;
            }
        }
    }

    Ok(())
}

fn ingest_definitions<'a>(
    document: &'a ServiceDocument,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    for definition in &document.definitions {
        match definition {
            ast::TypeSystemDefinition::Schema(_)
            | ast::TypeSystemDefinition::Directive(_) => (),
            ast::TypeSystemDefinition::Type(typedef) => {
        let type_name = &*typedef.node.name.node;

                let (namespace, type_name_id) = split_namespace_name(type_name, state);

                let description = typedef
                    .node
                    .description
            .as_ref()
            .map(|d| state.insert_string(&d.node));

                match &typedef.node.kind {
                    ast::TypeKind::Enum(enm) if type_name == JOIN_GRAPH_ENUM_NAME => {
                        ingest_join_graph_enum(
                            namespace,
                            type_name_id,
                            description,
                            type_name,
                            enm,
                            state,
                        )?;
                        continue;
                    }
                    ast::TypeKind::Enum(enm) if type_name == EXTENSION_LINK_ENUM => {
                        ingest_extension_link_enum(
                            namespace,
                            type_name_id,
                            description,
                            type_name,
                            enm,
                            state,
                        )?;
                        continue;
                    }
                    _ => (),
                }

                match &typedef.node.kind {
                    ast::TypeKind::Scalar => {
                        let scalar_definition_id =
                            state.graph.push_scalar_definition(ScalarDefinitionRecord {
                                namespace,
                                name: type_name_id,
                                directives: Vec::new(),
                                description,
                            });

                        state
                            .definition_names
                            .insert(type_name, Definition::Scalar(scalar_definition_id));
                    }
                    ast::TypeKind::Object(_) => {
                        let object_id =
                            ObjectId::from(state.graph.objects.push_return_idx(Object {
                                name: type_name_id,
                                description,
                                directives: Vec::new(),
                                implements_interfaces: Vec::new(),
                                fields: NO_FIELDS,
                            }));

                        match type_name {
                            "Query" => {
                                state.graph.roots.query = Some(object_id);
                            }
                            "Mutation" => {
                                state.graph.roots.mutation = Some(object_id);
                            }
                            "Subscription" => {
                                state.graph.roots.subscription = Some(object_id);
                            }
                            _ => {}
                        }

                        state
                            .definition_names
                            .insert(type_name, Definition::Object(object_id));
                    }
                    ast::TypeKind::Interface(_) => {
                        let interface_id =
                            InterfaceId::from(state.graph.interfaces.push_return_idx(Interface {
                                name: type_name_id,
                                description,
                                directives: Vec::new(),
                                implements_interfaces: Vec::new(),
                                fields: NO_FIELDS,
                            }));
                        state
                            .definition_names
                            .insert(type_name, Definition::Interface(interface_id));
                    }
                    ast::TypeKind::Union(_) => {
                        let union_id = UnionId::from(state.graph.unions.push_return_idx(Union {
                            name: type_name_id,
                            members: Vec::new(),
                            description,
                            directives: Vec::new(),
                        }));
                        state
                            .definition_names
                            .insert(type_name, Definition::Union(union_id));
                    }
                    ast::TypeKind::Enum(enm) => {
                        if type_name == JOIN_GRAPH_ENUM_NAME {
                            continue;
                        }

                        ingest_enum_definition(
                            namespace,
                            type_name_id,
                            description,
                            type_name,
                            enm,
                            state,
                        )?;
                    }
                    ast::TypeKind::InputObject(_) => {
                        let input_object_id = InputObjectId::from(
                            state.graph.input_objects.push_return_idx(InputObject {
                                name: type_name_id,
                                fields: NO_INPUT_VALUE_DEFINITION,
                                directives: Vec::new(),
                                description,
                            }),
                        );
                        state
                            .definition_names
                            .insert(type_name, Definition::InputObject(input_object_id));
                    }
                }
            }
        }
    }

    insert_builtin_scalars(state);

    Ok(())
}

fn ingest_enum_definition<'a>(
    namespace: Option<StringId>,
    type_name_id: StringId,
    description: Option<StringId>,
    type_name: &'a str,
    enm: &ast::EnumType,
    state: &mut State<'a>,
) -> Result<EnumDefinitionId, DomainError> {
    let enum_definition_id = state.graph.push_enum_definition(EnumDefinitionRecord {
        namespace,
        name: type_name_id,
        directives: Vec::new(),
        description,
    });

    state
        .definition_names
        .insert(type_name, Definition::Enum(enum_definition_id));

    for value in &enm.values {
        let description = value
            .node
            .description
            .as_ref()
            .map(|d| state.insert_string(&d.node));

        let directives = collect_enum_value_directives(&value.node.directives, state)?;
        let value_string_id = state.insert_string(&*value.node.value.node);
        let id = state.graph.push_enum_value(EnumValueRecord {
            enum_id: enum_definition_id,
            value: value_string_id,
            directives,
            description,
        });

        state
            .enum_values_map
            .insert((enum_definition_id, value_string_id), id);
    }

    Ok(enum_definition_id)
}

fn insert_builtin_scalars(state: &mut State<'_>) {
    for name_str in ["String", "ID", "Float", "Boolean", "Int"] {
        let name = state.insert_string(name_str);
        let id = state.graph.push_scalar_definition(ScalarDefinitionRecord {
            namespace: None,
            name,
            directives: Vec::new(),
            description: None,
        });
        state
            .definition_names
            .insert(name_str, Definition::Scalar(id));
    }
}

fn ingest_interface_fields<'a>(
    interface_id: InterfaceId,
    fields: &'a [Positioned<ast::FieldDefinition>],
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    let [mut start, mut end] = [None; 2];

    for field in fields {
        let field_id = ingest_field(EntityDefinitionId::Interface(interface_id), &field.node, state)?;
        start = Some(start.unwrap_or(field_id));
        end = Some(field_id);
    }

    if let [Some(start), Some(end)] = [start, end] {
        state.graph.interfaces[usize::from(interface_id)].fields = Range {
            start,
            end: FieldId::from(usize::from(end) + 1),
        };
    };
    Ok(())
}

fn ingest_field<'a>(
    parent_entity_id: EntityDefinitionId,
    ast_field: &'a ast::FieldDefinition,
    state: &mut State<'a>,
) -> Result<FieldId, DomainError> {
    let field_name = &*ast_field.name.node;
    let r#type = state.field_type(&ast_field.ty.node)?;
    let name = state.insert_string(field_name);
    let args_start = state.graph.input_value_definitions.len();

    for arg in &ast_field.arguments {
        let description = arg
            .node
            .description
            .as_ref()
            .map(|d| state.insert_string(&d.node));
        let directives = collect_input_value_directives(&arg.node.directives, state)?;
        let name = state.insert_string(&*arg.node.name.node);
        let r#type = state.field_type(&arg.node.ty.node)?;
        let default = arg
            .node
            .default_value
            .as_ref()
            .map(|dv| state.insert_value(dv.node.clone(), r#type.definition.as_enum()));

        state
            .graph
            .input_value_definitions
            .push(InputValueDefinition {
                name,
                r#type,
                directives,
                description,
                default,
            });
    }

    let args_end = state.graph.input_value_definitions.len();

    let description = ast_field
        .description
            .as_ref()
            .map(|d| state.insert_string(&d.node));

    let field_id = FieldId::from(state.graph.fields.push_return_idx(Field {
        name,
        r#type,
        parent_entity_id,
        arguments: (
            InputValueDefinitionId::from(args_start),
            args_end - args_start,
        ),
        description,
        directives: Vec::new(),
    }));

    state
        .selection_map
        .insert((parent_entity_id.into(), field_name), field_id);

    Ok(field_id)
}

fn ingest_union_members<'a>(
    union_id: UnionId,
    union: &ast::UnionType,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    for member in &union.members {
        let Definition::Object(object_id) = state.definition_names[&*member.node] else {
            return Err(DomainError("Non-object type in union members".to_owned()));
        };
        state.graph.unions[usize::from(union_id)]
            .members
            .push(object_id);
    }

    Ok(())
}

fn ingest_input_object<'a>(
    input_object_id: InputObjectId,
    input_object: &'a ast::InputObjectType,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    let start = state.graph.input_value_definitions.len();
    for field in &input_object.fields {
        let field_name = &*field.node.name.node;
        state.input_values_map.insert(
            (input_object_id, field_name),
            InputValueDefinitionId::from(state.graph.input_value_definitions.len()),
        );
        ingest_input_value_definition(field.node.clone(), state)?;
    }
    let end = state.graph.input_value_definitions.len();

    state.graph.input_objects[usize::from(input_object_id)].fields =
        (InputValueDefinitionId::from(start), end - start);
    Ok(())
}

fn ingest_object_fields<'a>(
    object_id: ObjectId,
    fields: &'a [Positioned<ast::FieldDefinition>],
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    let start = state.graph.fields.len();
    for field in fields {
        ingest_field(EntityDefinitionId::Object(object_id), &field.node, state)?;
    }

    state.graph[object_id].fields = Range {
        start: FieldId::from(start),
        end: FieldId::from(state.graph.fields.len()),
    };

    Ok(())
}

pub(crate) fn split_namespace_name(
    original_name: &str,
    state: &mut State<'_>,
) -> (Option<StringId>, StringId) {
    match original_name.split_once("__") {
        Some((namespace, name)) => {
            let namespace = state.insert_string(namespace);
            let name = state.insert_string(name);

            (Some(namespace), name)
        }
        None => (None, state.insert_string(original_name)),
    }
}

fn get_const_directive_argument_string<'s>(
    directive: &Positioned<ast::ConstDirective>,
    arg_name: &str,
    _state: &mut State<'s>,
) -> Result<Option<String>, DomainError> {
    let arg = directive
        .node
        .arguments
        .iter()
        .find(|(k, _)| &*k.node == arg_name);

    if let Some((_, v)) = arg {
        if let ParserValue::String(s) = &v.node {
            return Ok(Some(s.clone()));
        }
        return Err(DomainError(
            "Unexpected type for argument".to_owned(),
        ));
    }

    Ok(None)
}

fn get_const_directive_argument_string_list<'a>(
    directive: &'a Positioned<ast::ConstDirective>,
    arg_name: &str,
    state: &mut State<'_>,
) -> Result<Vec<StringId>, DomainError> {
    let arg = directive
        .node
        .arguments
        .iter()
        .find(|(k, _)| &*k.node == arg_name);

    if let Some((_, v)) = arg {
        if let ParserValue::List(list) = &v.node {
            return Ok(list
                .iter()
                .filter_map(|v| {
                    if let ParserValue::String(s) = v {
                        Some(state.insert_string(&**s))
                    } else {
                        None
                    }
                })
                .collect());
        }
        return Err(DomainError(
            "Unexpected type for argument".to_owned(),
        ));
    }

    Ok(Vec::new())
}

fn get_const_directive_arguments<'a>(
    directive: &'a Positioned<ast::ConstDirective>,
    state: &mut State<'_>,
) -> Result<Vec<(StringId, Value)>, DomainError> {
    directive
        .node
        .arguments
        .iter()
        .map(|(k, v)| {
            let name = state.insert_string(&*k.node);
            let value = state.insert_value(v.node.clone(), None);
            Ok((name, value))
        })
        .collect()
}

/// Generates the `join__Graph` enum subgraph values
fn ingest_join_graph_enum<'a>(
    namespace: Option<StringId>,
    type_name_id: StringId,
    description: Option<StringId>,
    type_name: &'a str,
    enm: &'a ast::EnumType,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    let enum_definition_id =
        ingest_enum_definition(namespace, type_name_id, description, type_name, enm, state)?;

    for value in &enm.values {
        let sdl_name = &*value.node.value.node;

        let name = value
            .node
            .directives
            .iter()
            .find(|directive| directive.node.name.node.as_str() == JOIN_GRAPH_DIRECTIVE_NAME)
            .and_then(|directive| dh::get_argument(&directive.node, "name"))
            .and_then(dh::extract_str)
            .ok_or_else(|| {
                DomainError(
                    "Missing `name` argument in `@join__graph` directive on `join__Graph` enum value."
                        .to_owned(),
                )
            })?;
        let url = value
            .node
            .directives
            .iter()
            .find(|directive| directive.node.name.node.as_str() == JOIN_GRAPH_DIRECTIVE_NAME)
            .and_then(|directive| dh::get_argument(&directive.node, "url"))
            .and_then(dh::extract_str);

        let subgraph_name = state.insert_string(name);
        let url = url.map(|url| state.insert_string(url));
        let sdl_name_string_id = state.insert_string(sdl_name);
        let join_graph_enum_value_name = state
            .enum_values_map
            .get(&(enum_definition_id, sdl_name_string_id))
            .copied()
            .ok_or_else(|| DomainError("Missing enum value in join__Graph".to_owned()))?;

        let id = SubgraphId::from(state.graph.subgraphs.push_return_idx(Subgraph {
            name: subgraph_name,
            join_graph_enum_value: join_graph_enum_value_name,
            url,
        }));
        state.graph_by_enum_str.insert(sdl_name, id);
        state.graph_by_name.insert(name, id);
    }

    Ok(())
}

fn ingest_extension_link_enum<'a>(
    namespace: Option<StringId>,
    type_name_id: StringId,
    description: Option<StringId>,
    type_name: &'a str,
    enm: &'a ast::EnumType,
    state: &mut State<'a>,
) -> Result<(), DomainError> {
    use directive::{ExtensionLink, parse_extension_link};

    let enum_definition_id = state.graph.push_enum_definition(EnumDefinitionRecord {
        namespace,
        name: type_name_id,
        directives: Vec::new(),
        description,
    });

    state
        .definition_names
        .insert(type_name, Definition::Enum(enum_definition_id));

    for value in &enm.values {
        let description = value
            .node
            .description
            .as_ref()
            .map(|d| state.insert_string(&d.node));

        let directive = value
            .node
            .directives
            .iter()
            .find(|directive| directive.node.name.node.as_str() == EXTENSION_LINK_DIRECTIVE)
            .ok_or_else(|| {
                DomainError(format!(
                    "Missing @{EXTENSION_LINK_DIRECTIVE} directive on {EXTENSION_LINK_ENUM} enum value."
                ))
            })?;

        let ExtensionLink {
            url,
            schema_directives,
        } = parse_extension_link(&directive.node, state)?;
        let url = state.insert_string(&url);

        let value_string_id = state.insert_string(&*value.node.value.node);
        let enum_value_id = state.graph.push_enum_value(EnumValueRecord {
            enum_id: enum_definition_id,
            value: value_string_id,
            directives: Vec::new(),
            description,
        });

        state
            .enum_values_map
            .insert((enum_definition_id, value_string_id), enum_value_id);

        let extension_id = state.graph.push_extension(Extension {
            url,
            enum_value_id,
            schema_directives,
        });

        state
            .extension_by_enum_value_str
            .insert(&*value.node.value.node, extension_id);
    }

    state.extensions_loaded = true;

    Ok(())
}

trait VecExt<T> {
    fn push_return_idx(&mut self, elem: T) -> usize;
}

impl<T> VecExt<T> for Vec<T> {
    fn push_return_idx(&mut self, elem: T) -> usize {
        let idx = self.len();
        self.push(elem);
        idx
    }
}

#[cfg(test)]
#[test]
fn test_from_sdl() {
    FederatedGraph::from_sdl(r#"
        schema
          @link(url: "https://specs.apollo.dev/link/v1.0")
          @link(url: "https://specs.apollo.dev/join/v0.3", for: EXECUTION)
        {
          query: Query
        }

        directive @join__enumValue(graph: join__Graph!) repeatable on ENUM_VALUE

        directive @join__field(graph: join__Graph, requires: join__FieldSet, provides: join__FieldSet, type: String, external: Boolean, override: String, usedOverridden: Boolean) repeatable on FIELD_DEFINITION | INPUT_FIELD_DEFINITION

        directive @join__graph(name: String!, url: String!) on ENUM_VALUE

        directive @join__implements(graph: join__Graph!, interface: String!) repeatable on OBJECT | INTERFACE

        directive @join__type(graph: join__Graph!, key: join__FieldSet, extension: Boolean! = false, resolvable: Boolean! = true, isInterfaceObject: Boolean! = false) repeatable on OBJECT | INTERFACE | UNION | ENUM | INPUT_OBJECT | SCALAR

        directive @join__unionMember(graph: join__Graph!, member: String!) repeatable on UNION

        directive @link(url: String, as: String, for: link__Purpose, import: [link__Import]) repeatable on SCHEMA

        scalar join__FieldSet

        enum join__Graph {
          ACCOUNTS @join__graph(name: "accounts", url: "http://accounts:4001/graphql")
          INVENTORY @join__graph(name: "inventory", url: "http://inventory:4002/graphql")
          PRODUCTS @join__graph(name: "products", url: "http://products:4003/graphql")
          REVIEWS @join__graph(name: "reviews", url: "http://reviews:4004/graphql")
        }

        scalar link__Import

        enum link__Purpose {
          SECURITY
          EXECUTION
        }

        type Product
          @join__type(graph: INVENTORY, key: "upc")
          @join__type(graph: PRODUCTS, key: "upc")
          @join__type(graph: REVIEWS, key: "upc")
        {
          upc: String!
          weight: Int @join__field(graph: INVENTORY, external: true) @join__field(graph: PRODUCTS)
          price: Int @join__field(graph: INVENTORY, external: true) @join__field(graph: PRODUCTS)
          inStock: Boolean @join__field(graph: INVENTORY)
          shippingEstimate: Int @join__field(graph: INVENTORY, requires: "price weight")
          name: String @join__field(graph: PRODUCTS)
          reviews: [Review] @join__field(graph: REVIEWS)
        }

        type Query
          @join__type(graph: ACCOUNTS)
          @join__type(graph: INVENTORY)
          @join__type(graph: PRODUCTS)
          @join__type(graph: REVIEWS)
        {
          me: User @join__field(graph: ACCOUNTS)
          user(id: ID!): User @join__field(graph: ACCOUNTS)
          users: [User] @join__field(graph: ACCOUNTS)
          topProducts(first: Int = 5): [Product] @join__field(graph: PRODUCTS)
        }

        type Review
          @join__type(graph: REVIEWS, key: "id")
        {
          id: ID!
          body: String
          product: Product
          author: User @join__field(graph: REVIEWS, provides: "username")
        }

        type User
          @join__type(graph: ACCOUNTS, key: "id")
          @join__type(graph: REVIEWS, key: "id")
        {
          id: ID!
          name: String @join__field(graph: ACCOUNTS)
          username: String @join__field(graph: ACCOUNTS) @join__field(graph: REVIEWS, external: true)
          birthday: Int @join__field(graph: ACCOUNTS)
          reviews: [Review] @join__field(graph: REVIEWS)
        }
    "#).unwrap();
}
