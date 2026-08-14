use async_graphql_value::{ConstValue as CVal, Name};

pub(super) use crate::federated_graph::from_sdl::arguments::get_argument;

pub(super) fn extract_str(arg: &CVal) -> Option<&str> {
    match arg {
        CVal::String(s) => Some(s.as_ref()),
        _ => None,
    }
}

pub(super) fn extract_bool(arg: &CVal) -> Option<bool> {
    match arg {
        CVal::Boolean(b) => Some(*b),
        _ => None,
    }
}

pub(super) fn extract_enum_name(arg: &CVal) -> Option<&str> {
    match arg {
        CVal::Enum(e) => Some(e.as_ref()),
        _ => None,
    }
}

pub(super) fn extract_str_from_cval(arg: &CVal) -> Option<&str> {
    match arg {
        CVal::String(s) => Some(s.as_ref()),
        CVal::Enum(e) => Some(e.as_ref()),
        _ => None,
    }
}

pub(super) fn extract_list<'a>(arg: &'a CVal) -> Option<&'a Vec<CVal>> {
    match arg {
        CVal::List(list) => Some(list),
        _ => None,
    }
}

pub(super) fn extract_object(arg: &CVal) -> Option<&indexmap::IndexMap<Name, CVal>> {
    match arg {
        CVal::Object(map) => Some(map),
        _ => None,
    }
}

pub(super) fn get_argument_from_object<'a>(
    obj: &'a indexmap::IndexMap<Name, CVal>,
    name: &str,
) -> Option<&'a CVal> {
    let name = Name::new(name);
    obj.get(&name)
}
