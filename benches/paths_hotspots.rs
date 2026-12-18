//! Criterion timings (`just prof criterion`). Rebuild slice 5b: the old walk is gone, so the
//! `path_build` group (one experiment through `paths::build`) became `one_experiment` (one
//! experiment through the event core), and `select_node` became `route` (ENGINE_PLAN 6), the
//! decision the core asks a rule for when a step is ready.

use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use rand::{SeedableRng, rngs::StdRng};
use simlab::engine::core::{ExpView, Experiments, LabState, Layout, Servers, Visit};
use simlab::{
    demand, engine,
    graph::Graph,
    parameters::Parameters,
    paths::plan::Plan,
    scheduler::{self, Init, RouteCtx},
};
use std::sync::Arc;

/// Structurally distinct schedulers, not all 32: `random` (native, rng draw), `fcfs` (native,
/// earliest start), `heft`, `lottery` and `benchaware` (old rules behind the adapter).
const ROUTE_SCHEDULERS: [&str; 5] = ["random", "fcfs", "heft", "lottery", "benchaware"];

/// One experiment of `samples` plates and `steps` rounds, alone on the default facility.
fn benchmark_one_experiment(c: &mut Criterion) {
    let mut group = c.benchmark_group("one_experiment");
    for samples in [1, 4, 8] {
        for steps in [1, 3, 5] {
            let params = Parameters { total_experiments: 1, samples_min: samples, samples_max: samples, steps_min: steps, steps_max: steps, ..Parameters::default() };
            let graph = Graph::build(&params);
            let events = demand::generate(&params, 5);
            let sched = scheduler::from_name("random");
            group.bench_with_input(BenchmarkId::new("samples_steps", format!("{samples}x{steps}")), &(), |b, _| {
                b.iter(|| black_box(engine::run(&graph, &params, black_box(&events), black_box(42), sched.as_ref())));
            });
        }
    }
    group.finish();
}

fn benchmark_graph_operations(c: &mut Criterion) {
    let params = Parameters::default();
    let graph = Graph::build(&params);

    c.bench_function("graph_edge_weight", |b| {
        b.iter(|| {
            for i in 0..100 {
                let from = i % graph.nodes.len();
                let to = (i + 1) % graph.nodes.len();
                black_box(graph.edge_weight(black_box(from), black_box(to)));
            }
        })
    });
}

/// `route` for the first step of a generated experiment, over every instrument of its class on
/// an idle default facility.
fn bench_one_scheduler(group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>, name: &str) {
    let params = Parameters::default();
    let graph = Graph::build(&params);
    let events = demand::generate(&params, 42);
    let (layout, servers) = (Layout::new(&graph), Servers::new(graph.nodes.len()));
    let plan = Arc::new(Plan::from_dag(events[0].dag.as_deref().expect("a plan"), &graph, &params));
    let exps = Experiments::new(vec![ExpView::new(&events[0], Arc::clone(&plan), None, &layout)]);
    let exp = exps.get(events[0].experiment_id).clone();
    let class = plan.steps[0].class;
    let cands: Vec<_> = layout.class(class).iter().map(|&n| servers.list[n].candidate((n, graph.nodes[n].bench), 1.0, 10.0, 0.0)).collect();
    let lab = LabState { graph: &graph, servers: &servers, layout: &layout, carriers: &[] };
    let sched = scheduler::from_name(name);
    let session = sched.session(&Init { seed: 42, graph: &graph, params: &params, events: &events, now: 0.0 });
    let mut rng = StdRng::seed_from_u64(42);
    group.bench_with_input(BenchmarkId::new("route", name), &name, |b, _| {
        b.iter(|| {
            let ctx = RouteCtx { now: 0.0, exp: &exp, step: 0, visit: Visit::Process, plate: None, plates: 1, origin: 0, time_sensitive: false, next_class: None, candidates: &cands, lab: &lab, exps: &exps };
            black_box(session.route(black_box(&ctx), &mut rng));
        })
    });
}

fn benchmark_scheduler_selection(c: &mut Criterion) {
    let mut group = c.benchmark_group("scheduler_cost");
    for name in ROUTE_SCHEDULERS {
        bench_one_scheduler(&mut group, name);
    }
    group.finish();
}

/// Whole-simulation cost: the full engine run over a generated week, scaled by experiment
/// count so the growth curve is visible, not just one point.
fn bench_one_sim(group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>, n: usize) {
    let params = Parameters { total_experiments: n, ..Parameters::default() };
    let graph = Graph::build(&params);
    let events = demand::generate(&params, 42);
    let sched = scheduler::from_name("random");

    group.bench_with_input(BenchmarkId::new("experiments", n), &n, |b, _| {
        b.iter(|| {
            black_box(engine::run(&graph, &params, black_box(&events), black_box(42), sched.as_ref()));
        })
    });
}

fn benchmark_full_simulation(c: &mut Criterion) {
    let mut group = c.benchmark_group("full_sim");
    group.sample_size(20);
    for n in [225, 900, 3600].iter() {
        bench_one_sim(&mut group, *n);
    }
    group.finish();
}

criterion_group!(
    benches,
    benchmark_one_experiment,
    benchmark_graph_operations,
    benchmark_scheduler_selection,
    benchmark_full_simulation
);
criterion_main!(benches);
