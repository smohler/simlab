//! The samply profile <-> presymbolicate sidecar join, plus the sample tally.
//!
//! Split out of `profrank.rs` to keep both files under the 250 LOC limit; the
//! move is behaviour-preserving. Lives at `src/bin/profrank/rank.rs` because
//! Cargo auto-discovers `src/bin/*.rs` as bin targets but not nested files.
//!
//! The join, proven empirically (samply 0.13.1 does not document it):
//!   1. `syms.string_table` — flat list of symbol names and absolute paths.
//!   2. `syms.data[]` — one entry per lib: `debug_name` + `symbol_table` of
//!      `{rva, size, symbol}`, some rows carrying inline `frames`.
//!   3. `threads[0].samples.stack` -> `stackTable.frame` -> `frameTable`.
//!   4. Lib for a frame: `funcTable.resource` -> `resourceTable.lib` ->
//!      `libs[].debugName`. NOT by address range: `libs[]` has no start/end.
//!   5. Resolve: bisect the lib's sorted rvas, accept if `addr < rva + size`.

use std::collections::HashMap;

use serde_json::Value;

const OUTSIDE: &str = "<outside simlab>";
const OWN_LIB: &str = "simlab";

/// frameTable index -> (function label, file label).
pub type Labels = Vec<(String, String)>;

/// One resolvable symbol row: [rva, size) and its name/file string indices.
struct Row {
    rva: u64,
    size: u64,
    symbol: usize,
    file: Option<usize>,
}

fn idx(v: &Value) -> Option<usize> {
    v.as_u64().map(|n| n as usize)
}

/// debug_name -> rows sorted by rva, for bisecting.
fn symtables(syms: &Value) -> HashMap<String, Vec<Row>> {
    let mut out = HashMap::new();
    for lib in syms["data"].as_array().into_iter().flatten() {
        let mut rows: Vec<Row> =
            lib["symbol_table"].as_array().into_iter().flatten().map(row).collect();
        rows.sort_by_key(|r| r.rva);
        out.insert(lib["debug_name"].as_str().unwrap_or_default().to_string(), rows);
    }
    out
}

/// Innermost inline frame's file is the one that names a real source line.
fn row(r: &Value) -> Row {
    let frames = r["frames"].as_array();
    Row {
        rva: r["rva"].as_u64().unwrap_or(0),
        size: r["size"].as_u64().unwrap_or(0),
        symbol: idx(&r["symbol"]).unwrap_or(0),
        file: frames.and_then(|f| f.last()).and_then(|f| idx(&f["file"])),
    }
}

/// `funcTable.resource` -> `resourceTable.lib` -> `libs[].debugName`.
fn libof(thread: &Value, libs: &[String], func: Option<usize>) -> Option<String> {
    let ri = idx(&thread["funcTable"]["resource"][func?])?;
    let li = idx(&thread["resourceTable"]["lib"][ri])?;
    libs.get(li).cloned()
}

/// The symbol row covering `addr` in `lib`, or None.
fn hit<'a>(tables: &'a HashMap<String, Vec<Row>>, lib: &str, addr: u64) -> Option<&'a Row> {
    let rows = tables.get(lib)?;
    let i = rows.partition_point(|r| r.rva <= addr).checked_sub(1)?;
    let row = &rows[i];
    (addr < row.rva + row.size).then_some(row)
}

/// (function label, file label) for one frame. Never silently empty.
fn label(lib: Option<&str>, row: Option<&Row>, strings: &[String], addr: u64, repo: &str)
    -> (String, String) {
    if lib != Some(OWN_LIB) {
        return (OUTSIDE.to_string(), OUTSIDE.to_string());
    }
    let Some(row) = row else {
        return (format!("<unresolved> {} +0x{:x}", OWN_LIB, addr), OUTSIDE.to_string());
    };
    let name = strings.get(row.symbol).cloned().unwrap_or_default();
    (name, filelabel(row.file.and_then(|f| strings.get(f)), repo))
}

/// Repo-relative when the path is ours, `<no file>` when the sidecar had none.
fn filelabel(path: Option<&String>, repo: &str) -> String {
    let Some(path) = path else {
        return "<no file>".to_string();
    };
    let prefix = format!("{}/", repo);
    path.strip_prefix(&prefix).map_or_else(|| OUTSIDE.to_string(), str::to_string)
}

pub fn framelabels(profile: &Value, syms: &Value) -> Labels {
    let thread = &profile["threads"][0];
    let libs: Vec<String> = profile["libs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| l["debugName"].as_str().unwrap_or_default().to_string())
        .collect();
    let tables = symtables(syms);
    let strings = strvec(syms);
    let repo = repo_root();
    (0..idx(&thread["frameTable"]["length"]).unwrap_or(0))
        .map(|i| onelabel(thread, &libs, &tables, &strings, &repo, i))
        .collect()
}

fn onelabel(
    thread: &Value,
    libs: &[String],
    tables: &HashMap<String, Vec<Row>>,
    strings: &[String],
    repo: &str,
    i: usize,
) -> (String, String) {
    let addr = thread["frameTable"]["address"][i].as_u64().unwrap_or(0);
    let lib = libof(thread, libs, idx(&thread["frameTable"]["func"][i]));
    let row = lib.as_deref().and_then(|l| hit(tables, l, addr));
    label(lib.as_deref(), row, strings, addr, repo)
}

fn strvec(syms: &Value) -> Vec<String> {
    syms["string_table"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_str().unwrap_or_default().to_string())
        .collect()
}

/// `CARGO_MANIFEST_DIR` at build time — the file labels are only repo-relative
/// for a binary built in this checkout, which is the only way it is invoked.
fn repo_root() -> String {
    env!("CARGO_MANIFEST_DIR").to_string()
}

pub fn samples(profile: &Value) -> Vec<usize> {
    profile["threads"][0]["samples"]["stack"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(idx)
        .collect()
}

/// Frame indices from `node` up to the root.
fn walk(stacks: &Value, mut node: usize) -> Vec<usize> {
    let mut out = Vec::new();
    loop {
        if let Some(f) = idx(&stacks["frame"][node]) {
            out.push(f);
        }
        match idx(&stacks["prefix"][node]) {
            Some(p) => node = p,
            None => return out,
        }
    }
}

fn bump(counts: &mut HashMap<String, usize>, key: &str) {
    *counts.entry(key.to_string()).or_insert(0) += 1;
}

/// Four {label: samples} maps: self/inclusive x function/file.
pub fn tally(profile: &Value, labels: &Labels) -> [HashMap<String, usize>; 4] {
    let stacks = &profile["threads"][0]["stackTable"];
    let mut out: [HashMap<String, usize>; 4] = Default::default();
    for node in samples(profile) {
        let frames = walk(stacks, node);
        let Some(&leaf) = frames.first() else { continue };
        bump(&mut out[0], &labels[leaf].0);
        bump(&mut out[1], &labels[leaf].1);
        inclusive(&mut out, labels, &frames);
    }
    out
}

/// Distinct labels per sample: a recursive frame counted twice exceeds 100%.
fn inclusive(out: &mut [HashMap<String, usize>; 4], labels: &Labels, frames: &[usize]) {
    let funcs: std::collections::HashSet<&String> = frames.iter().map(|&f| &labels[f].0).collect();
    for name in funcs {
        bump(&mut out[2], name);
    }
    let files: std::collections::HashSet<&String> = frames.iter().map(|&f| &labels[f].1).collect();
    for path in files {
        bump(&mut out[3], path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Two samples sharing a stack: leaf `b`, parent `a`. Self must credit only
    /// `b`; inclusive must credit both, once each per sample.
    fn fixture() -> Value {
        json!({"threads": [{
            "samples": {"stack": [1, 1]},
            "stackTable": {"frame": [0, 1], "prefix": [null, 0]},
        }]})
    }

    #[test]
    fn self_counts_leaf_only_inclusive_counts_whole_stack() {
        let labels = vec![("a".into(), "a.rs".into()), ("b".into(), "b.rs".into())];
        let out = tally(&fixture(), &labels);
        assert_eq!(out[0].get("b"), Some(&2), "leaf gets self time");
        assert_eq!(out[0].get("a"), None, "parent gets no self time");
        assert_eq!(out[2].get("a"), Some(&2), "parent gets inclusive time");
        assert_eq!(out[2].get("b"), Some(&2), "leaf gets inclusive time too");
    }

    /// A recursive stack must not credit one function twice in one sample --
    /// that is how an inclusive column exceeds 100%.
    #[test]
    fn recursion_credits_a_function_once_per_sample() {
        let labels = vec![("r".into(), "r.rs".into()), ("r".into(), "r.rs".into())];
        let out = tally(&fixture(), &labels);
        assert_eq!(out[2].get("r"), Some(&2), "2 samples, not 4 frames");
        assert_eq!(out[3].get("r.rs"), Some(&2));
    }

    /// `hit` accepts an address inside [rva, rva+size) and rejects the gap past
    /// the end of a symbol -- the bisect is off-by-one prone in both directions.
    #[test]
    fn symbol_lookup_respects_size() {
        let mut tables = HashMap::new();
        tables.insert(
            "l".to_string(),
            vec![Row { rva: 0x10, size: 0x8, symbol: 3, file: None }],
        );
        assert!(hit(&tables, "l", 0x0F).is_none(), "before the symbol");
        assert_eq!(hit(&tables, "l", 0x10).map(|r| r.symbol), Some(3), "at start");
        assert_eq!(hit(&tables, "l", 0x17).map(|r| r.symbol), Some(3), "last byte");
        assert!(hit(&tables, "l", 0x18).is_none(), "one past the end");
    }
}
