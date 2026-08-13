use async_graphql_value::ConstValue;

pub(super) trait GetArgumentsExt {
    fn get_argument(&self, argument_name: &str) -> Option<&ConstValue>;
}

impl<'a> GetArgumentsExt for async_graphql_parser::types::ConstDirective {
    fn get_argument(&self, argument_name: &str) -> Option<&ConstValue> {
        self.arguments.get_argument(argument_name).map(|v| &v.node)
    }
}
