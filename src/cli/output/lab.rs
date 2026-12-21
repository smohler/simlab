//! What the CLI says about the facility before a run: the lab banner, and under `-v` the count
//! of each class and every instrument. Moved out of `cli/output.rs` (behaviour-preserving for the
//! random layout) when it crossed the file limit; #130 then added the measuring types and each
//! instrument's type, and counted a declared lab's every class (Single/Short and storage too).

use simlab::{graph, parameters};

/// The class counts: a declared lab's by every class it can hold (`graph::every_class`), the
/// random layout's by the five its parameters lay out.
pub fn print_graph_summary(g: &graph::Graph, params: &parameters::Parameters, show_traits: bool) {
    println!("Graph: {} nodes, {} edges", g.nodes.len(), g.edges.len());
    let classes: Vec<graph::NodeTraits> = if g.lab.is_some() { graph::every_class().to_vec() } else { params.node_types().to_vec() };
    for (i, &traits) in classes.iter().enumerate() {
        print_node_type(i, traits, g.nodes_of_traits(traits).len(), show_traits);
    }
    print_lab_layout(g);
}

/// One line saying the run is on a declared lab, and how many of its instruments are not
/// timed by the manifest — those draw from their kind's parameter default — and, when it names
/// them, the types a generated experiment is measured at (`[lab] measure`).
pub fn print_lab_banner(g: &graph::Graph) {
    let Some(lab) = &g.lab else { return };
    let name = lab.name.as_deref().unwrap_or("(unnamed)");
    let defaulted = match lab.defaulted.len() {
        0 => String::new(),
        n => format!(", {n} timed by their class's default"),
    };
    let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let (benches, instruments) =
        (count(lab.benches.len(), "bench", "benches"), count(g.nodes.len(), "instrument", "instruments"));
    println!("Lab: {name} ({benches}, {instruments}{defaulted}){}", measures(&lab.measure));
}

/// "; measures on Plate reader, Stacker reader", or nothing when the lab names no measuring type.
fn measures(types: &[String]) -> String {
    if types.is_empty() { String::new() } else { format!("; measures on {}", types.join(", ")) }
}

/// `-v` on a declared lab: every bench, every instrument, its class, its type and its mean time.
fn print_lab_layout(g: &graph::Graph) {
    let Some(lab) = &g.lab else { return };
    println!("    {:<5} {:32} {:<12} {:24} {:>11}", "node", "instrument", "class", "type", "mean time");
    for (b, bench) in lab.benches.iter().enumerate() {
        println!("  Bench {}: {bench}", b + 1);
        for n in g.nodes.iter().filter(|n| n.bench == b) {
            let mean = n.processing.as_ref().map_or(0.0, |d| d.mean());
            let note = if lab.defaulted.contains(&n.id) { "  (default)" } else { "" };
            let (name, kind) = (n.name.as_deref().unwrap_or(""), n.instrument_type.as_deref().unwrap_or("-"));
            println!("    #{:<4} {name:32} {:<12} {kind:24} {mean:>7.1} min{note}", n.id, n.traits.display_name());
        }
    }
}

fn print_node_type(index: usize, traits: graph::NodeTraits, count: usize, show_traits: bool) {
    if show_traits {
        println!(
            "  Type {}:      {} ({:?}, {:?})",
            index + 1,
            count,
            traits.capacity,
            traits.duration
        );
    } else {
        let name = traits.display_name();
        println!("  {:15} {}", format!("{}:", name), count);
    }
}
