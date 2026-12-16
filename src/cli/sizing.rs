//! `--size-lab` and `--load`: the two questions about a lab's size (`simlab::sizing`), as tables,
//! or as JSON with `--output json`. Figures only: nothing is graded and no row is called best.

use super::args::Cli;
use super::format::Format;
use lab_manifest::Manifest;
use simlab::parameters::Parameters;
use simlab::sizing::{bykind, capacity, grow, load, Figures, Goal, Stop, Week};

#[derive(clap::Args, Debug)]
pub struct SizingArgs {
    /// What lab does this work need? Measures labs from one instrument of each kind the
    /// experiments ask for, adding one at a time to the busiest kind that was ever all occupied with
    /// a plate waiting, until none was or --max-instruments. With --lab, its instruments' times and transit are used
    #[arg(long, conflicts_with_all = ["load", "simple", "bench", "compare", "sweep", "curves", "montecarlo", "sensitivity", "interactive", "schedule", "deploy", "detach"])]
    pub size_lab: bool,

    /// The most instruments --size-lab tries
    #[arg(long, value_name = "N", default_value_t = grow::DEFAULT_MOST, requires = "size_lab")]
    pub max_instruments: usize,

    /// Print --size-lab's lab of N instruments as a file for --lab, instead of the table
    #[arg(long, value_name = "N", requires = "size_lab")]
    pub pick: Option<usize>,

    /// Where --size-lab stops: on-time (every deadline and named step's window met) or on-time=95
    /// (each met at least 95% of the time). With --load, finds the most work the lab carries so.
    /// The windows and the share are yours; every row is shown
    #[arg(long, value_name = "STOP")]
    pub until: Option<String>,

    /// Size ONE kind on --lab's lab, a type (Imager) or a class (Multi/Short): n of it on every
    /// bench that holds it, from one up, every other instrument as the lab has it. A zone's name
    /// (cell) grows the zone's copies from one up instead, one row per number of copies
    #[arg(long, value_name = "KIND", requires_all = ["size_lab", "lab"])]
    pub kind: Option<String>,

    /// How much can this lab do? Measures the lab at a quarter to four times the week's counts.
    /// Each row also names the busiest instrument type with its busy share, and every type that was
    /// short: all of its instruments occupied while a plate waited for one. An entry at a fixed
    /// submit_time keeps its minute: at m times it appears floor(m) times, and the fraction keeps
    /// an evenly spaced subset of such entries
    #[arg(long, conflicts_with_all = ["simple", "bench", "compare", "sweep", "curves", "montecarlo", "sensitivity", "interactive", "schedule", "deploy", "detach"])]
    pub load: bool,
}

/// Run whichever was asked for; false when neither was.
pub fn run(params: &Parameters, cli: &Cli) -> bool {
    let asked = cli.sizing.size_lab || cli.sizing.load;
    if !asked {
        if cli.sizing.until.is_some() {
            eprintln!("Error: --until goes with --size-lab or --load");
            std::process::exit(1);
        }
        return false;
    }
    if let Err(e) = answer(params, cli) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
    true
}

fn answer(params: &Parameters, cli: &Cli) -> Result<(), String> {
    let text = match &cli.experiments {
        Some(path) => Some(std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?),
        None => None,
    };
    let lab: Option<Manifest> = cli.lab.as_deref().map(simlab::graph::lab::load).transpose()?;
    let week = Week { params, experiments: text.as_deref(), lab: lab.as_ref(), seed: cli.seed };
    match (cli.sizing.pick, cli.sizing.size_lab, cli.sizing.until.as_deref()) {
        (Some(n), _, _) => pick(&week, n),
        (None, true, _) => size(&week, cli),
        (None, false, Some(stop)) => most(&week, cli, Stop::parse(stop)?),
        (None, false, None) => loads(&week, cli),
    }
}

/// The lab of `n` instruments, as the file `--lab` reads.
fn pick(week: &Week, n: usize) -> Result<(), String> {
    let mut last = None;
    let ended = grow::grow(week, n, |r| last = Some(r))?;
    match last {
        Some(r) if r.instruments == n => print!("{}", lab_manifest::to_toml(&r.lab)),
        Some(r) => return Err(format!("{}; there is no lab of {n}", said(ended, r.instruments))),
        None => {}
    }
    Ok(())
}

fn size(week: &Week, cli: &Cli) -> Result<(), String> {
    let mut rungs = Vec::new();
    let stop = cli.sizing.until.as_deref().map_or(Ok(Stop::NothingShort), Stop::parse)?;
    let most = cli.sizing.max_instruments;
    let ended = match &cli.sizing.kind {
        Some(kind) => bykind::grow(week, kind, (most, stop), |r| rungs.push(r))?,
        None => grow::grow_until(week, most, stop, |r| rungs.push(r))?,
    };
    if wants_json(cli) {
        return json(&serde_json::json!({ "goal": week.goal(), "ended": ended, "labs": rungs }));
    }
    println!("{:>11}  {}  added", "instruments", head(week.goal()));
    let mut added = "one of each".to_string();
    for r in &rungs {
        println!("{:>11}  {}  {added}{}", r.instruments, line(&r.figures, week.goal()), on_time(&r.figures));
        added = r.next.map_or_else(String::new, |k| r.kinds[k].name.clone());
    }
    if let Some(r) = rungs.last() {
        println!("{}.", said(ended, r.instruments));
    }
    Ok(())
}

fn said(ended: grow::Ended, n: usize) -> String {
    match ended {
        grow::Ended::NothingShort => format!("Ended at {n} instruments: no kind was ever all busy with a plate waiting"),
        grow::Ended::Limit => format!("Ended at {n} instruments: the limit"),
        grow::Ended::OnTime => format!("Ended at {n} instruments: every window you stated was met as often as you asked"),
    }
}

/// Each stated window's share met, after the row: "  image 96.0%, deadlines 100.0%".
fn on_time(f: &Figures) -> String {
    let shares: Vec<String> = f.on_time.iter().map(|w| format!("{} {:.1}%", w.name, w.pct)).collect();
    if shares.is_empty() { String::new() } else { format!("  {}", shares.join(", ")) }
}

/// `--load --until`: the most work the lab carries within the stated windows (`capacity.rs`).
fn most(week: &Week, cli: &Cli, stop: Stop) -> Result<(), String> {
    let mut found = capacity::search(week, stop)?;
    if wants_json(cli) {
        return json(&serde_json::json!({ "goal": week.goal(), "window_minutes": week.params.duration(), "timed_entries": load::timed(week), "capacity": found }));
    }
    found.points.sort_by(|a, b| a.multiple.total_cmp(&b.multiple));
    let window = window(week);
    rows(week, &found.points, &window, true);
    println!("{}", carried(&found, &window));
    Ok(())
}

/// What the search found, in a sentence; `window` is what the counts were drawn over.
fn carried(found: &capacity::Found, window: &str) -> String {
    match (&found.most, found.capped) {
        (Some(p), true) => match &found.stopped {
            Some(why) => format!("It carried {} {window} ({:.2} times the week) within your windows; {why}", p.figures.experiments, p.multiple),
            None => format!("It carried {} {window}, 64 times the week, still within your windows.", p.figures.experiments),
        },
        (Some(p), false) => format!("The most it carried within your windows: {} {window} ({:.2} times the week).", p.figures.experiments, p.multiple),
        (None, _) => "Not even 1/64 of the week met your windows.".into(),
    }
}

/// The window the arrivals were drawn over (the run's duration, `Parameters::duration`): "a week"
/// only when it is one, else "in 14.0 days".
fn window(week: &Week) -> String {
    let minutes = week.params.duration();
    if minutes == simlab::parameters::SIM_DURATION_MINUTES { "a week".to_string() } else { format!("in {:.1} days", minutes / 1440.0) }
}

/// The header and a row per count: the count in `window`, its figures, its busiest type with that
/// type's busy share, the types it was short of, and with `windows` each stated window's share met.
fn rows(week: &Week, points: &[load::Point], window: &str, windows: bool) {
    let (w, b) = (window.len().max(11), points.iter().map(|p| busiest(p).len()).fold(7, usize::max));
    println!("{window:>w$}  {}  {:<b$}  short", head(week.goal()), "busiest");
    for p in points {
        let met = if windows { on_time(&p.figures) } else { String::new() };
        println!("{:>w$}  {}  {:<b$}  {}{met}", p.figures.experiments, line(&p.figures, week.goal()), busiest(p), short(p));
    }
    timed(week);
}

/// Under the rows, when the file has entries at a fixed `submit_time`: how they were scaled.
fn timed(week: &Week) {
    let n = load::timed(week);
    let (entries, them) = if n == 1 { ("entry", "it") } else { ("entries", "them") };
    if n > 0 {
        println!("{n} {entries} at a fixed submit_time were scaled by repeating {them} at their own minutes: at m times, each appears floor(m) times, and the fraction keeps an evenly spaced subset.");
    }
}

/// "Incubator 93.1%": the type with the greatest busy share at that count. A measure, not a verdict.
fn busiest(p: &load::Point) -> String {
    p.busiest.as_ref().map_or_else(|| "-".into(), |b| format!("{} {:.1}%", b.name, b.busy_pct))
}

/// Every type all occupied while a plate waited for one at that count, busiest first; "-" for none.
fn short(p: &load::Point) -> String {
    let names: Vec<&str> = p.short.iter().map(|b| b.name.as_str()).collect();
    if names.is_empty() { "-".into() } else { names.join(", ") }
}

fn loads(week: &Week, cli: &Cli) -> Result<(), String> {
    let loads = load::points(week)?;
    if wants_json(cli) {
        return json(&serde_json::json!({ "goal": week.goal(), "window_minutes": week.params.duration(), "timed_entries": load::timed(week), "loads": loads.points, "stopped": loads.stopped }));
    }
    rows(week, &loads.points, &window(week), false);
    loads.stopped.iter().for_each(|why| println!("{}{}", why[..1].to_uppercase(), &why[1..]));
    Ok(())
}

fn wants_json(cli: &Cli) -> bool {
    matches!(cli.output.as_deref().map(Format::from_str), Some(Format::Json))
}

fn json(v: &serde_json::Value) -> Result<(), String> {
    println!("{}", serde_json::to_string_pretty(v).map_err(|e| e.to_string())?);
    Ok(())
}

/// The columns, throughput's or the time to result's first.
fn joined(goal: Goal, throughput: String, time: String) -> String {
    match goal {
        Goal::Throughput => format!("{throughput}  {time}"),
        Goal::TimeToResult => format!("{time}  {throughput}"),
    }
}

fn head(goal: Goal) -> String {
    let throughput = format!("{:>6}  {:>6}  {:>6}  {:>11}", "eff", "busy", "system", "finished");
    joined(goal, throughput, format!("{:>12}  {:>12}  {:>7}  {:>9}", "average", "90% within", "waiting", "on time"))
}

fn line(f: &Figures, goal: Goal) -> String {
    let due = if f.deadlines.with > 0 { format!("{}/{}", f.deadlines.met, f.deadlines.with) } else { "-".into() };
    let throughput = format!("{:>5.1}%  {:>5.1}%  {:>5.1}%  {:>6.1} days", f.execution_efficiency, f.utilization, f.system_efficiency, f.finish / 1440.0);
    joined(goal, throughput, format!("{:>8.1} min  {:>8.1} min  {:>6.1}%  {due:>9}", f.avg_result_time, f.p90_result_time, f.waiting))
}
