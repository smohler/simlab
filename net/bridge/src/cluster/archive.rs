//! A run's stamps and logs: read LIVE while the cluster holds them, from the archive after.
//!
//! Live stamps are the database service's own `GET /workflows/{id}/stamps` (latest
//! attempt, ordered by `task_id`), curled from inside its pod — which retires the psql
//! plumbing and the DDL `run/stamps.rs` had to duplicate. Live logs are `kubectl logs`
//! over every fleet pod, parsed by [`log_lines`].
//!
//! `--down` writes both to `target/fleet/archive/<workflow>/` before anything is deleted,
//! because deleting the cluster deletes every pod's stdout with it, and the RDS instance is
//! per bring-up. After that the files ARE the run's record.
//!
//! The logs are not tagged by workflow — a pod's stdout is the fleet's, not one run's — so
//! every workflow archived from one fleet carries that fleet's whole log.
//!
//! `plain` is lifted VERBATIM from `run/logs.rs` (since deleted; behaviour-preserving move).
//! The line split is that file's `split`, re-cut for kubectl's `[pod/<pod>/<container>]
//! <stamp>` prefix in place of compose's `service | <stamp>`; `rows` without its CSV is
//! [`log_lines`].

use super::kubectl::{k3s_running, kubectl};
use super::manifest::DATABASE_PORT;
use super::{NAMESPACE, PART, PART_LABEL, state_dir};
use std::path::{Path, PathBuf};

pub const STAMPS_FILE: &str = "stamps.json";
pub const LOGS_FILE: &str = "logs.json";

/// One archived log line, in the row shape the host reads (`fidelity/logs.rs`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LogLine {
    pub service: String,
    pub stamped: String,
    pub line: String,
}

/// `--stamps`: this run's stamps as JSON.
pub fn stamps(workflow: &str) -> Result<String, String> {
    read(workflow, STAMPS_FILE, live_stamps)
}

/// `--logs`: this run's log lines as JSON.
pub fn logs(workflow: &str) -> Result<String, String> {
    read(workflow, LOGS_FILE, |_| live_logs())
}

/// Live only when [`live_answers`] says so. Being up is not enough: a fleet that never ran
/// this workflow would answer an archived run's read with `[]` stamps and its own logs.
fn read(workflow: &str, file: &str, live: fn(&str) -> Result<String, String>) -> Result<String, String> {
    valid_workflow(workflow)?;
    let path = dir(workflow)?.join(file);
    let up = k3s_running();
    if live_answers(up, up && holds(&live_stamps(workflow)), path.is_file()) {
        return live(workflow);
    }
    let missing = |_| format!("no fleet holds this run and nothing was archived at {}", path.display());
    std::fs::read_to_string(&path).map_err(missing)
}

/// The live fleet answers when it HOLDS the workflow (has stamps for it), or when it is up
/// and nothing was archived, which leaves it the only witness. Otherwise the archive does.
pub fn live_answers(up: bool, holds: bool, archived: bool) -> bool {
    up && (holds || !archived)
}

/// Whether a live stamps read found rows. A failed read and `[]` both hold nothing.
pub fn holds(stamps: &Result<String, String>) -> bool {
    stamps.as_ref().is_ok_and(|text| has_rows(text))
}

/// A JSON array with at least one element.
pub fn has_rows(json: &str) -> bool {
    serde_json::from_str::<Vec<serde_json::Value>>(json).is_ok_and(|rows| !rows.is_empty())
}

/// Archive EVERY workflow the fleet's database holds stamps for, not just the one staged
/// for this teardown: `--deploy down` stages the caller's params, and a run on a fleet that
/// was already up has no guard and so no down of its own. A fleet that never dispatched
/// holds none and writes nothing, so it cannot replace the last real run's record.
pub fn archive_all() -> Result<(), String> {
    let workflows = live_workflows()?;
    if workflows.is_empty() {
        return Ok(());
    }
    let logs = live_logs()?;
    joined(workflows.iter().map(|w| archive_one(w, &logs)).collect())
}

/// Both files, or neither. A workflow whose stamps read back empty is skipped, never
/// written: an empty record over a real one is the loss this exists to prevent.
fn archive_one(workflow: &str, logs: &str) -> Result<(), String> {
    valid_workflow(workflow)?;
    let stamps = live_stamps(workflow)?;
    if !has_rows(&stamps) {
        return Ok(());
    }
    replace(&created(workflow)?, &[(STAMPS_FILE, &stamps), (LOGS_FILE, logs)])
}

/// Each file staged beside itself and renamed into place, so a reader, or a second `--down`
/// racing this one (Ctrl-C sends two), sees a whole old file or a whole new one.
pub fn replace(dir: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    let staged = files.iter().map(|(name, text)| stage(dir, name, text)).collect::<Result<Vec<_>, _>>()?;
    let renamed = |(tmp, path): (PathBuf, PathBuf)| {
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    };
    joined(staged.into_iter().map(renamed).collect())
}

/// `<dir>/.<name>.<pid>.tmp`, written; the pid keeps two processes' stages apart.
fn stage(dir: &Path, name: &str, text: &str) -> Result<(PathBuf, PathBuf), String> {
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    Ok((tmp, dir.join(name)))
}

/// `Ok` when every step did, else every reason, `; `-joined.
pub fn joined(results: Vec<Result<(), String>>) -> Result<(), String> {
    let failed: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    failed.is_empty().then_some(()).ok_or_else(|| failed.join("; "))
}

fn dir(workflow: &str) -> Result<PathBuf, String> {
    Ok(state_dir()?.join("archive").join(workflow))
}

fn created(workflow: &str) -> Result<PathBuf, String> {
    let dir = dir(workflow)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// `GET <path>` on the database service, curled from inside its own pod.
fn database(path: &str) -> Result<String, String> {
    let url = format!("http://127.0.0.1:{DATABASE_PORT}{path}");
    let args = ["-n", NAMESPACE, "exec", "deploy/database", "-c", "state", "--", "curl", "-sf", &url];
    Ok(kubectl(&args, None)?.trim().to_string())
}

fn live_stamps(workflow: &str) -> Result<String, String> {
    database(&format!("/workflows/{workflow}/stamps"))
}

/// The database's `GET /workflows`: every workflow id holding a stamp.
fn live_workflows() -> Result<Vec<String>, String> {
    let text = database("/workflows")?;
    serde_json::from_str(&text).map_err(|e| format!("workflow list: {e}: {text}"))
}

fn live_logs() -> Result<String, String> {
    let selector = format!("{PART_LABEL}={PART}");
    let args = ["-n", NAMESPACE, "logs", "-l", &selector, "--all-containers", "--prefix",
        "--timestamps", "--tail=-1", "--max-log-requests=50"];
    let lines = log_lines(&kubectl(&args, None)?);
    serde_json::to_string(&lines).map_err(|e| format!("log archive: {e}"))
}

/// The id names a path segment and a URL segment, so it is held to `[A-Za-z0-9._-]+`.
/// That check is what replaces psql's `:'id'` binding. `.` and `..` alone are refused too:
/// they are made of allowed characters and still walk the archive tree.
pub fn valid_workflow(workflow: &str) -> Result<(), String> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let dots = workflow.chars().all(|c| c == '.');
    match !workflow.is_empty() && !dots && workflow.chars().all(allowed) {
        true => Ok(()),
        false => Err(format!("workflow id '{workflow}' must match [A-Za-z0-9._-]+")),
    }
}

/// `kubectl logs --prefix --timestamps` output as rows, ANSI stripped, sorted (stably) by
/// stamp. A line without both a prefix and a stamp is not a log line and is dropped.
pub fn log_lines(text: &str) -> Vec<LogLine> {
    let mut rows: Vec<LogLine> = text.lines().filter_map(split).collect();
    rows.sort_by(|a, b| a.stamped.cmp(&b.stamped));
    rows
}

/// `[pod/devices-0/client] 2026-11-26T10:00:00.1Z the message`.
fn split(line: &str) -> Option<LogLine> {
    let (prefix, rest) = line.strip_prefix("[pod/")?.split_once("] ")?;
    let (stamped, message) = rest.split_once(' ').unwrap_or((rest, ""));
    let stamp_like = stamped.starts_with(|c: char| c.is_ascii_digit()) && stamped.contains('T');
    stamp_like.then(|| LogLine {
        service: prefix.to_string(),
        stamped: stamped.to_string(),
        line: plain(message),
    })
}

/// What `--no-color` does NOT cover: it colours DOCKER's own service prefix, while each
/// container's `tracing` output arrives with its escapes intact (measured:
/// `\x1B[33m[CLIENT]\x1B[0m Logging initialized`). Stripped on the way in, or every later
/// `grep`/`LIKE` has to spell ANSI. The emoji markers `just analyze-logs` selects on are
/// text and survive.
fn plain(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message.chars();
    while let Some(c) = rest.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if rest.next() == Some('[') {
            rest.by_ref().find(|c| ('@'..='~').contains(c));
        }
    }
    out
}

#[cfg(test)]
#[path = "archivetests.rs"]
mod archivetests;
