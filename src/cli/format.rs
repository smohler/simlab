use crate::engine;
use serde_json::json;

pub enum Format {
    Table,
    Json,
    Csv,
}

impl Format {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "json" => Format::Json,
            "csv" => Format::Csv,
            _ => Format::Table,
        }
    }
}

pub fn print_comparison(
    rows: &[(String, engine::Results)],
    format: &Format,
) {
    match format {
        Format::Table => print_comparison_table(rows),
        Format::Json => print_comparison_json(rows),
        Format::Csv => print_comparison_csv(rows),
    }
}

fn print_comparison_table(rows: &[(String, engine::Results)]) {
    let mut sorted: Vec<_> = rows.iter().collect();
    // Ranked on time to result, submission to finish: `avg_time` starts at admission and so
    // misses every wait for room at the gate, which is where a workcell lab does its waiting.
    sorted.sort_by(|a, b| a.1.avg_result_time.total_cmp(&b.1.avg_result_time));

    println!("\nScheduler | To result | Avg Time | Efficiency | Reroutes | Rank");
    println!("----------|-----------|----------|------------|----------|-----");
    for (rank, (name, r)) in sorted.iter().enumerate() {
        println!("{:<9} | {:>6.1} min | {:>6.1} min| {:>9.1}% | {:>8} | {:>3}",
            name, r.avg_result_time, r.avg_time, r.execution_efficiency, r.rerouted, rank + 1);
    }
    simlab::report::carriers::comparison(&sorted).iter().for_each(|l| println!("{l}"));
}

fn print_comparison_json(rows: &[(String, engine::Results)]) {
    let data: Vec<_> = rows.iter().map(|(name, r)| {
        let mut row = json!({
            "scheduler": name,
            "avg_result_time": r.avg_result_time,
            "avg_time": r.avg_time,
            "efficiency": r.execution_efficiency,
            "reroutes": r.rerouted,
            "inputs": r.inputs,
        });
        // Only a lab with carriers has them: a comparison without prints what it always did.
        if let Some(c) = &r.carriers { row["carriers"] = json!(c); }
        row
    }).collect();
    println!("{}", serde_json::to_string_pretty(&data).unwrap());
}

fn print_comparison_csv(rows: &[(String, engine::Results)]) {
    println!("scheduler,avg_result_time,avg_time,efficiency,reroutes");
    for (name, r) in rows {
        println!("{},{},{},{},{}", name, r.avg_result_time, r.avg_time, r.execution_efficiency, r.rerouted);
    }
}

pub fn print_sweep(
    grid: &[Vec<(String, f64)>],
    results: &[engine::Results],
    format: &Format,
) {
    match format {
        Format::Table => print_sweep_table(grid, results),
        Format::Json => print_sweep_json(grid, results),
        Format::Csv => print_sweep_csv(grid, results),
    }
}

fn print_sweep_table(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    if grid.is_empty() { return; }
    print_sweep_header(&grid[0]);
    print_sweep_rows(grid, results);
    print_analysis_summary(grid, results);
}

fn print_sweep_header(first: &[(String, f64)]) {
    println!();
    for (name, _) in first {
        print!("{:<12} | ", name);
    }
    println!("Avg Time | Exec Eff | Fac Util | Sys Eff");
    for _ in first {
        print!("-------------|");
    }
    println!("----------|----------|----------|--------");
}

fn print_sweep_rows(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    for (combo, r) in grid.iter().zip(results.iter()) {
        for (_, val) in combo {
            print!("{:<12.3} | ", val);
        }
        println!("{:>6.1} min| {:>7.1}% | {:>7.1}% | {:>7.1}%",
            r.avg_time, r.execution_efficiency, r.facility_utilization, r.system_efficiency);
    }
}

fn print_sweep_json(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    let data: Vec<_> = grid.iter().zip(results.iter()).map(|(combo, r)| {
        let mut obj = serde_json::Map::new();
        for (name, val) in combo {
            obj.insert(name.clone(), json!(val));
        }
        obj.insert("avg_time".to_string(), json!(r.avg_time));
        obj.insert("efficiency".to_string(), json!(r.execution_efficiency));
        json!(obj)
    }).collect();
    println!("{}", serde_json::to_string_pretty(&data).unwrap());
}

fn print_sweep_csv(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    if grid.is_empty() { return; }
    for (name, _) in &grid[0] {
        print!("{},", name);
    }
    println!("avg_time,exec_eff,fac_util,sys_eff");
    for (combo, r) in grid.iter().zip(results.iter()) {
        for (_, val) in combo {
            print!("{},", val);
        }
        println!("{},{},{},{}", r.avg_time, r.execution_efficiency, r.facility_utilization, r.system_efficiency);
    }
}

fn print_analysis_summary(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    if results.is_empty() { return; }
    print_summary_header();
    print_peak_info(grid, results);
    print_ranges_analysis(results);
    print_milestone_points(results);
    print_interpretation(results);
    println!("{}", "=".repeat(80));
}

fn print_summary_header() {
    println!("\n{}", "=".repeat(80));
    println!("SCALING ANALYSIS");
    println!("{}", "=".repeat(80));
}

fn print_peak_info(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    let peak_idx = find_peak_idx(results);
    let peak = &results[peak_idx];
    if let Some((name, val)) = grid[peak_idx].first() {
        println!("\nOptimal Point:");
        println!("  {} = {:.3}", name, val);
        println!("  System Efficiency: {:.1}%", peak.system_efficiency);
        println!("  Exec Eff: {:.1}%  |  Fac Util: {:.1}%", peak.execution_efficiency, peak.facility_utilization);
    }
}

fn find_peak_idx(results: &[engine::Results]) -> usize {
    results.iter().enumerate()
        .max_by(|(_, a), (_, b)| a.system_efficiency.partial_cmp(&b.system_efficiency).unwrap())
        .map(|(i, _)| i).unwrap()
}

fn print_ranges_analysis(results: &[engine::Results]) {
    println!("\nScissor Pattern Analysis:");
    let (exec_min, exec_max) = compute_metric_range(results, |r| r.execution_efficiency);
    let (util_min, util_max) = compute_metric_range(results, |r| r.facility_utilization);
    println!("  ├─ Exec efficiency range: {:.1}% → {:.1}%", exec_min, exec_max);
    println!("  ├─ Fac utilization range: {:.1}% → {:.1}%", util_min, util_max);
    print_tradeoffs(results);
}

fn compute_metric_range(results: &[engine::Results], f: fn(&engine::Results) -> f64) -> (f64, f64) {
    let min = results.iter().map(f).fold(f64::INFINITY, f64::min);
    let max = results.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    (min, max)
}

fn print_tradeoffs(results: &[engine::Results]) {
    let (first, last) = (&results[0], results.last().unwrap());
    let exec_delta = last.execution_efficiency - first.execution_efficiency;
    let util_delta = last.facility_utilization - first.facility_utilization;
    println!("  └─ Trade-off: exec {}{:.1}%, util {}{:.1}%",
        if exec_delta > 0.0 { "+" } else { "" }, exec_delta,
        if util_delta > 0.0 { "+" } else { "" }, util_delta);
}

fn print_milestone_points(results: &[engine::Results]) {
    if results.len() <= 2 { return; }
    let (first, mid, last) = (&results[0], &results[results.len()/2], results.last().unwrap());
    println!("\nKey Points:");
    print_point_metrics("Start", first);
    print_point_metrics("Middle", mid);
    print_point_metrics("End", last);
}

fn print_point_metrics(label: &str, r: &engine::Results) {
    println!("  {:8} Exec {:.1}%  Fac {:.1}%  Sys {:.1}%",
        format!("{}:", label), r.execution_efficiency, r.facility_utilization, r.system_efficiency);
}

fn print_interpretation(results: &[engine::Results]) {
    let (first, last) = (&results[0], results.last().unwrap());
    let exec_delta = last.execution_efficiency - first.execution_efficiency;
    let util_delta = last.facility_utilization - first.facility_utilization;
    println!("\nInterpretation:");
    print_tradeoff_message(exec_delta, util_delta);
}

fn print_tradeoff_message(exec_delta: f64, util_delta: f64) {
    if is_capacity_waste(exec_delta, util_delta) {
        println!("  → Adding capacity improves execution but wastes resources");
    } else if is_capacity_shortage(exec_delta, util_delta) {
        println!("  → Reducing capacity increases utilization but hurts execution");
    } else if is_minimal_impact(exec_delta, util_delta) {
        println!("  → Parameter has minimal impact on efficiency trade-off");
    }
}

fn is_capacity_waste(exec: f64, util: f64) -> bool { exec > 0.0 && util < 0.0 }
fn is_capacity_shortage(exec: f64, util: f64) -> bool { exec < 0.0 && util > 0.0 }
fn is_minimal_impact(exec: f64, util: f64) -> bool { exec.abs() < 1.0 && util.abs() < 1.0 }

#[cfg(test)]
mod tests {
    use super::Format;

    #[test]
    fn format_from_str_json() {
        matches!(Format::from_str("json"), Format::Json);
    }

    #[test]
    fn format_from_str_csv() {
        matches!(Format::from_str("csv"), Format::Csv);
    }

    #[test]
    fn format_from_str_default() {
        matches!(Format::from_str("unknown"), Format::Table);
    }
}
