//! A manifest back out as TOML, in the shape a person writes one: `[lab]`, `[transit]`,
//! `[operators]`, each `[[zone]]`, each `[[carrier]]`, then one `[[bench]]` per bench (its `zone` under its name) with each instrument
//! on its own line as an inline table, `name` first. `toml::to_string` is valid but unreadable for this — it expands every instrument
//! into its own `[[bench.instruments]]` block and sorts every key — and an exported lab is a
//! file someone will open and edit.
//!
//! Every value goes through `toml::Value`'s own formatting, so quoting and escaping are the
//! TOML library's, not this file's. Pinned by a round-trip: `parse(&to_toml(m)) == m`, over a lab stating
//! every field (`tests/writer.rs`).

use std::fmt::Write;

use crate::carry::Carrier;
use crate::model::{Bench, Instrument, Manifest};
use crate::zone::Zone;

pub fn to_toml(m: &Manifest) -> String {
    let mut out = String::new();
    lab(&mut out, m);
    transit(&mut out, m);
    operators(&mut out, m);
    m.zones.iter().for_each(|z| zone(&mut out, z));
    m.carriers.iter().for_each(|c| carrier(&mut out, c));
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

/// A `[[carrier]]` table, its fields in the order a person reads them.
fn carrier(out: &mut String, c: &Carrier) {
    let toml::Value::Table(t) = toml::Value::try_from(c).expect("a carrier is plain values") else { unreachable!("a struct is a table") };
    out.push_str("[[carrier]]\n");
    let listed = ["name", "kind", "count", "benches", "hours"].into_iter().filter_map(|k| t.get(k).map(|v| (k, v)));
    listed.for_each(|(k, v)| { let _ = writeln!(out, "{k} = {}", value(v)); });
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

/// The instrument's fields in the order a person reads them: who it is, its class and time, then
/// how it operates (hours, failures, setup, batch, attended minutes, storage, room beside it). Its own serde
/// skips every default, so only what the lab states is written; a field missing from `ORDER`
/// is still written, after these, rather than dropped.
const ORDER: [&str; 19] = [
    "name", "capacity", "duration", "type", "processing_time", "hours", "finish_in_hours", "fail_rate",
    "mtbf", "repair", "setup", "batch", "batch_wait", "load", "unload", "holds", "stack", "hotel", "hotel_arm",
];

fn instrument(i: &Instrument) -> String {
    let toml::Value::Table(t) = toml::Value::try_from(i).expect("an instrument is plain values") else { unreachable!("a struct is a table") };
    let listed = ORDER.iter().filter_map(|k| t.get(*k).map(|v| (*k, v)));
    let rest = t.iter().filter(|(k, _)| !ORDER.contains(&k.as_str())).map(|(k, v)| (k.as_str(), v));
    inline(listed.chain(rest))
}

/// `[operators]`, when the lab states them.
fn operators(out: &mut String, m: &Manifest) {
    let Some(ops) = &m.operators else { return };
    let toml::Value::Table(t) = toml::Value::try_from(ops).expect("operators are plain values") else { unreachable!("a struct is a table") };
    out.push_str("[operators]\n");
    t.iter().for_each(|(k, v)| { let _ = writeln!(out, "{k} = {}", value(v)); });
    out.push('\n');
}

/// `{ k = v, ... }` in the order given.
fn inline<'a>(fields: impl Iterator<Item = (&'a str, &'a toml::Value)>) -> String {
    let fields: Vec<String> = fields.map(|(k, v)| format!("{k} = {}", value(v))).collect();
    format!("{{ {} }}", fields.join(", "))
}

/// A value on one line; a table inline, `distribution` first (the tag a reader looks for).
fn value(v: &toml::Value) -> String {
    let toml::Value::Table(t) = v else { return v.to_string() };
    let tag = t.get_key_value("distribution").map(|(k, v)| (k.as_str(), v));
    inline(tag.into_iter().chain(t.iter().filter(|(k, _)| *k != "distribution").map(|(k, v)| (k.as_str(), v))))
}

/// `[lab]`, when the lab states its name or its measuring types.
fn lab(out: &mut String, m: &Manifest) {
    if m.lab.name.is_none() && m.lab.measure.is_none() {
        return;
    }
    let _ = writeln!(out, "[lab]");
    if let Some(name) = &m.lab.name {
        let _ = writeln!(out, "name = {}", text(name));
    }
    if let Some(types) = &m.lab.measure {
        let _ = writeln!(out, "measure = {}", toml::Value::Array(types.iter().map(|t| text(t)).collect()));
    }
    let _ = writeln!(out);
}

fn text(s: &str) -> toml::Value {
    toml::Value::String(s.to_string())
}
