use super::ast;
use async_graphql_value::ConstValue;

pub(super) trait GetArgumentsExt<'a> {
    fn get_argument(&self, argument_name: &str) -> Option<&'a ConstValue>;
}

impl<'a> GetArgumentsExt<'a> for ast::ConstDirective<'a> {
    fn get_argument(&self, argument_name: &str) -> Option<&'a ConstValue> {
        self.arguments
            .iter()
            .find(|(name, _)| name.node == argument_name)
            .map(|(_, value)| &value.node)
    }
}
