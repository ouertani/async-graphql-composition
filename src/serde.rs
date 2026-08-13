use async_graphql_value::ConstValue;

/// Converts a `ConstValue` to a `serde_json::Value` for serde-compatible deserialization.
pub fn const_value_to_json_value(_name: &str, value: &ConstValue) -> serde_json::Value {
    match value {
        ConstValue::Null => serde_json::Value::Null,
        ConstValue::String(s) => {
            serde_json::to_value(s).unwrap_or(serde_json::Value::String(s.clone()))
        }
        ConstValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                serde_json::Value::Number(serde_json::Number::from(i))
            } else if let Some(f) = n.as_f64() {
                serde_json::Number::from_f64(f)
                    .map_or(serde_json::Value::Null, serde_json::Value::Number)
            } else {
                serde_json::Value::Null
            }
        }
        ConstValue::Boolean(b) => serde_json::Value::Bool(*b),
        ConstValue::Enum(e) => serde_json::Value::String(e.to_string()),
        ConstValue::Object(entries) => {
            let mut object = serde_json::Map::with_capacity(entries.len());
            for (key, val) in entries {
                let key_str = &**key;
                let json_val = const_value_to_json_value(key_str, val);
                object.insert(key_str.to_string(), json_val);
            }
            serde_json::Value::Object(object)
        }
        ConstValue::List(items) => {
            let array: Vec<_> = items
                .iter()
                .map(|v| const_value_to_json_value("", v))
                .collect();
            serde_json::Value::Array(array)
        }
        ConstValue::Binary(_) => serde_json::Value::Null,
    }
}

/// Parses a `ConstValue` into arbitrary `serde`-deserialize types using it as a wrapper around `serde_json::Value`
pub fn parse_value<T: serde::de::DeserializeOwned>(
    name: &str,
    const_value: &ConstValue,
) -> Result<T, serde_json::Error> {
    let json = const_value_to_json_value(name, const_value);
    serde_json::from_value(json)
}

/// Parses a reference to a `ConstValue` into arbitrary `serde`-deserialize types.
pub fn parse_value_opt<T: serde::de::DeserializeOwned>(
    const_value: Option<&ConstValue>,
) -> Option<Result<T, serde_json::Error>> {
    const_value.map(|v| parse_value("", v))
}
