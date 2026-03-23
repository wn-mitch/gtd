use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Create a fresh temp dir and return (dir, path_string) for GTD_DATA.
fn setup() -> (TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tasks.json").to_string_lossy().to_string();
    (dir, path)
}

fn gtd(data_path: &str) -> Command {
    let mut cmd = Command::cargo_bin("gtd").unwrap();
    cmd.env("GTD_DATA", data_path);
    cmd
}

// ── Add ──────────────────────────────────────────────────────────────────────

#[test]
fn add_defaults_to_inbox() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Buy groceries"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added t001: Buy groceries [inbox]"));
}

#[test]
fn add_with_status() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Deploy v2", "--status", "next"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[next]"));
}

#[test]
fn add_with_all_flags() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add",
            "Big task",
            "--status",
            "waiting",
            "--project",
            "work",
            "--due",
            "2026-04-01",
            "--notes",
            "some notes",
            "--waiting-on",
            "Alice",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added t001: Big task [waiting]"));
}

#[test]
fn add_increments_ids() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "First"]).assert().success();
    gtd(&path)
        .args(["add", "Second"])
        .assert()
        .success()
        .stdout(predicate::str::contains("t002"));
    gtd(&path)
        .args(["add", "Third"])
        .assert()
        .success()
        .stdout(predicate::str::contains("t003"));
}

// ── Done ─────────────────────────────────────────────────────────────────────

#[test]
fn done_marks_task_complete() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Task"]).assert().success();
    gtd(&path)
        .args(["done", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Done t001: Task"));

    // Verify it's actually done
    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("status: done"))
        .stdout(predicate::str::contains("completed:"));
}

#[test]
fn done_nonexistent_fails() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["done", "t999"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

// ── Drop ─────────────────────────────────────────────────────────────────────

#[test]
fn drop_marks_done_with_dropped_note() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Bad idea"]).assert().success();
    gtd(&path)
        .args(["drop", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dropped t001"));

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[dropped]"))
        .stdout(predicate::str::contains("status: done"));
}

#[test]
fn drop_appends_to_existing_notes() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Task", "--notes", "original note"])
        .assert()
        .success();
    gtd(&path).args(["drop", "t001"]).assert().success();

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("original note [dropped]"));
}

// ── Edit ─────────────────────────────────────────────────────────────────────

#[test]
fn edit_updates_title() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Old title"]).assert().success();
    gtd(&path)
        .args(["edit", "t001", "--title", "New title"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated t001: New title"));
}

#[test]
fn edit_updates_status() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Task"]).assert().success();
    gtd(&path)
        .args(["edit", "t001", "--status", "next"])
        .assert()
        .success();

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("status: next"));
}

#[test]
fn edit_clears_field_with_none() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Task", "--notes", "some notes"])
        .assert()
        .success();
    gtd(&path)
        .args(["edit", "t001", "--notes", "none"])
        .assert()
        .success();

    // notes should no longer appear in show output
    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("notes:").not());
}

#[test]
fn edit_status_done_sets_completed() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Task"]).assert().success();
    gtd(&path)
        .args(["edit", "t001", "--status", "done"])
        .assert()
        .success();

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("completed:"));
}

#[test]
fn edit_date_rejects_status() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add-date", "Event", "--next", "2026-04-01"])
        .assert()
        .success();
    gtd(&path)
        .args(["edit", "d001", "--status", "next"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Cannot set status on a date"));
}

#[test]
fn edit_nonexistent_fails() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["edit", "t999", "--title", "X"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

// ── Show ─────────────────────────────────────────────────────────────────────

#[test]
fn show_displays_all_task_fields() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add",
            "Full task",
            "--status",
            "waiting",
            "--project",
            "work",
            "--due",
            "2026-04-01",
            "--notes",
            "important",
            "--waiting-on",
            "Bob",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("id: t001"))
        .stdout(predicate::str::contains("title: Full task"))
        .stdout(predicate::str::contains("status: waiting"))
        .stdout(predicate::str::contains("project: work"))
        .stdout(predicate::str::contains("due: 2026-04-01"))
        .stdout(predicate::str::contains("notes: important"))
        .stdout(predicate::str::contains("waiting_on: Bob"));
}

#[test]
fn show_displays_date_fields() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add-date",
            "Event",
            "--next",
            "2026-04-01",
            "--recurrence",
            "biweekly",
            "--notes",
            "a note",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["show", "d001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("id: d001"))
        .stdout(predicate::str::contains("title: Event"))
        .stdout(predicate::str::contains("next_occurrence: 2026-04-01"))
        .stdout(predicate::str::contains("recurrence: biweekly"))
        .stdout(predicate::str::contains("notes: a note"));
}

// ── List ─────────────────────────────────────────────────────────────────────

#[test]
fn list_excludes_done_by_default() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Active task"]).assert().success();
    gtd(&path).args(["add", "Done task"]).assert().success();
    gtd(&path).args(["done", "t002"]).assert().success();

    gtd(&path)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Active task"))
        .stdout(predicate::str::contains("Done task").not());
}

#[test]
fn list_include_done_shows_all() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Active"]).assert().success();
    gtd(&path).args(["add", "Done"]).assert().success();
    gtd(&path).args(["done", "t002"]).assert().success();

    gtd(&path)
        .args(["list", "--include-done"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Active"))
        .stdout(predicate::str::contains("Done"));
}

#[test]
fn list_filters_by_status() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Inbox task"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Next task", "--status", "next"])
        .assert()
        .success();

    gtd(&path)
        .args(["list", "--status", "next"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Next task"))
        .stdout(predicate::str::contains("Inbox task").not());
}

#[test]
fn list_filters_by_project() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Work task", "--project", "work"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Home task", "--project", "home"])
        .assert()
        .success();

    gtd(&path)
        .args(["list", "--project", "work"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Work task"))
        .stdout(predicate::str::contains("Home task").not());
}

#[test]
fn list_filters_by_due_before() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Soon", "--due", "2026-03-25"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Later", "--due", "2026-12-31"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "No due date"])
        .assert()
        .success();

    gtd(&path)
        .args(["list", "--due-before", "2026-04-01"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Soon"))
        .stdout(predicate::str::contains("Later").not())
        .stdout(predicate::str::contains("No due date").not());
}

#[test]
fn list_empty_shows_message() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No tasks found."));
}

// ── Inbox ────────────────────────────────────────────────────────────────────

#[test]
fn inbox_only_shows_inbox_items() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "In inbox"]).assert().success();
    gtd(&path)
        .args(["add", "Not inbox", "--status", "next"])
        .assert()
        .success();

    gtd(&path)
        .args(["inbox"])
        .assert()
        .success()
        .stdout(predicate::str::contains("In inbox"))
        .stdout(predicate::str::contains("Not inbox").not());
}

// ── Triage ───────────────────────────────────────────────────────────────────

#[test]
fn triage_changes_status() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Raw capture"]).assert().success();
    gtd(&path)
        .args(["triage", "t001", "--status", "next"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated t001"));

    gtd(&path)
        .args(["show", "t001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("status: next"));
}

// ── Add-date ─────────────────────────────────────────────────────────────────

#[test]
fn add_date_creates_date() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add-date", "Dentist", "--next", "2026-04-15"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added d001: Dentist (next: 2026-04-15)"));
}

#[test]
fn add_date_with_recurrence() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add-date",
            "D&D",
            "--next",
            "2026-03-24",
            "--recurrence",
            "weekly:monday",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["show", "d001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("recurrence: weekly:monday"));
}

#[test]
fn add_date_increments_ids() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add-date", "First", "--next", "2026-04-01"])
        .assert()
        .success()
        .stdout(predicate::str::contains("d001"));
    gtd(&path)
        .args(["add-date", "Second", "--next", "2026-04-02"])
        .assert()
        .success()
        .stdout(predicate::str::contains("d002"));
}

// ── Advance-date ─────────────────────────────────────────────────────────────

#[test]
fn advance_date_bumps_by_recurrence() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add-date",
            "Biweekly",
            "--next",
            "2026-03-23",
            "--recurrence",
            "biweekly",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["advance-date", "d001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("2026-03-23"))
        .stdout(predicate::str::contains("2026-04-06"));
}

#[test]
fn advance_date_non_recurring_fails() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add-date", "One-time", "--next", "2026-04-15"])
        .assert()
        .success();

    gtd(&path)
        .args(["advance-date", "d001"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no recurrence pattern"));
}

#[test]
fn advance_date_nonexistent_fails() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["advance-date", "d999"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

// ── List-dates ───────────────────────────────────────────────────────────────

#[test]
fn list_dates_filters_by_within() {
    let (_dir, path) = setup();
    let soon = (chrono::Local::now().date_naive() + chrono::Duration::days(5))
        .format("%Y-%m-%d")
        .to_string();
    let far = (chrono::Local::now().date_naive() + chrono::Duration::days(60))
        .format("%Y-%m-%d")
        .to_string();

    gtd(&path)
        .args(["add-date", "Soon event", "--next", &soon])
        .assert()
        .success();
    gtd(&path)
        .args(["add-date", "Far event", "--next", &far])
        .assert()
        .success();

    gtd(&path)
        .args(["list-dates", "--within", "14"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Soon event"))
        .stdout(predicate::str::contains("Far event").not());
}

#[test]
fn list_dates_empty_shows_message() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["list-dates", "--within", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No dates within"));
}

// ── View: heartbeat ──────────────────────────────────────────────────────────

#[test]
fn view_heartbeat_empty_returns_gtd_ok() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("GTD_OK"));
}

#[test]
fn view_heartbeat_shows_overdue() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Overdue task", "--due", "2020-01-01", "--status", "next"])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("OVERDUE: t001 Overdue task"));
}

#[test]
fn view_heartbeat_shows_due_soon() {
    let (_dir, path) = setup();
    let tomorrow = (chrono::Local::now().date_naive() + chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    gtd(&path)
        .args(["add", "Due soon", "--due", &tomorrow, "--status", "next"])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("DUE: t001 Due soon"));
}

#[test]
fn view_heartbeat_shows_upcoming_dates() {
    let (_dir, path) = setup();
    let tomorrow = (chrono::Local::now().date_naive() + chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    gtd(&path)
        .args(["add-date", "Event", "--next", &tomorrow])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("UPCOMING: d001 Event"));
}

#[test]
fn view_heartbeat_shows_inbox_count() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Item 1"]).assert().success();
    gtd(&path).args(["add", "Item 2"]).assert().success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("INBOX(2): 2 items need triage"));
}

#[test]
fn view_heartbeat_ignores_done_tasks_with_due() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Done task", "--due", "2020-01-01", "--status", "next"])
        .assert()
        .success();
    gtd(&path).args(["done", "t001"]).assert().success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("GTD_OK"));
}

#[test]
fn view_heartbeat_ignores_someday_tasks_with_due() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Someday", "--due", "2020-01-01", "--status", "someday"])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("GTD_OK"));
}

// ── View: session ────────────────────────────────────────────────────────────

#[test]
fn view_session_shows_status_groups() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Active task", "--status", "active", "--project", "work"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Next task", "--status", "next"])
        .assert()
        .success();
    gtd(&path)
        .args([
            "add",
            "Waiting task",
            "--status",
            "waiting",
            "--waiting-on",
            "Alice",
        ])
        .assert()
        .success();

    let output = gtd(&path)
        .args(["view", "--mode", "session"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("## GTD Status"));
    assert!(stdout.contains("ACTIVE:"));
    assert!(stdout.contains("Active task"));
    assert!(stdout.contains("[work]"));
    assert!(stdout.contains("NEXT:"));
    assert!(stdout.contains("Next task"));
    assert!(stdout.contains("WAITING:"));
    assert!(stdout.contains("Waiting task"));
    assert!(stdout.contains("waiting on: Alice"));
}

#[test]
fn view_session_shows_someday_count() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Maybe", "--status", "someday"])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "session"])
        .assert()
        .success()
        .stdout(predicate::str::contains("SOMEDAY(1 hidden"));
}

#[test]
fn view_session_hides_done() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Done task", "--status", "next"])
        .assert()
        .success();
    gtd(&path).args(["done", "t001"]).assert().success();

    gtd(&path)
        .args(["view", "--mode", "session"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Done task").not());
}

#[test]
fn view_session_shows_upcoming_dates() {
    let (_dir, path) = setup();
    let soon = (chrono::Local::now().date_naive() + chrono::Duration::days(5))
        .format("%Y-%m-%d")
        .to_string();
    gtd(&path)
        .args([
            "add-date",
            "Event",
            "--next",
            &soon,
            "--recurrence",
            "biweekly",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "session"])
        .assert()
        .success()
        .stdout(predicate::str::contains("UPCOMING DATES (14d):"))
        .stdout(predicate::str::contains("Event"))
        .stdout(predicate::str::contains("biweekly"));
}

// ── View: full ───────────────────────────────────────────────────────────────

#[test]
fn view_full_shows_all_statuses() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Inbox item"]).assert().success();
    gtd(&path)
        .args(["add", "Next item", "--status", "next"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Someday item", "--status", "someday"])
        .assert()
        .success();

    let output = gtd(&path)
        .args(["view", "--mode", "full"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("## GTD Full Review"));
    assert!(stdout.contains("### Inbox"));
    assert!(stdout.contains("Inbox item"));
    assert!(stdout.contains("### Next"));
    assert!(stdout.contains("Next item"));
    assert!(stdout.contains("### Someday"));
    assert!(stdout.contains("Someday item"));
}

#[test]
fn view_full_shows_recently_done() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Completed"]).assert().success();
    gtd(&path).args(["done", "t001"]).assert().success();

    gtd(&path)
        .args(["view", "--mode", "full"])
        .assert()
        .success()
        .stdout(predicate::str::contains("### Recently Done (7d)"))
        .stdout(predicate::str::contains("Completed"));
}

#[test]
fn view_full_shows_notes() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add",
            "Task with notes",
            "--status",
            "next",
            "--notes",
            "Important context",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "full"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Notes: Important context"));
}

#[test]
fn view_full_shows_all_dates() {
    let (_dir, path) = setup();
    let far = (chrono::Local::now().date_naive() + chrono::Duration::days(90))
        .format("%Y-%m-%d")
        .to_string();
    gtd(&path)
        .args([
            "add-date",
            "Far away",
            "--next",
            &far,
            "--recurrence",
            "6w",
            "--notes",
            "Date note",
        ])
        .assert()
        .success();

    gtd(&path)
        .args(["view", "--mode", "full"])
        .assert()
        .success()
        .stdout(predicate::str::contains("### All Dates"))
        .stdout(predicate::str::contains("Far away"))
        .stdout(predicate::str::contains("6w"))
        .stdout(predicate::str::contains("Notes: Date note"));
}

// ── Auto-advance on view ─────────────────────────────────────────────────────

#[test]
fn view_auto_advances_stale_dates() {
    let (_dir, path) = setup();
    // Create a recurring date far in the past
    gtd(&path)
        .args([
            "add-date",
            "Old recurring",
            "--next",
            "2020-01-01",
            "--recurrence",
            "biweekly",
        ])
        .assert()
        .success();

    // View triggers auto-advance
    gtd(&path)
        .args(["view", "--mode", "full"])
        .assert()
        .success();

    // Verify it was advanced past today
    let output = gtd(&path)
        .args(["show", "d001"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The next_occurrence should now be >= today
    let today = chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();
    assert!(
        stdout.contains("next_occurrence:"),
        "should still have next_occurrence field"
    );
    // The date in 2020 should have been advanced
    assert!(
        !stdout.contains("2020-"),
        "date should have been advanced past 2020"
    );
    // Verify it landed in the current year or later
    let year = &today[..4];
    assert!(
        stdout.contains(&format!("next_occurrence: {year}"))
            || stdout.contains(&format!(
                "next_occurrence: {}",
                year.parse::<u32>().unwrap() + 1
            )),
        "date should be in current or next year"
    );
}

// ── Data file ────────────────────────────────────────────────────────────────

#[test]
fn data_file_is_valid_json() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Task"]).assert().success();

    let content = fs::read_to_string(&path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(parsed["version"], 1);
    assert!(parsed["tasks"].is_array());
    assert!(parsed["dates"].is_array());
}

#[test]
fn data_file_preserves_all_fields() {
    let (_dir, path) = setup();
    gtd(&path)
        .args([
            "add",
            "Full task",
            "--status",
            "waiting",
            "--project",
            "work",
            "--due",
            "2026-04-01",
            "--notes",
            "a note",
            "--waiting-on",
            "Bob",
        ])
        .assert()
        .success();

    let content = fs::read_to_string(&path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    let task = &parsed["tasks"][0];
    assert_eq!(task["id"], "t001");
    assert_eq!(task["title"], "Full task");
    assert_eq!(task["status"], "waiting");
    assert_eq!(task["project"], "work");
    assert_eq!(task["due"], "2026-04-01");
    assert_eq!(task["notes"], "a note");
    assert_eq!(task["waiting_on"], "Bob");
}

// ── Edge cases ───────────────────────────────────────────────────────────────

#[test]
fn no_command_prints_help() {
    let (_dir, path) = setup();
    gtd(&path)
        .assert()
        .failure()
        .stderr(predicate::str::contains("No command provided"));
}

#[test]
fn title_with_spaces_and_special_chars() {
    let (_dir, path) = setup();
    gtd(&path)
        .args(["add", "Fix bug #123 — urgent!"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fix bug #123"));
}

#[test]
fn multiple_tasks_different_statuses_in_list() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Inbox 1"]).assert().success();
    gtd(&path)
        .args(["add", "Next 1", "--status", "next"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Active 1", "--status", "active"])
        .assert()
        .success();
    gtd(&path)
        .args(["add", "Someday 1", "--status", "someday"])
        .assert()
        .success();

    // Default list should show all non-done
    let output = gtd(&path).args(["list"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Inbox 1"));
    assert!(stdout.contains("Next 1"));
    assert!(stdout.contains("Active 1"));
    assert!(stdout.contains("Someday 1"));
}

#[test]
fn inbox_singular_item_grammar() {
    let (_dir, path) = setup();
    gtd(&path).args(["add", "Just one"]).assert().success();

    gtd(&path)
        .args(["view", "--mode", "heartbeat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 item need triage"))
        .stdout(predicate::str::contains("items").not());
}
