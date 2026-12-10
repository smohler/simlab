use super::{BenchmarkReport, REPORT_DIR};
use std::fs;

pub fn write_all(report: &BenchmarkReport, _ts: &str) -> std::io::Result<()> {
    save_json(report)?;
    save_outputs(report)?;
    update_readme()
}

fn save_outputs(report: &BenchmarkReport) -> std::io::Result<()> {
    save_markdown(report)?;
    save_badges(report)
}

fn save_json(report: &BenchmarkReport) -> std::io::Result<()> {
    let path = format!("{}/{}_report.json", REPORT_DIR, report.type_name);
    let json = serde_json::to_string_pretty(report)?;
    fs::write(path, json)
}

fn save_markdown(report: &BenchmarkReport) -> std::io::Result<()> {
    let path = format!("{}/{}_report.md", REPORT_DIR, report.type_name);
    let md = super::template::render(report);
    fs::write(path, md)
}

fn save_badges(report: &BenchmarkReport) -> std::io::Result<()> {
    let path = format!("{}/{}_badges.json", REPORT_DIR, report.type_name);
    let badges = generate_badges(report);
    let json = serde_json::to_string_pretty(&badges)?;
    fs::write(path, json)
}

fn generate_badges(report: &BenchmarkReport) -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": 1,
        "label": "scheduler winner",
        "message": report.winner,
        "color": "blue"
    })
}

fn update_readme() -> std::io::Result<()> {
    Ok(())
}

pub fn log_success() {
    eprintln!("\n✅ Benchmark report saved to {}/", REPORT_DIR);
}
