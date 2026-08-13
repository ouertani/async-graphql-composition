pub(super) trait IntoJson {
    fn into_json(self) -> Option<serde_json::Value>;
}

impl IntoJson for async_graphql_value::ConstValue {
    fn into_json(self) -> Option<serde_json::Value> {
        use async_graphql_value::ConstValue as Cv;
        use serde_json::Value;

        Some(match self {
            Cv::Null => Value::Null,
            Cv::Number(n) => Value::Number(serde_json::Number::from_f64(n.as_f64()).unwrap()),
            Cv::String(s) => Value::String(s.to_string()),
            Cv::Boolean(b) => Value::Bool(b),
            Cv::Enum(e) => Value::String(e.to_string()),
            Cv::List(list) => Value::Array(
                list.into_iter()
                    .map(|value| value.into_json())
                    .collect::<Option<Vec<_>>>()?,
            ),
            Cv::Object(obj) => Value::Object(
                obj.into_iter()
                    .map(|(k, v)| Some((k.to_string(), v.into_json()?)))
                    .collect::<Option<serde_json::Map<_, _>>>()?,
            ),
            Cv::Binary(b) => Value::String(String::from_utf8(b.to_vec()).ok()?),
        })
    }
}
