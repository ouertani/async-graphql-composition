use crate::serde::const_value_to_json_value;
use async_graphql_value::ConstValue;
use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct CostDirective {
    pub weight: i32,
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

impl CostDirective {
    pub(crate) fn from_const_value(value: ConstValue) -> Result<Self, serde_json::Error> {
        let json = const_value_to_json_value("weight", &value);
        serde_json::from_value(json)
    }
}

impl ListSizeDirective {
    pub(crate) fn from_const_value(value: ConstValue) -> Result<Self, serde_json::Error> {
        let json = const_value_to_json_value("listSize", &value);
        serde_json::from_value(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parsing_cost() {
        let json = serde_json::json!({"weight": 1});
        let value: CostDirective = serde_json::from_value(json).unwrap();
        assert_eq!(value.weight, 1);
    }
}
