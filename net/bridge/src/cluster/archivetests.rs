//! The archive's decisions, without a cluster: which source answers a read, what counts as
//! a record worth writing, and that a write replaces whole files.

use super::*;

/// A fleet that is up answers only for a workflow it holds, or one nobody archived. An
/// archived run read while another fleet is up comes from the archive: the live fleet would
/// answer `[]` stamps and its own logs under that run's name.
#[test]
fn the_live_fleet_answers_only_for_a_workflow_it_holds_or_nobody_archived() {
    assert!(live_answers(true, true, true), "this fleet ran it: live, archive or not");
    assert!(!live_answers(true, false, true), "another fleet's run: its archive");
    assert!(live_answers(true, false, false), "nothing archived: the fleet is the only witness");
    assert!(!live_answers(false, false, true), "no fleet: the archive");
    assert!(!live_answers(false, false, false), "no fleet, no archive: the missing-archive error");
}

/// `[]` is a 200 from a database that has no stamps for the id, which is what a fleet that
/// never dispatched answers. It holds nothing, so it neither answers a read nor gets archived.
#[test]
fn an_empty_or_failed_stamps_read_holds_nothing() {
    assert!(holds(&Ok(r#"[{"task_id":"op1"}]"#.to_string())));
    assert!(!holds(&Ok("[]".to_string())));
    assert!(!holds(&Ok(String::new())), "curl printed nothing");
    assert!(!holds(&Err("deploy/database not found".to_string())));
    assert!(!has_rows("{}"), "not an array");
}

/// The archive replaces whole files and leaves no staging file behind.
#[test]
fn a_replace_swaps_whole_files_and_leaves_no_stage() {
    let dir = std::env::temp_dir().join(format!("simlab-archive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(STAMPS_FILE), "[old]").unwrap();
    replace(&dir, &[(STAMPS_FILE, "[new]"), (LOGS_FILE, "[logs]")]).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(STAMPS_FILE)).unwrap(), "[new]");
    assert_eq!(std::fs::read_to_string(dir.join(LOGS_FILE)).unwrap(), "[logs]");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every failure is reported, not just the first.
#[test]
fn an_archive_reports_every_failure() {
    assert_eq!(joined(vec![Ok(()), Ok(())]), Ok(()));
    let both = joined(vec![Err("stamps: 500".into()), Err("logs: gone".into())]);
    assert_eq!(both, Err("stamps: 500; logs: gone".to_string()));
}
