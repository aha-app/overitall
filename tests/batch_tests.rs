mod common;

use chrono::{Local, TimeZone};
use common::*;
use insta::assert_snapshot;
use overitall::log::{LogLine, LogSource};

#[test]
fn test_snapshot_batch_view_mode() {
    let mut app = create_test_app();
    let manager = create_manager_with_batched_logs();

    // Enable batch view mode and select first batch
    app.batch.toggle_batch_view();

    let output = render_app_to_string(&mut app, &manager, 120, 40);
    assert_snapshot!(output);
}

#[test]
fn test_snapshot_batch_separators_visible() {
    let mut app = create_test_app();
    let manager = create_manager_with_batched_logs();

    // Normal mode should show batch separators
    let output = render_app_to_string(&mut app, &manager, 120, 40);
    assert_snapshot!(output);
}

#[test]
fn test_snapshot_batch_navigation_second_batch() {
    let mut app = create_test_app();
    let manager = create_manager_with_batched_logs();

    // Enable batch view and navigate to second batch
    app.batch.toggle_batch_view();
    app.batch.next_batch();
    app.navigation.scroll_offset = 0;
    app.navigation.auto_scroll = false;

    let output = render_app_to_string(&mut app, &manager, 120, 40);
    assert_snapshot!(output);
}

#[test]
fn test_snapshot_single_batch_no_separators() {
    let mut manager = overitall::process::ProcessManager::new();
    manager.add_process("web".to_string(), "ruby web.rb".to_string(), None, None, None, None);

    // Add logs all in one batch (within 100ms)
    let batch_time = Local.with_ymd_and_hms(2024, 12, 10, 12, 0, 0).unwrap();
    for i in 0..3 {
        let mut log = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            format!("Log message {}", i + 1),
            batch_time,
        );
        log.arrival_time = batch_time + chrono::Duration::milliseconds(i * 30);
        manager.add_test_log(log);
    }

    let mut app = create_test_app();
    let output = render_app_to_string(&mut app, &manager, 120, 40);
    assert_snapshot!(output);
}

#[test]
fn test_batch_view_after_search_navigation_and_expanded_view() {
    let mut manager = overitall::process::ProcessManager::new();
    manager.add_process("web".to_string(), "ruby web.rb".to_string(), None, None, None, None);

    let base_time = Local.with_ymd_and_hms(2024, 12, 10, 12, 0, 0).unwrap();
    let make_log = |msg: &str, ts_offset_s: i64, arrival_offset_ms: i64| {
        let mut log = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            msg.to_string(),
            base_time + chrono::Duration::seconds(ts_offset_s),
        );
        log.arrival_time = base_time + chrono::Duration::milliseconds(arrival_offset_ms);
        log
    };

    // Batch 1 (t=0s)
    let b1_a = make_log("info a", 0, 0);
    let b1_b = make_log("info b", 0, 20);
    // Batch 2 (t=10s)
    let b2_1 = make_log("ERROR one", 10, 10_000);
    let b2_2 = make_log("info two", 11, 10_020);
    let b2_3 = make_log("ERROR three", 12, 10_040);
    // Batch 3 (t=20s)
    let b3_1 = make_log("ERROR four", 20, 20_000);

    let (id_b2_1, id_b2_2, id_b2_3) = (b2_1.id, b2_2.id, b2_3.id);
    for log in [b1_a, b1_b, b2_1, b2_2, b2_3, b3_1] {
        manager.add_test_log(log);
    }

    let mut app = create_test_app();
    overitall::operations::search::execute_search(&mut app, &manager, "ERROR").unwrap();
    // Move selection from "ERROR four" -> "ERROR three" -> "ERROR one"
    overitall::operations::navigation::select_prev_line(&mut app, &manager);
    assert_eq!(
        overitall::operations::navigation::select_prev_line(&mut app, &manager),
        Some(id_b2_1)
    );

    overitall::operations::batch::focus_batch(&mut app, &manager).unwrap();
    assert_eq!(app.batch.current_batch, Some(1));

    let screen = render_app_to_string(&mut app, &manager, 120, 40);
    assert!(screen.contains("ERROR one"));
    assert!(screen.contains("info two"));
    assert!(screen.contains("ERROR three"));
    assert!(!screen.contains("ERROR four"));

    // Arrow navigation stays within Batch 2
    assert_eq!(
        overitall::operations::navigation::select_next_line(&mut app, &manager),
        Some(id_b2_2)
    );
    assert_eq!(
        overitall::operations::navigation::select_next_line(&mut app, &manager),
        Some(id_b2_3)
    );
    assert_eq!(
        overitall::operations::navigation::select_next_line(&mut app, &manager),
        Some(id_b2_1)
    );

    // Expanded line overlay reports full batch line count and real batch number
    app.display.expanded_line_view = true;
    let overlay_output = render_app_to_string(&mut app, &manager, 120, 40);
    assert!(overlay_output.contains("Line: 1 of 3"));
    assert!(overlay_output.contains("Batch: 2"));

    // Split panel renders non-matching "info two" line cleanly
    assert_eq!(
        overitall::operations::navigation::select_next_line(&mut app, &manager),
        Some(id_b2_2)
    );
    let panel_output = render_app_to_string(&mut app, &manager, 180, 40);
    assert!(panel_output.contains("info two"));
    assert!(panel_output.contains("Line: 2 of 3"));
    assert!(panel_output.contains("Batch: 2"));
    assert!(!panel_output.contains("Select a line to view details"));
}
