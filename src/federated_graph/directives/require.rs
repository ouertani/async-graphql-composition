use crate::serde::const_value_to_json_value;
use async_graphql_value::ConstValue;
use serde::Deserialize;

/// The composite spec `@require` directive, but in the context of a federated schema. Not to be confused with the federation `@requires` directive.
///
/// Reference: https://github.com/graphql/composite-schemas-spec/blob/main/spec/Section%202%20--%20Source%20Schema.md#require
#[derive(Deserialize, Debug)]
pub struct RequireDirective {
    pub field: String,
}

impl RequireDirective {
    pub(crate) fn from_const_value(value: ConstValue) -> Result<Self, serde_json::Error> {
        let json = const_value_to_json_value("field", &value);
        serde_json::from_value(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_require() {
        // Federation AST migrated to async_graphql_parser, placeholder removed
        // Verify the struct deserializes from JSON
        let json = serde_json::json!({"field": "someField"});
        let directive: RequireDirective = serde_json::from_value(json).unwrap();
        assert_eq!(directive.field, "someField");
    }
}
