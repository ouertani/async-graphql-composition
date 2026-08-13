use crate::serde::const_value_to_json_value;
use async_graphql_value::ConstValue;
use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct DeprecatedDirective {
    pub reason: Option<String>,
}

impl DeprecatedDirective {
    pub(crate) fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub(crate) fn from_const_value(value: ConstValue) -> Result<Self, serde_json::Error> {
        let json = const_value_to_json_value("_reason", &value);
        serde_json::from_value(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parsing_no_reason() {
        let json = serde_json::json!({});
        let value: DeprecatedDirective = serde_json::from_value(json).unwrap();
        assert_eq!(value.reason, None);
    }

    #[test]
    fn test_parsing_with_version() {
        let json = serde_json::json!({"reason": "because I wanted to"});
        let value: DeprecatedDirective = serde_json::from_value(json).unwrap();
        assert_eq!(value.reason, Some("because I wanted to".to_string()));
    }
}
