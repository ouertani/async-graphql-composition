use crate::federated_graph as federated;

pub(crate) struct LinkDirective {
    pub(crate) url: federated::StringId,
    pub(crate) imports: Vec<federated::StringId>,
}
