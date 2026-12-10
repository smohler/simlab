use serde::Serialize;
use simlab::{engine, graph};

#[derive(Serialize)]
pub struct Output {
    pub graph: graph::Graph,
    pub results: engine::Results,
}

/// One run, as the page reads it: the facility it ran on and what happened.
pub fn serialize(g: &graph::Graph, r: &engine::Results) -> String {
    let output = Output {
        graph: g.clone(),
        results: r.clone(),
    };
    serde_json::to_string(&output).expect("serialize")
}
