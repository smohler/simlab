use super::BenchmarkReport;
use std::fs;
use std::path::Path;

pub fn write_all(dir: &Path, report: &BenchmarkReport) -> std::io::Result<()> {
    save_json(dir, report)?;
    save_markdown(dir, report)?;
    save_badges(dir, report)
}

fn save_json(dir: &Path, report: &BenchmarkReport) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(report)?;
    fs::write(dir.join(format!("{}_report.json", report.type_name)), json)
}

fn save_markdown(dir: &Path, report: &BenchmarkReport) -> std::io::Result<()> {
    let md = super::template::render(report);
    fs::write(dir.join(format!("{}_report.md", report.type_name)), md)
}

fn save_badges(dir: &Path, report: &BenchmarkReport) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(&generate_badges(report))?;
    fs::write(dir.join(format!("{}_badges.json", report.type_name)), json)
}

fn generate_badges(report: &BenchmarkReport) -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": 1,
        "label": "scheduler winner",
        "message": report.winner,
        "color": "blue"
    })
}

pub fn log_success(dir: &Path) {
    eprintln!("\n✅ Benchmark report saved to {}/", dir.display());
}
