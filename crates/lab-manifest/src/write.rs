//! A manifest back out as TOML, in the shape a person writes one: `[lab]`, `[transit]`, each
//! `[[zone]]`, then one `[[bench]]` per bench (its `zone` under its name) with each instrument
//! on its own line as an inline table, `name` first. `toml::to_string` is valid but unreadable for this — it expands every instrument
//! into its own `[[bench.instruments]]` block and sorts every key — and an exported lab is a
//! file someone will open and edit.
//!
//! Every value goes through `toml::Value`'s own formatting, so quoting and escaping are the
//! TOML library's, not this file's. Pinned by a round-trip: `parse(&to_toml(m)) == m`.

use std::fmt::Write;

use crate::model::{Bench, Instrument, Manifest};
use crate::timing::Timing;
use crate::zone::Zone;

pub fn to_toml(m: &Manifest) -> String {
    let mut out = String::new();
    if let Some(name) = &m.lab.name {
        let _ = writeln!(out, "[lab]\nname = {}\n", text(name));
    }
    transit(&mut out, m);
    m.zones.iter().for_each(|z| zone(&mut out, z));
    for bench in &m.benches {
        write_bench(&mut out, bench);
    }
    out
}

fn transit(out: &mut String, m: &Manifest) {
    let pairs = [("within_bench", m.transit.within_bench), ("between_benches", m.transit.between_benches)];
    if pairs.iter().all(|(_, v)| v.is_none()) {
        return;
    }
    out.push_str("[transit]\n");
    for (key, value) in pairs {
        if let Some(v) = value {
            let _ = writeln!(out, "{key} = {}", toml::Value::Float(v));
        }
    }
    out.push('\n');
}

/// A `[[zone]]` table, `copies` and `batches` only when they say more than the default.
fn zone(out: &mut String, z: &Zone) {
    let _ = writeln!(out, "[[zone]]\nname = {}", text(&z.name));
    if z.copies != 1 {
        let _ = writeln!(out, "copies = {}", z.copies);
    }
    if let Some(b) = z.batches {
        let _ = writeln!(out, "batches = {b}");
    }
    out.push('\n');
}

fn write_bench(out: &mut String, b: &Bench) {
    let _ = writeln!(out, "[[bench]]\nname = {}", text(&b.name));
    if let Some(z) = &b.zone {
        let _ = writeln!(out, "zone = {}", text(z));
    }
    out.push_str("instruments = [\n");
    for inst in &b.instruments {
        let _ = writeln!(out, "  {},", instrument(inst));
    }
    out.push_str("]\n\n");
}

fn instrument(i: &Instrument) -> String {
    let mut fields = vec![format!("name = {}", text(&i.name)), format!("capacity = {}", text(i.capacity.name()))];
    if let Some(d) = i.duration {
        fields.push(format!("duration = {}", text(d.name())));
    }
    if let Some(t) = &i.instrument_type {
        fields.push(format!("type = {}", text(t)));
    }
    if let Some(t) = &i.processing_time {
        fields.push(format!("processing_time = {}", timing(t)));
    }
    format!("{{ {} }}", fields.join(", "))
}

/// `distribution` first, then the family's parameters: the tag is what a reader looks for.
fn timing(t: &Timing) -> String {
    let table = match toml::Value::try_from(t).expect("a timing is plain numbers") {
        toml::Value::Table(table) => table,
        minutes => return minutes.to_string(),
    };
    let tag = table.get("distribution").map(|v| format!("distribution = {v}"));
    let rest = table.iter().filter(|(k, _)| *k != "distribution").map(|(k, v)| format!("{k} = {v}"));
    let fields: Vec<String> = tag.into_iter().chain(rest).collect();
    format!("{{ {} }}", fields.join(", "))
}

fn text(s: &str) -> toml::Value {
    toml::Value::String(s.to_string())
}
