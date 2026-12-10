//! How the facility's instruments are grouped for the busy figures: by class, and by type within
//! each class. The per-run shares (`classuse.rs`) and the hourly ones (`timeline.rs`) both read
//! these, so their rows are the same instruments in the same order.

use crate::graph::{default_node_types, same_type, Graph, NodeTraits};

/// Instruments reported as one row.
#[derive(Debug, PartialEq)]
pub(super) struct Group {
    pub class: NodeTraits,
    /// As its first instrument spells it; `None` for a whole class, or its instruments of no type.
    pub instrument_type: Option<String>,
    pub members: Vec<usize>,
}

/// The classes the facility holds, in `default_node_types` order.
pub(super) fn classes(graph: &Graph) -> Vec<Group> {
    let of = |class: NodeTraits| graph.nodes.iter().filter(|n| n.traits == class).map(|n| n.id).collect();
    let all = default_node_types().into_iter().map(|class| Group { class, instrument_type: None, members: of(class) });
    all.filter(|g| !g.members.is_empty()).collect()
}

/// Every class split by type, in class order and then first-instrument order, a class's untyped
/// instruments last: each instrument is in exactly one group. Empty when the lab types nothing.
pub(super) fn types(graph: &Graph) -> Vec<Group> {
    if graph.nodes.iter().all(|n| n.instrument_type.is_none()) {
        return Vec::new();
    }
    classes(graph).into_iter().flat_map(|class| split(graph, class)).collect()
}

fn split(graph: &Graph, class: Group) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for id in class.members {
        let own = graph.nodes[id].instrument_type.as_deref().map(str::trim);
        match out.iter_mut().find(|g| same(g.instrument_type.as_deref(), own)) {
            Some(g) => g.members.push(id),
            None => out.push(Group { class: class.class, instrument_type: own.map(str::to_string), members: vec![id] }),
        }
    }
    out.sort_by_key(|g| g.instrument_type.is_none());
    out
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same_type(a, b),
        _ => a.is_none() && b.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parameters::Parameters;

    /// The simple lab (one instrument per class) with a second and third Single/Long beside the
    /// first: typed "Incubator", untyped and " incubator", they are two rows, the untyped one last,
    /// and the classes that type nothing are rows of their own.
    #[test]
    fn a_class_is_split_by_type_however_it_is_spelled() {
        let mut graph = Graph::simple(&Parameters::default());
        let long = graph.nodes[1].traits;
        for kind in [None, Some(" incubator")] {
            let mut n = crate::graph::Node::new(graph.nodes.len(), 0, long);
            n.instrument_type = kind.map(str::to_string);
            graph.nodes.push(n);
        }
        graph.nodes[1].instrument_type = Some("Incubator".into());
        let got = types(&graph);
        let rows: Vec<_> = got.iter().filter(|g| g.class == long).map(|g| (g.instrument_type.as_deref(), g.members.clone())).collect();
        assert_eq!(rows, [(Some("Incubator"), vec![1, 6]), (None, vec![5])]);
        assert_eq!(got.iter().map(|g| g.members.len()).sum::<usize>(), graph.nodes.len());
    }

    #[test]
    fn a_lab_that_types_nothing_has_no_types() {
        assert!(types(&Graph::build(&Parameters::default())).is_empty());
    }
}
