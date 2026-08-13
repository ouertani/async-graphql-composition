use crate::federated_graph as federated;
use serde::Deserialize;

pub(crate) struct LinkDirective {
    pub(crate) url: federated::StringId,
    pub(crate) imports: Vec<federated::StringId>,
}

/// directive @link(
///   url: String!,
///   as: String,
///   import: [Import],
///   for: Purpose)
///   repeatable on SCHEMA
///
/// Source: https://specs.apollo.dev/link/v1.0/
pub struct LinkDirectiveDeserialize<'a> {
    pub url: &'a str,
    pub r#as: Option<&'a str>,
    pub import: Option<Vec<Import<'a>>>,
    #[expect(unused)]
    pub r#for: Option<Purpose>,
}

impl<'a> LinkDirectiveDeserialize<'a> {
    pub(crate) fn from_directive_arguments(
        arguments: &'a [(async_graphql_value::Name, async_graphql_value::ConstValue)],
    ) -> Result<Self, String> {
        let mut url = None;
        let mut r#as = None;
        let mut import = None;
        let mut r#for = None;

        for (name, value) in arguments {
            let name_str: &str = name;
            if name_str == "url" {
                let str_val = match value {
                    async_graphql_value::ConstValue::String(s) => &**s,
                    _ => return Err("Bad `url` argument in `@link` directive".to_owned()),
                };
                url = Some(str_val);
            } else if name_str == "as" {
                let str_val = match value {
                    async_graphql_value::ConstValue::String(s) => &**s,
                    _ => return Err("Bad `as` argument in `@link` directive".to_owned()),
                };
                r#as = Some(str_val);
            } else if name_str == "for" {
                r#for = Some(parse_purpose(value)?);
            } else if name_str == "import" {
                import = Some(parse_import_list(value)?);
            } else {
                return Err(format!(
                    "Unknown argument `{name_str}` in `@link` directive"
                ));
            }
        }

        let Some(url) = url else {
            return Err("Missing `url` argument in `@link` directive".to_owned());
        };

        Ok(LinkDirectiveDeserialize {
            url,
            r#as,
            import,
            r#for,
        })
    }
}

fn parse_import_list(value: &async_graphql_value::ConstValue) -> Result<Vec<Import<'_>>, String> {
    let items = match value {
        async_graphql_value::ConstValue::List(list) => list,
        async_graphql_value::ConstValue::Object(obj) => {
            let item = import_object_from_map(obj)?;
            return Ok(vec![item]);
        }
        _ => return parse_import(value).map(|v| vec![v]),
    };

    items.iter().map(parse_import).collect()
}

fn import_object_from_map(
    obj: &indexmap::IndexMap<async_graphql_value::Name, async_graphql_value::ConstValue>,
) -> Result<Import<'_>, String> {
    let mut fields: indexmap::IndexMap<&str, &async_graphql_value::ConstValue> =
        obj.iter().map(|(k, v)| (&**k, v)).collect();

    if fields.len() > 2 {
        return Err("Bad import".to_owned());
    }

    let Some(name) = fields.remove("name").and_then(|v| match v {
        async_graphql_value::ConstValue::String(s) => Some(s.as_str()),
        _ => None,
    }) else {
        return Err("Bad import".to_owned());
    };

    let r#as = fields
        .remove("as")
        .map(|v| match v {
            async_graphql_value::ConstValue::String(s) => Ok(s.as_str()),
            _ => Err("Bad import".to_owned()),
        })
        .transpose()?;

    Ok(Import::Qualified(QualifiedImport { name, r#as }))
}

fn parse_purpose(value: &async_graphql_value::ConstValue) -> Result<Purpose, String> {
    let str_val = match value {
        async_graphql_value::ConstValue::String(s) => s.as_str(),
        _ => return Err("Bad purpose".to_owned()),
    };

    match str_val {
        "SECURITY" => Ok(Purpose::Security),
        "EXECUTION" => Ok(Purpose::Execution),
        _ => Err("Bad purpose".to_owned()),
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum Purpose {
    Security,
    Execution,
}

#[derive(Debug)]
pub enum Import<'a> {
    String(&'a str),
    Qualified(QualifiedImport<'a>),
}

#[derive(Debug)]
pub struct QualifiedImport<'a> {
    pub name: &'a str,
    pub r#as: Option<&'a str>,
}

fn parse_import(value: &async_graphql_value::ConstValue) -> Result<Import<'_>, String> {
    if let async_graphql_value::ConstValue::String(s) = value {
        return Ok(Import::String(s.as_str()));
    }

    if let async_graphql_value::ConstValue::Object(obj) = value {
        return import_object_from_map(obj);
    }

    Err("Bad import".to_owned())
}
