use async_graphql_parser::Positioned;
use async_graphql_value::{ConstValue as CVal, Name};

pub(super) fn get_argument<'a>(
    dir: &'a async_graphql_parser::types::ConstDirective,
    name: &str,
) -> Option<&'a Positioned<CVal>> {
    dir.arguments.get_argument(name)
}

pub(super) fn extract_str(arg: &Positioned<CVal>) -> Option<&str> {
    match arg {
        CVal::String(s) => Some(s.as_ref()),
        _ => None,
    }
}

pub(super) fn extract_bool(arg: &Positioned<CVal>) -> Option<bool> {
    match arg {
        CVal::Boolean(b) => Some(*b),
        _ => None,
    }
}

pub(super) fn extract_enum_name(arg: &Positioned<CVal>) -> &str {
    match arg {
        CVal::Enum(e) => e.as_str(),
        _ => "",
    }
}

pub(super) fn extract_list<'a>(arg: &'a Positioned<CVal>) -> Option<&'a Vec<CVal>> {
    match arg {
        CVal::List(list) => Some(list),
        _ => None,
    }
}

pub(super) fn extract_object(arg: &Positioned<CVal>) -> Option<&async_graphql_value::IndexMap<Name, CVal>> {
    match arg {
        CVal::Object(map) => Some(map),
        _ => None,
    }
}

pub(super) fn get_argument_from_object<'a>(
    obj: &'a async_graphql_value::IndexMap<Name, CVal>,
    name: &str,
) -> Option<&'a Positioned<CVal>> {
    obj.get(name)
}
