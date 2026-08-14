pub(super) trait IntoJson {
    fn into_json(&self) -> Option<serde_json::Value>;
}

impl IntoJson for async_graphql_value::ConstValue {
    fn into_json(&self) -> Option<serde_json::Value> {
        use async_graphql_value::ConstValue as Cv;
        use serde_json::Value;

        match self {
            Cv::Null => Some(Value::Null),
            Cv::Number(n) => {
                let json_value = n
                    .as_f64()
                    .and_then(|f| serde_json::Number::from_f64(f))
                    .map(Value::Number)
                    .unwrap_or(Value::Null);
                Some(json_value)
            }
            Cv::String(s) => Some(Value::String(s.to_string())),
            Cv::Boolean(b) => Some(Value::Bool(*b)),
            Cv::Enum(e) => Some(Value::String(e.to_string())),
            Cv::Binary(b) => Some(Value::String(String::from_utf8(b.to_vec()).ok()?)),
            Cv::List(list) => {
                let values: Vec<Value> = list
                    .iter()
                    .filter_map(|value| {
                        <async_graphql_value::ConstValue as IntoJson>::into_json(value)
                    })
                    .collect();
                Some(Value::Array(values))
            }
            Cv::Object(obj) => {
                let map: serde_json::Map<String, Value> = obj
                    .iter()
                    .filter_map(|(k, v)| v.into_json().map(|val| (k.to_string(), val)))
                    .collect();
                Some(Value::Object(map))
            }
        }
    }
}

impl IntoJson for Vec<async_graphql_value::ConstValue> {
    fn into_json(&self) -> Option<serde_json::Value> {
        use serde_json::Value;
        let values: Vec<_> = self.iter().filter_map(|v| v.into_json()).collect();
        Some(Value::Array(values))
    }
}

impl IntoJson for indexmap::IndexMap<async_graphql_value::Name, async_graphql_value::ConstValue> {
    fn into_json(&self) -> Option<serde_json::Value> {
        use serde_json::Value;
        let map: serde_json::Map<String, Value> = self
            .iter()
            .filter_map(|(k, v)| v.into_json().map(|val| (k.to_string(), val)))
            .collect();
        Some(Value::Object(map))
    }
}
