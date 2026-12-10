use crate::{demand, engine, graph, parameters, scheduler};
use std::io::{self, Write};

pub fn run() {
    println!("Interactive mode - type 'help' for commands");
    let mut params = parameters::Parameters::default();
    let mut seed = 42u64;
    loop {
        print!("> ");
        io::stdout().flush().unwrap();
        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() { break; }
        let line = input.trim();
        if line.is_empty() { continue; }
        if handle_command(line, &mut params, &mut seed) { break; }
    }
}

fn handle_command(line: &str, params: &mut parameters::Parameters, seed: &mut u64) -> bool {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.is_empty() { return false; }
    dispatch_command(&parts, params, seed)
}

fn dispatch_command(parts: &[&str], params: &mut parameters::Parameters, seed: &mut u64) -> bool {
    match parts[0] {
        "help" => { show_help(); false }
        "quit" | "exit" => true,
        "set" => { handle_set(params, seed, parts); false }
        "run" => { handle_run(params, *seed, parts); false }
        "show" => { handle_show(params); false }
        _ => { println!("Unknown command. Type 'help' for commands."); false }
    }
}

fn show_help() {
    println!("\nCommands:");
    println!("  set <param> <value>  Set parameter value");
    println!("  run [experiments]    Run simulation");
    println!("  show                 Show current parameters");
    println!("  help                 Show this help");
    println!("  quit                 Exit interactive mode");
    println!("\nParameters: b2b_time, i2i_time, fail_rate, downtime, dist_balance, seed");
}

fn handle_set(params: &mut parameters::Parameters, seed: &mut u64, parts: &[&str]) {
    if parts.len() < 3 { println!("Usage: set <param> <value>"); return; }
    if !validate_set(parts) { return; }
    apply_set(params, seed, parts);
    println!("Set {} = {}", parts[1], parts[2]);
}

fn validate_set(parts: &[&str]) -> bool {
    if parts[1] == "seed" { return true; }
    if parts[2].parse::<f64>().is_err() {
        println!("Invalid value");
        return false;
    }
    true
}

fn apply_set(params: &mut parameters::Parameters, seed: &mut u64, parts: &[&str]) {
    let val = parts[2].parse::<f64>();
    match parts[1] {
        "b2b_time" => params.b2b_time = val.unwrap(),
        "i2i_time" => params.i2i_time = val.unwrap(),
        "fail_rate" => params.fail_rate = val.unwrap(),
        "downtime" => params.downtime = val.unwrap(),
        "dist_balance" => params.dist_balance = val.unwrap(),
        "seed" => *seed = parts[2].parse().unwrap_or(42),
        _ => println!("Unknown parameter"),
    }
}

fn handle_run(params: &parameters::Parameters, seed: u64, _parts: &[&str]) {
    if let Err(e) = simlab::labweek::check_layout(params) {
        println!("Error: {e}");
        return;
    }
    let g = graph::Graph::build(params);
    let ev = demand::generate(params, seed);
    let s = scheduler::from_name(&params.scheduler_type);
    let r = engine::run(&g, params, &ev, seed, &*s);
    print_results(&r);
}

fn print_results(r: &engine::Results) {
    println!("\nResults:");
    println!("  Avg Time: {:.1} min", r.avg_time);
    println!("  Efficiency: {:.1}%", r.execution_efficiency);
    println!("  Completed: {}/{}", r.completed, r.total);
}

fn handle_show(params: &parameters::Parameters) {
    println!("\nCurrent parameters:");
    println!("  b2b_time: {}", params.b2b_time);
    println!("  i2i_time: {}", params.i2i_time);
    println!("  fail_rate: {}", params.fail_rate);
    println!("  downtime: {}", params.downtime);
    println!("  dist_balance: {}", params.dist_balance);
}

#[cfg(test)]
mod tests {
    use super::*;


    /// `set <param> <value>` validates and applies a parameter, and `set seed` the seed.
    #[test]
    fn set_applies_a_parameter_or_the_seed() {
        assert!(validate_set(&["set", "b2b_time", "5.0"]) && validate_set(&["set", "seed", "42"]));
        let (mut p, mut s) = (parameters::Parameters::default(), 42u64);
        apply_set(&mut p, &mut s, &["set", "b2b_time", "10.0"]);
        apply_set(&mut p, &mut s, &["set", "seed", "99"]);
        assert_eq!((p.b2b_time, s), (10.0, 99));
    }

    /// Only `quit` ends the session.
    #[test]
    fn only_quit_ends_the_session() {
        let (mut p, mut s) = (parameters::Parameters::default(), 42u64);
        assert!(!dispatch_command(&["help"], &mut p, &mut s));
        assert!(!dispatch_command(&["show"], &mut p, &mut s));
        assert!(dispatch_command(&["quit"], &mut p, &mut s));
    }
}
