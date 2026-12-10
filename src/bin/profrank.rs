//! Rank the functions and files in a samply profile by CPU time.
//!
//! `samply record --save-only` writes a profile whose every function name is a
//! hex address; `--unstable-presymbolicate` writes a `<profile>.syms.json`
//! sidecar with the real names, source paths and inline frames, but nothing
//! joins the two. This does the join and prints four tables to stdout:
//! functions and files, each by self and by inclusive time.
//!
//! Self counts only the leaf frame of a sample. Inclusive walks the stack to
//! the root and credits each distinct function once, which is the only column
//! that survives release inlining — self time puts the engine loop at ~81% and
//! everything below it near zero.
//!
//! Usage: profrank <profile.json> [top_n]
//!
//! Ported from the equivalent Python script (deleted): this repo is Rust, so
//! the tool ships as a Rust bin. Behaviour-preserving — same join, same four
//! tables, same stdout format. Recording the profile with a plain `.json`
//! output path keeps this free of a gzip dependency.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

#[path = "profrank/rank.rs"]
mod rank;

use rank::{framelabels, tally, Labels};

/// A frame every sample passes through is a call-tree root, not a hotspot.
const ROOT_CUTOFF: f64 = 99.0;

fn die(msg: &str) -> ! {
    eprintln!("profrank: {}", msg);
    std::process::exit(1);
}

/// Profile plus its presymbolicate sidecar. Missing sidecar is fatal.
///
/// samply strips a trailing `.gz` and nothing else: `-o p.json` writes
/// `p.syms.json`, `-o p.json.gz` writes `p.json.syms.json`.
fn load(path: &str) -> (Value, Value) {
    if path.ends_with(".gz") {
        die("gzipped profile: record with `-o /tmp/simlab-prof.json` (no .gz)");
    }
    let side = format!("{}.syms.json", path.strip_suffix(".json").unwrap_or(path));
    if !Path::new(&side).exists() {
        die(&format!(
            "no sidecar at {} -- re-record with \
             `samply record --save-only --unstable-presymbolicate`",
            side
        ));
    }
    (read(path), read(&side))
}

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| die(&format!("cannot read {}: {}", path, e)));
    serde_json::from_str(&text).unwrap_or_else(|e| die(&format!("bad JSON in {}: {}", path, e)))
}

/// Ranked (percent, samples, label), highest first, capped at `top`.
fn rows(counts: &HashMap<String, usize>, total: usize, top: usize) -> Vec<(f64, usize, String)> {
    let mut ranked: Vec<_> = counts.iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(top)
        .map(|(name, &n)| (100.0 * n as f64 / total as f64, n, name.clone()))
        .collect()
}

/// One ranked table. `split` separates call-tree roots from hotspots.
fn table(title: &str, counts: &HashMap<String, usize>, total: usize, top: usize, split: bool) {
    println!("\n{}  (of {} samples)", title, total);
    let mut seen_root = false;
    for (pct, n, name) in rows(counts, total, top) {
        if split && pct >= ROOT_CUTOFF {
            seen_root = true;
        } else if seen_root {
            println!("  ---- below the call-tree root ----");
            seen_root = false;
        }
        println!("  {:6.2}%  {:5}  {}", pct, n, name);
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() < 2 {
        die("usage: profrank <profile.json> [top_n]");
    }
    let top: usize = argv.get(2).map_or(10, |s| s.parse().unwrap_or(10));
    let (profile, syms) = load(&argv[1]);
    let labels: Labels = framelabels(&profile, &syms);
    let counts = tally(&profile, &labels);
    let total = rank::samples(&profile).len();
    let base = Path::new(&argv[1]).file_name().unwrap().to_string_lossy();
    println!("=== {} — top {} by CPU time ===", base, top);
    report(&counts, total, top);
}

/// Self before inclusive, functions before files — the order to read them in.
fn report(counts: &[HashMap<String, usize>; 4], total: usize, top: usize) {
    table("FUNCTIONS by self time (leaf frame only)", &counts[0], total, top, false);
    table("FUNCTIONS by inclusive time (whole stack)", &counts[2], total, top, true);
    table("FILES by self time (leaf frame only)", &counts[1], total, top, false);
    table("FILES by inclusive time (whole stack)", &counts[3], total, top, true);
}
