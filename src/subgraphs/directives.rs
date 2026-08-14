mod directive_definition;
mod record;

pub(crate) use self::{directive_definition::*, record::*};

use super::*;
use crate::federated_graph::ListSizeDirective;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct DirectiveSiteId(usize);

impl From<usize> for DirectiveSiteId {
    fn from(value: usize) -> Self {
        DirectiveSiteId(value)
    }
}

type Arguments = Vec<(StringId, Value)>;

#[derive(Debug, PartialEq, PartialOrd, Clone)]
pub(crate) enum Value {
    String(StringId),
    Int(i64),
    Float(f64),
    Boolean(bool),
    Enum(StringId),
    Object(Vec<(StringId, Value)>),
    List(Vec<Value>),
    Null,
}

#[derive(Default)]
pub(super) struct Directives {
    site_id_counter: usize,

    deprecated: BTreeMap<DirectiveSiteId, Deprecated>,
    r#override: BTreeMap<DirectiveSiteId, OverrideDirective>,
    provides: BTreeMap<DirectiveSiteId, Vec<Selection>>,
    requires: BTreeMap<DirectiveSiteId, Vec<Selection>>,

    requires_scopes: BTreeSet<(DirectiveSiteId, Vec<StringId>)>,
    policies: BTreeSet<(DirectiveSiteId, Vec<StringId>)>,

    authenticated: HashSet<DirectiveSiteId>,
    inaccessible: HashSet<DirectiveSiteId>,
    one_of: HashSet<DirectiveSiteId>,
    shareable: HashSet<DirectiveSiteId>,
    external: HashSet<DirectiveSiteId>,
    interface_object: HashSet<DirectiveSiteId>,

    tags: BTreeSet<(DirectiveSiteId, StringId)>,

    costs: BTreeMap<DirectiveSiteId, i32>,
    list_sizes: BTreeMap<DirectiveSiteId, ListSizeDirective>,

    pub(super) directive_definitions: Vec<DirectiveDefinition>,
    composed_directives: HashSet<(SubgraphId, StringId)>,

    /// Directives that can go straight to composition IR.
    ir_directives: Vec<(DirectiveSiteId, crate::composition_ir::Directive)>,
    pub(super) extra_directives: Vec<ExtraDirectiveRecord>,
    extra_directives_on_schema_definition: Vec<(SubgraphId, ExtraDirectiveRecord)>,
}

impl Subgraphs {
    pub(crate) fn directive_definitions(&self) -> &[DirectiveDefinition] {
        &self.directives.directive_definitions
    }

    pub(crate) fn insert_authenticated(&mut self, id: DirectiveSiteId) {
        self.directives.authenticated.insert(id);
    }

    pub(crate) fn insert_composed_directive(
        &mut self,
        subgraph_id: SubgraphId,
        directive_name: StringId,
    ) {
        self.directives
            .composed_directives
            .insert((subgraph_id, directive_name));
    }

    pub(crate) fn is_composed_directive(&self, subgraph_id: SubgraphId, name_id: StringId) -> bool {
        self.directives
            .composed_directives
            .contains(&(subgraph_id, name_id))
    }

    pub(crate) fn push_extra_directive_on_schema_definition(
        &mut self,
        subgraph_id: SubgraphId,
        directive: ExtraDirectiveRecord,
    ) {
        self.directives
            .extra_directives_on_schema_definition
            .push((subgraph_id, directive));
    }

    pub(crate) fn iter_extra_directives_on_schema_definition(
        &self,
    ) -> impl Iterator<Item = &(SubgraphId, ExtraDirectiveRecord)> {
        self.directives.extra_directives_on_schema_definition.iter()
    }

    /// Push a directive that can go straight to composition IR.
    pub(crate) fn push_ir_directive(
        &mut self,
        directive_site_id: DirectiveSiteId,
        directive: crate::composition_ir::Directive,
    ) {
        self.directives
            .ir_directives
            .push((directive_site_id, directive));
    }

    pub(crate) fn new_directive_site(&mut self) -> DirectiveSiteId {
        let id = DirectiveSiteId(self.directives.site_id_counter);
        self.directives.site_id_counter += 1;
        id
    }

    pub(crate) fn set_external(&mut self, id: DirectiveSiteId) {
        self.directives.external.insert(id);
    }

    pub(crate) fn set_inaccessible(&mut self, id: DirectiveSiteId) {
        self.directives.inaccessible.insert(id);
    }

    pub(crate) fn set_one_of(&mut self, id: DirectiveSiteId) {
        self.directives.one_of.insert(id);
    }

    pub(crate) fn set_interface_object(&mut self, id: DirectiveSiteId) {
        self.directives.interface_object.insert(id);
    }

    pub(crate) fn set_override(&mut self, id: DirectiveSiteId, directive: OverrideDirective) {
        self.directives.r#override.insert(id, directive);
    }

    pub(crate) fn set_shareable(&mut self, id: DirectiveSiteId) {
        self.directives.shareable.insert(id);
    }
}

impl DirectiveSiteId {
    pub(crate) fn authenticated(&self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.authenticated.contains(self)
    }

    pub(crate) fn deprecated<'a>(&self, subgraphs: &'a Subgraphs) -> Option<&'a Deprecated> {
        subgraphs.directives.deprecated.get(self)
    }

    pub(crate) fn external(&self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.external.contains(self)
    }

    pub(crate) fn inaccessible(&self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.inaccessible.contains(self)
    }

    pub(crate) fn interface_object(&self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.interface_object.contains(self)
    }

    pub(crate) fn iter_extra_directives(
        self,
        subgraphs: &Subgraphs,
    ) -> impl Iterator<Item = ExtraDirective<'_>> {
        let instances = &subgraphs.directives.extra_directives;
        let partition_point = instances.partition_point(|record| record.directive_site_id < self);

        instances[partition_point..]
            .iter()
            .take_while(move |record| record.directive_site_id == self)
            .enumerate()
            .map(move |(idx, record)| ExtraDirective {
                id: (partition_point + idx).into(),
                record,
            })
    }

    pub(crate) fn iter_ir_directives(
        self,
        subgraphs: &Subgraphs,
    ) -> impl Iterator<Item = &crate::composition_ir::Directive> {
        let instances = &subgraphs.directives.ir_directives;
        let partition_point =
            instances.partition_point(|(directive_site_id, _)| *directive_site_id < self);

        instances[partition_point..]
            .iter()
            .take_while(move |(directive_site_id, _)| *directive_site_id == self)
            .map(|(_, record)| record)
    }

    pub(crate) fn one_of(self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.one_of.contains(&self)
    }

    pub(crate) fn shareable(self, subgraphs: &Subgraphs) -> bool {
        subgraphs.directives.shareable.contains(&self)
    }

    /// ```graphql
    /// type MyObject {
    ///   id: ID!
    ///   others: [OtherObject!] @provides("size weight")
    ///                          ^^^^^^^^^^^^^^^^^^^^^^^^
    /// }
    /// ```
    pub(crate) fn provides(self, subgraphs: &Subgraphs) -> Option<&[Selection]> {
        subgraphs
            .directives
            .provides
            .get(&self)
            .map(|provides| &**provides)
    }

    /// ```graphql
    /// extend type Farm @federation__key(fields: "id") {
    ///   id: ID! @federation__external
    ///   chiliId: ID! @federation__external
    ///   chiliDetails: ChiliVariety @federation__requires(fields: "chiliId")
    ///                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    /// }
    /// ```
    pub(crate) fn requires(self, subgraphs: &Subgraphs) -> Option<&[Selection]> {
        subgraphs
            .directives
            .requires
            .get(&self)
            .map(|requires| &**requires)
    }

    /// ```graphql
    /// type Query {
    ///   getRandomMammoth: Mammoth @override(from: "steppe")
    ///                             ^^^^^^^^^^^^^^^^^^^^^^^^^
    /// }
    /// ```
    pub(crate) fn r#override(self, subgraphs: &Subgraphs) -> Option<&OverrideDirective> {
        subgraphs.directives.r#override.get(&self)
    }

    pub(crate) fn policies(self, subgraphs: &Subgraphs) -> impl Iterator<Item = &[StringId]> {
        subgraphs
            .directives
            .policies
            .range((self, vec![])..)
            .take_while(move |(site, _)| *site == self)
            .map(|(_, policies)| policies.as_slice())
    }

    pub(crate) fn requires_scopes(
        self,
        subgraphs: &Subgraphs,
    ) -> impl Iterator<Item = &[StringId]> {
        subgraphs
            .directives
            .requires_scopes
            .range((self, vec![])..)
            .take_while(move |(site, _)| *site == self)
            .map(|(_, scopes)| scopes.as_slice())
    }

    pub(crate) fn cost(self, subgraphs: &Subgraphs) -> Option<i32> {
        subgraphs.directives.costs.get(&self).copied()
    }

    pub(crate) fn list_size(self, subgraphs: &Subgraphs) -> Option<&ListSizeDirective> {
        subgraphs.directives.list_sizes.get(&self)
    }

    /// ```graphql
    /// type Query {
    ///     findManyUser(
    ///       filters: FindManyUserFilter?,
    ///       searchQuery: String?
    ///     ): [User!]! @tag(name: "Taste") @tag(name: "the") @tag(name: "Rainbow")
    ///                 ^^^^^^^^^^^^^^^^^^^ ^^^^^^^^^^^^^^^^^ ^^^^^^^^^^^^^^^^^^^^^^
    /// }
    /// ```
    pub(crate) fn tags(self, subgraphs: &Subgraphs) -> impl Iterator<Item = StringId> {
        subgraphs
            .directives
            .tags
            .range((self, StringId::MIN)..(self, StringId::MAX))
            .map(|(_, tag)| *tag)
    }
}

#[derive(Debug)]
pub(crate) struct OverrideDirective {
    pub(crate) from: StringId,
    pub(crate) label: Option<StringId>,
}

/// Corresponds to an `@deprecated` directive.
pub(crate) struct Deprecated {
    pub(crate) reason: Option<StringId>,
}

impl SubgraphId {
    pub(crate) fn iter_directive_definitions(
        self,
        subgraphs: &Subgraphs,
    ) -> impl Iterator<Item = View<'_, DirectiveDefinitionId, DirectiveDefinition>> {
        let start = subgraphs
            .directives
            .directive_definitions
            .partition_point(|def| def.subgraph_id < self);

        subgraphs.directives.directive_definitions[start..]
            .iter()
            .take_while(move |def| def.subgraph_id == self)
            .enumerate()
            .map(move |(idx, record)| View {
                id: (start + idx).into(),
                record,
            })
    }
}
