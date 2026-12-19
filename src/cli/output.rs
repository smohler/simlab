use simlab::{engine, graph, parameters};

pub fn print_graph_summary(g: &graph::Graph, params: &parameters::Parameters, show_traits: bool) {
    println!("Graph: {} nodes, {} edges", g.nodes.len(), g.edges.len());
    let node_types = params.node_types();
    for (i, &traits) in node_types.iter().enumerate() {
        let count = g.nodes_of_traits(traits).len();
        print_node_type(i, traits, count, show_traits);
    }
    print_lab_layout(g);
}

/// One line saying the run is on a declared lab, and how many of its instruments are not
/// timed by the manifest — those draw from their kind's parameter default.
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
    println!("Lab: {name} ({benches}, {instruments}{defaulted})");
}

/// `-v` on a declared lab: every bench, every instrument, its kind and its mean time.
fn print_lab_layout(g: &graph::Graph) {
    let Some(lab) = &g.lab else { return };
    println!("    {:<5} {:32} {:<12} {:>11}", "node", "instrument", "class", "mean time");
    for (b, bench) in lab.benches.iter().enumerate() {
        println!("  Bench {}: {bench}", b + 1);
        for n in g.nodes.iter().filter(|n| n.bench == b) {
            let mean = n.processing.as_ref().map_or(0.0, |d| d.mean());
            let note = if lab.defaulted.contains(&n.id) { "  (default)" } else { "" };
            let name = n.name.as_deref().unwrap_or("");
            println!("    #{:<4} {name:32} {:<12} {mean:>7.1} min{note}", n.id, n.traits.display_name());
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

pub fn print_experiments(results: &engine::Results) {
    for o in &results.experiments {
        let tag = if o.path.rerouted { " [REROUTED]" } else { "" };
        println!("  exp {} @ {:.0}min: {} dots, {:.1} min{tag}", o.path.experiment_id, o.arrival, o.path.dots.len(), o.path.total_time);
    }
}

pub fn print_results(r: &engine::Results) {
    println!("\n--- Simulation Results ---");
    print_counts(r);
    print_timing_metrics(r);
    print_sim_span(r);
    print_by_experiment(r);
    print_by_step(r);
    print_inputs(r, "Inputs supplied:");
}

/// How each named step fared (`Results.by_step`, issue #31): plate-visits, done, expired, the
/// mean wait from its anchor to its start, and the late starts and finishes a file's windows
/// define. Nothing when no step is named.
fn print_by_step(r: &engine::Results) {
    if r.by_step.is_empty() {
        return;
    }
    let w = r.by_step.iter().map(|s| s.name.chars().count()).max().unwrap_or(0).max(10);
    println!("By step (plate-visits; wait in minutes from its release):");
    println!("  {:w$} {:>7} {:>7} {:>7} {:>8} {:>11} {:>12}", "", "visits", "done", "expired", "wait", "late start", "late finish");
    for s in &r.by_step {
        println!("  {:w$} {:>7} {:>7} {:>7} {:>8.1} {:>11} {:>12}", s.name, s.visits, s.done, s.expired, s.avg_wait, s.late_starts, s.late_finishes);
    }
}

/// Rows past this many say nothing a reader scans for; the rest are counted.
const MOST_ENTRIES: usize = 20;

/// How each entry of the experiment file fared (`Results.by_experiment`), in minutes from
/// submission to result. Nothing on a generated week.
fn print_by_experiment(r: &engine::Results) {
    if r.by_experiment.is_empty() {
        return;
    }
    let shown = &r.by_experiment[..r.by_experiment.len().min(MOST_ENTRIES)];
    let w = shown.iter().map(|e| e.name.chars().count()).max().unwrap_or(0).max(10);
    println!("By experiment (minutes, submission to result):");
    println!("  {:w$} {:>6} {:>10} {:>10} {:>8}  on time", "", "count", "average", "90% within", "waiting");
    shown.iter().for_each(|e| println!("  {}", entry_line(e, w)));
    if r.by_experiment.len() > shown.len() {
        println!("  and {} more", r.by_experiment.len() - shown.len());
    }
}

fn entry_line(e: &engine::EntryResult, w: usize) -> String {
    let on_time = if e.deadlines.with > 0 { format!("{}/{}", e.deadlines.met, e.deadlines.with) } else { "-".to_string() };
    let waiting = if e.avg_result_time > 0.0 { 100.0 * e.avg_wait_time / e.avg_result_time } else { 0.0 };
    format!("{:w$} {:>6} {:>10.1} {:>10.1} {:>7.1}%  {on_time}", e.name, e.experiments, e.avg_result_time, e.p90_result_time, waiting)
}

/// What the rule ranked on that the person did not provide (`Results.inputs`): a stream this
/// run switched on for it, or a stand-in where a label was missing. Nothing when every input
/// was theirs, so a run that needed nothing prints exactly what it always did.
pub fn print_inputs(r: &engine::Results, heading: &str) {
    if r.inputs.is_empty() {
        return;
    }
    println!("{heading}");
    for s in &r.inputs {
        println!("  {}", s.note);
    }
}

fn print_counts(r: &engine::Results) {
    println!("Experiments:     {}", r.total);
    println!("Completed:       {}", r.completed);
    println!(
        "Rerouted:        {} ({:.1}%)",
        r.rerouted,
        pct(r.rerouted, r.completed)
    );
    if let Some(latency) = r.avg_reroute_latency() {
        println!("Reroute latency: {latency:.1} min (report to alternate starting work)");
    }
    print_kept(r);
}

/// The counts that only appear when they are not zero, so a run with none prints what it always
/// did: the deadlines met and missed (slice 7a), the time-sensitive steps and how many started
/// late, and the planned visits given up on after repeated failures (slice 5b).
fn print_kept(r: &engine::Results) {
    let d = r.deadlines;
    if d.with > 0 {
        println!("Deadlines:       {} of {} met, {} missed (worst by {:.1} min)", d.met, d.with, d.missed, d.max_lateness);
    }
    let ts = r.time_sensitive;
    if ts.steps > 0 {
        println!("Time-sensitive:  {} starts, {} later than max_wait (worst by {:.1} min)", ts.steps, ts.late, ts.worst_lateness);
    }
    if r.abandoned > 0 {
        println!("Not performed:   {} planned visits, given up after repeated failures", r.abandoned);
    }
    print_plant(r);
    simlab::report::carriers::summary(r).iter().for_each(|l| println!("{l}"));
}

/// The counts of the plant features (issues #23-#33), each only when it is not zero.
fn print_plant(r: &engine::Results) {
    if !r.breakdowns.is_empty() {
        let down: f64 = r.breakdowns.iter().map(|b| b.end - b.start).sum();
        println!("Breakdowns:      {} by the clock, {:.0} instrument-minutes down", r.breakdowns.len(), down);
    }
    if let Some(o) = r.operators {
        println!("Operators:       {} on shift, {:.0} attended minutes ({:.1}% of their hours), waited for {} times", o.count, o.busy_minutes, o.busy_pct, o.waits);
    }
    for b in &r.batch_fill {
        let name = b.name.clone().unwrap_or_else(|| format!("node {}", b.node));
        println!("Batch fill:      {name}: {} runs, {:.0}% full on average", b.runs, b.fill_pct);
    }
    if r.cancelled > 0 {
        println!("Cancelled:       {} derived experiments, their parent step not performed", r.cancelled);
    }
    if r.warmup > 0.0 {
        println!("Warm-up:         experiments submitted in the first {:.0} min ran but are not counted", r.warmup);
    }
    if r.expired > 0 {
        println!("Expired:         {} planned visits not started by their step's expires, skipped", r.expired);
    }
}

fn print_timing_metrics(r: &engine::Results) {
    println!("Avg time:        {:.1} min to result, {:.1} from admission", r.avg_result_time, r.avg_time);
    print_day(r);
    println!("Avg idle time:   {:.1} min", r.avg_idle_time);
    println!("Avg backlog:     {:.1} min", r.avg_backlog_time);
    println!("Avg complexity:  {:.1} visits/exp", r.avg_complexity);
    println!("Exec efficiency: {:.1}%", r.execution_efficiency);
    println!("Facility util:   {:.1}%", r.facility_utilization);
    print_class_use(r);
    if !r.hours.always_open() {
        println!("Lab hours:       {}, new experiments start only inside them", r.hours.text());
    }
    println!("System eff (√):  {:.1}%  [geometric mean of exec & util]", r.system_efficiency);
    if let Some(d) = r.calendar_drift {
        println!(
            "Calendar drift:  mean {:.1} min, worst {:+.1} at node {} (predicted free-at vs measured)",
            d.mean_abs, d.worst, d.node
        );
    }
}

/// A day batch's makespan, and a planned day's plan beside what happened (`cli/plan/print.rs`).
fn print_day(r: &engine::Results) {
    if let Some(m) = r.makespan {
        println!("Makespan:        {m:.1} min, from the batch at minute {:.0} to its last result", r.sim_span - m);
    }
    super::plan::print(r);
}

/// One line splitting the facility figure by instrument class, with each class's instrument count.
fn print_class_use(r: &engine::Results) {
    let parts: Vec<String> = r.class_use.iter()
        .map(|c| format!("{} {:.1}% ({})", c.class, c.busy_pct, c.instruments)).collect();
    if !parts.is_empty() {
        println!("Busy by class:   {}", parts.join(", "));
    }
    print_type_use(r);
}

/// The same by instrument type, for the instruments the lab types; nothing when it types none.
fn print_type_use(r: &engine::Results) {
    let named = r.type_use.iter().filter_map(|t| t.instrument_type.as_deref().map(|name| (name, t)));
    let parts: Vec<String> = named.map(|(name, t)| format!("{name} {:.1}% ({})", t.busy_pct, t.instruments)).collect();
    if !parts.is_empty() {
        println!("Busy by type:    {}", parts.join(", "));
    }
}

/// `SIM_CLOCK_RATIO` scales simulated minutes to the modelled facility's own
/// clock — how long this week would take to run on real instruments. It was
/// labelled "(Xs real)", which read as this program's runtime; a full week
/// actually executes in ~0.05s of wall clock.
fn print_sim_span(r: &engine::Results) {
    let facility_secs = r.sim_span * parameters::SIM_CLOCK_RATIO;
    println!(
        "Sim span:        {:.0} min ({:.1}s on the modelled facility clock)",
        r.sim_span, facility_secs
    );
}

pub fn pct(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        100.0 * num as f64 / den as f64
    }
}
