use super::{BenchmarkReport, ScenarioReport};

mod statics;

use statics::{FAILURE_MATRIX, PRIORITY_MATRIX, SCENARIO_DESCS};

pub fn render(report: &BenchmarkReport) -> String {
    let header_section = render_header_section(report);
    let scenarios = render_all_scenarios(report);
    format!("{}\n## Results by Scenario\n\n{}\n", header_section, scenarios)
}

fn render_header_section(report: &BenchmarkReport) -> String {
    let schedulers = render_scheduler_key(report);
    let scenario_matrix = render_scenario_matrix(report);
    let rank_var = render_rank_variance(report);
    format!(
        r#"# {} Benchmark

**Generated:** {}

**Overall Winner:** {} ({:.1}% mean efficiency, {}/{} scenarios) 🏆{}

{}
{}"#,
        report.type_name,
        report.timestamp,
        report.winner,
        report.mean_efficiency,
        report.wins,
        report.scenarios.len(),
        rank_var,
        schedulers,
        scenario_matrix,
    )
}

fn render_all_scenarios(report: &BenchmarkReport) -> String {
    report
        .scenarios
        .iter()
        .map(render_scenario)
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_rank_variance(report: &BenchmarkReport) -> String {
    report
        .rank_variance
        .map(|rv| {
            format!(
                "\n**Rank Variance:** {:.1} (lower = more stable across scenarios)",
                rv
            )
        })
        .unwrap_or_default()
}

fn render_scheduler_key(report: &BenchmarkReport) -> String {
    let mut names = std::collections::HashSet::new();
    names.insert(&report.winner);
    for s in &report.scenarios {
        names.insert(&s.winner);
        names.insert(&s.loser);
    }
    let mut sorted: Vec<_> = names.into_iter().collect();
    sorted.sort();

    let mut lines = vec!["### Schedulers Referenced\n".to_string()];
    for name in sorted {
        if let Some(desc) = crate::report::scheduler_desc(name) {
            lines.push(format!("- **{}**: {}", name, desc));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

fn render_scenario_matrix(report: &BenchmarkReport) -> String {
    match report.type_name.as_str() {
        "2d-failure" => FAILURE_MATRIX.to_string(),
        "priority" => PRIORITY_MATRIX.to_string(),
        _ => String::new(),
    }
}

fn render_scenario(scenario: &ScenarioReport) -> String {
    let description = scenario_description(&scenario.name);
    let top5 = render_top_n(&scenario.all_results, 5);
    let bottom3 = render_bottom_n(&scenario.all_results, 3);
    let histograms = render_histograms(scenario);

    format!(
        r#"### {}

{}

**Top 5 Schedulers:**

| Rank | Scheduler | Efficiency |
|------|-----------|------------|
{}

**Bottom 3 Schedulers:**

| Rank | Scheduler | Efficiency |
|------|-----------|------------|
{}
{}
"#,
        scenario.name, description, top5, bottom3, histograms
    )
}

fn render_histograms(scenario: &ScenarioReport) -> String {
    let hists = match &scenario.top5_histograms {
        Some(h) if !h.is_empty() => h,
        _ => return String::new(),
    };

    let mut output = String::from("\n**Per-Experiment Efficiency Distribution (Top 5):**\n\n");
    for hist in hists {
        output.push_str(&format!(
            "**{}** ({:.1}%, p5={:.1}%, p50={:.1}%, p95={:.1}%)\n",
            hist.name, hist.efficiency, hist.p5, hist.p50, hist.p95
        ));
        output.push_str(&render_ascii_histogram(&hist.bins));
        output.push('\n');
    }
    output
}

fn render_ascii_histogram(bins: &[usize]) -> String {
    if bins.is_empty() {
        return String::new();
    }

    let max_count = *bins.iter().max().unwrap_or(&1);
    let width = 50;
    let mut lines = vec![];

    for (i, &count) in bins.iter().enumerate() {
        let bar_len = if max_count > 0 {
            (count as f64 / max_count as f64 * width as f64) as usize
        } else {
            0
        };
        let bar = "█".repeat(bar_len);
        let label = format!("{:>3}-{:<3}%", i * 10, (i + 1) * 10);
        lines.push(format!("{} │{} {}", label, bar, count));
    }

    lines.join("\n")
}

fn render_top_n(results: &[(String, f64)], n: usize) -> String {
    results
        .iter()
        .take(n)
        .enumerate()
        .map(|(i, (name, eff))| {
            let mark = if i == 0 { " 🏆" } else { "" };
            format!("| {} | {} | {:.1}%{} |", i + 1, name, eff, mark)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_bottom_n(results: &[(String, f64)], n: usize) -> String {
    let len = results.len();
    results
        .iter()
        .skip(len.saturating_sub(n))
        .enumerate()
        .map(|(i, (name, eff))| format!("| {} | {} | {:.1}% |", len - n + i + 1, name, eff))
        .collect::<Vec<_>>()
        .join("\n")
}

fn scenario_description(name: &str) -> &'static str {
    SCENARIO_DESCS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, d)| *d)
        .unwrap_or("")
}

