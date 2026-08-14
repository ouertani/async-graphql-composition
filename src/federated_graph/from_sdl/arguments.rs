use async_graphql_value::ConstValue as CVal;

pub(super) fn get_argument<'a>(
    directive: &'a async_graphql_parser::types::ConstDirective,
    argument_name: &str,
) -> Option<&'a CVal> {
    for (k, v) in &directive.arguments {
        if &*k.node == argument_name {
            return Some(&v.node);
        }
    }
    None
}
