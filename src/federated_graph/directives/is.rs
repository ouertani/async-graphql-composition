use crate::serde::const_value_to_json_value;
use async_graphql_value::ConstValue;
use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct IsDirective {
    pub field: String,
}

impl IsDirective {
    pub(crate) fn from_const_value(value: ConstValue) -> Result<Self, serde_json::Error> {
        let json = const_value_to_json_value("field", &value);
        serde_json::from_value(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is() {
        let json = serde_json::json!({"field": "someField"});
        let directive: IsDirective = serde_json::from_value(json).unwrap();
        assert_eq!(directive.field, "someField");
    }
}
