use crate::federated_graph::{FieldId, InputValueDefinitionId};

use serde::Deserialize;

#[derive(Clone, PartialEq, PartialOrd, Debug)]
pub struct ListSize {
    pub assumed_size: Option<u32>,
    pub slicing_arguments: Vec<InputValueDefinitionId>,
    pub sized_fields: Vec<FieldId>,
    pub require_one_slicing_argument: bool,
}

#[derive(Deserialize, Debug, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ListSizeDirective {
    pub assumed_size: Option<u32>,
    pub slicing_arguments: Vec<String>,
    pub sized_fields: Vec<String>,
    #[serde(default = "default_true")]
    pub require_one_slicing_argument: bool,
}

fn default_true() -> bool {
    true
}

impl ListSizeDirective {
    pub fn merge(self, other: ListSizeDirective) -> Self {
        let mut slicing_arguments = self.slicing_arguments;
        slicing_arguments.extend(other.slicing_arguments);

        let mut sized_fields = self.sized_fields;
        sized_fields.extend(other.sized_fields);

        ListSizeDirective {
            assumed_size: match (self.assumed_size, other.assumed_size) {
                (Some(lhs), Some(rhs)) => Some(std::cmp::max(lhs, rhs)),
                (lhs, rhs) => lhs.or(rhs),
            },
            slicing_arguments,
            sized_fields,
            require_one_slicing_argument: self.require_one_slicing_argument
                || other.require_one_slicing_argument,
        }
    }
}
