mod extension;
mod federation;
mod link;
mod list_size;
mod r#override;

use crate::federated_graph::{StringId, SubgraphId, Value};

pub(crate) use self::{extension::*, federation::*, link::*, list_size::*, r#override::*};

#[derive(PartialEq, PartialOrd, Clone, Debug)]
pub(crate) enum Directive {
    Authenticated,
    CompositeLookup { graph: SubgraphId },
    CompositeDerive { graph: SubgraphId },
    CompositeInternal { graph: SubgraphId },
    CompositeRequire { graph: SubgraphId, field: StringId },
    CompositeIs { graph: SubgraphId, field: StringId },
    Deprecated { reason: Option<StringId> },
    OneOf,
    Inaccessible,
    Policy(Vec<Vec<StringId>>),
    RequiresScopes(Vec<Vec<StringId>>),
    Cost { weight: i32 },
    JoinGraph(JoinGraphDirective),
    JoinField(JoinFieldDirective),
    JoinType(JoinTypeDirective),
    JoinUnionMember(JoinUnionMemberDirective),
    JoinImplements(JoinImplementsDirective),
    JoinEnumValue(JoinEnumValueDirective),
    Other(OtherDirective),
    ListSize(ListSize),

    ExtensionDirective(ExtensionDirective),
}

impl From<JoinFieldDirective> for Directive {
    fn from(d: JoinFieldDirective) -> Self {
        Self::JoinField(d)
    }
}

impl From<JoinTypeDirective> for Directive {
    fn from(d: JoinTypeDirective) -> Self {
        Self::JoinType(d)
    }
}

impl Directive {
    pub fn as_join_type(&self) -> Option<&JoinTypeDirective> {
        match self {
            Directive::JoinType(d) => Some(d),
            _ => None,
        }
    }
}

#[derive(PartialEq, PartialOrd, Debug, Clone)]
pub(crate) struct OtherDirective {
    pub(crate) name: StringId,
    pub(crate) arguments: Vec<(StringId, Value)>,
}
