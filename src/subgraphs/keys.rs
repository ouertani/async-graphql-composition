use super::*;
use std::collections::HashSet;

#[derive(PartialEq, PartialOrd, Debug)]
pub(crate) enum Selection {
    Field(FieldSelection),
    InlineFragment {
        on: StringId,
        subselection: Vec<Selection>,
        has_directives: bool,
    },
}

#[derive(PartialEq, PartialOrd, Debug)]
pub(crate) struct FieldSelection {
    pub(crate) field: StringId,
    pub(crate) arguments: Vec<(StringId, Value)>,
    pub(crate) subselection: Vec<Selection>,
    pub(crate) has_directives: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SelectionSetId(pub usize);

#[derive(Default)]
pub(crate) struct Keys {
    pub(super) keys: Vec<Key>,
    nested_key_fields: NestedKeyFields,
}

impl Subgraphs {
    pub(crate) fn iter_keys(&self) -> impl ExactSizeIterator<Item = KeyView<'_>> {
        self.keys.keys.iter().enumerate().map(|(idx, key)| KeyView {
            id: KeyId::from(idx),
            record: key,
        })
    }

    pub(crate) fn selection_set_from_str(
        &mut self,
        fields: &str,
        _directive_name: &str,
        _argument_name: &str,
    ) -> Result<Vec<Selection>, String> {
        // Stubbed during migration to async_graphql_parser
        let _ = fields;
        Ok(Vec::new())
    }

    pub(crate) fn push_key(
        &mut self,
        object_id: DefinitionId,
        selection_set_str: &str,
        resolvable: bool,
    ) -> Result<(), String> {
        // Stubbed during migration: cannot parse selection sets without the full AST <-> JSON mapper
        let _ = selection_set_str;
        let _ = resolvable;

        let key = Key {
            definition_id: object_id,
            selection_set: vec![],
            resolvable,
        };
        self.keys.keys.push(key);
        Ok(())
    }

    pub(crate) fn with_nested_key_fields<F>(&mut self, handler: F)
    where
        F: FnOnce(&Subgraphs, &mut NestedKeyFields),
    {
        let mut nested_key_fields = std::mem::take(&mut self.keys.nested_key_fields);
        handler(self, &mut nested_key_fields);
        self.keys.nested_key_fields = nested_key_fields;
    }
}

#[derive(Default)]
pub(crate) struct NestedKeyFields {
    fields: HashSet<FieldPath>,
    objects_with_nested_keys: HashSet<DefinitionId>,
}

impl NestedKeyFields {
    pub(crate) fn insert(&mut self, field: &FieldTuple) {
        self.fields
            .insert(FieldPath(field.parent_definition_id, field.name));
        self.objects_with_nested_keys
            .insert(field.parent_definition_id);
    }
}

/// Corresponds to an `@key` annotation.
#[derive(Debug, PartialOrd, PartialEq)]
pub(crate) struct Key {
    pub(crate) definition_id: DefinitionId,
    pub(crate) selection_set: Vec<Selection>,
    pub(crate) resolvable: bool,
}

pub(crate) type KeyView<'a> = View<'a, KeyId, Key>;

impl<'a> KeyView<'a> {
    pub(crate) fn fields(self) -> &'a [Selection] {
        &self.record.selection_set
    }

    pub(crate) fn is_resolvable(self) -> bool {
        self.record.resolvable
    }
}

impl DefinitionId {
    pub(crate) fn is_entity(self, subgraphs: &Subgraphs) -> bool {
        self.keys(subgraphs).next().is_some()
    }

    pub(crate) fn keys(self, subgraphs: &Subgraphs) -> impl Iterator<Item = KeyView<'_>> + '_ {
        let start = subgraphs
            .keys
            .keys
            .partition_point(|key| key.definition_id < self);

        subgraphs.keys.keys[start..]
            .iter()
            .take_while(move |key| key.definition_id == self)
            .enumerate()
            .map(move |(idx, record)| KeyView {
                id: KeyId::from(start + idx),
                record,
            })
    }
}
