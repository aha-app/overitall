use crate::log::LogLine;
use crate::operations::logs::get_display_logs;
use crate::process::ProcessManager;
use crate::ui::App;

/// Find the index of a log line by its ID in the given list.
fn find_index_by_id(logs: &[LogLine], id: u64) -> Option<usize> {
    logs.iter().position(|log| log.id == id)
}

/// Select the previous line, with wrap-around support.
/// Creates a snapshot on first selection.
/// Returns the new selected ID.
pub fn select_prev_line(app: &mut App, manager: &ProcessManager) -> Option<u64> {
    let display_logs = get_display_logs(app, manager);

    if display_logs.is_empty() {
        return None;
    }

    // Create snapshot on first selection (if not already frozen/in trace mode)
    let was_none = app.navigation.selected_line_id.is_none();
    if was_none && app.navigation.snapshot.is_none() {
        // Get all logs with filters applied for the snapshot
        let logs = manager.get_all_logs();
        let filtered = crate::ui::apply_filters(logs, &app.filters.filters);
        app.navigation.create_snapshot(filtered);
    }

    let new_id = match app.navigation.selected_line_id {
        None => {
            // When tailing, Up arrow selects the last (most recent) line
            display_logs.last().map(|log| log.id)
        }
        Some(current_id) => {
            // Find current position in display list
            match find_index_by_id(&display_logs, current_id) {
                Some(0) => {
                    // At top, wrap to bottom
                    display_logs.last().map(|log| log.id)
                }
                Some(idx) => {
                    // Move to previous
                    Some(display_logs[idx - 1].id)
                }
                None => {
                    // Current ID not found in display list, select last
                    display_logs.last().map(|log| log.id)
                }
            }
        }
    };

    app.navigation.selected_line_id = new_id;
    app.navigation.auto_scroll = false;
    if was_none {
        app.navigation.freeze_display();
    }
    new_id
}

/// Select the next line, with wrap-around support.
/// Creates a snapshot on first selection.
/// Returns the new selected ID.
pub fn select_next_line(app: &mut App, manager: &ProcessManager) -> Option<u64> {
    let display_logs = get_display_logs(app, manager);

    if display_logs.is_empty() {
        return None;
    }

    // Create snapshot on first selection (if not already frozen/in trace mode)
    let was_none = app.navigation.selected_line_id.is_none();
    if was_none && app.navigation.snapshot.is_none() {
        // Get all logs with filters applied for the snapshot
        let logs = manager.get_all_logs();
        let filtered = crate::ui::apply_filters(logs, &app.filters.filters);
        app.navigation.create_snapshot(filtered);
    }

    let new_id = match app.navigation.selected_line_id {
        None => {
            // Start at first line
            display_logs.first().map(|log| log.id)
        }
        Some(current_id) => {
            // Find current position in display list
            let len = display_logs.len();
            match find_index_by_id(&display_logs, current_id) {
                Some(idx) if idx >= len - 1 => {
                    // At bottom, wrap to top
                    display_logs.first().map(|log| log.id)
                }
                Some(idx) => {
                    // Move to next
                    Some(display_logs[idx + 1].id)
                }
                None => {
                    // Current ID not found in display list, select first
                    display_logs.first().map(|log| log.id)
                }
            }
        }
    };

    app.navigation.selected_line_id = new_id;
    app.navigation.auto_scroll = false;
    if was_none {
        app.navigation.freeze_display();
    }
    new_id
}

/// Move the selection up by a page (20 lines).
/// If no line is selected, scrolls the view instead.
pub fn page_up(app: &mut App, manager: &ProcessManager) {
    const PAGE_SIZE: usize = 20;

    if app.navigation.selected_line_id.is_some() {
        let display_logs = get_display_logs(app, manager);

        if let Some(current_id) = app.navigation.selected_line_id {
            if let Some(current_idx) = find_index_by_id(&display_logs, current_id) {
                let new_idx = current_idx.saturating_sub(PAGE_SIZE);
                app.navigation.selected_line_id = Some(display_logs[new_idx].id);
                app.navigation.auto_scroll = false;
            }
        }
    } else if app.navigation.auto_scroll {
        // When in auto_scroll mode, we're viewing the bottom of the log.
        // Calculate the effective scroll position and move up from there.
        let display_logs = get_display_logs(app, manager);
        let total_logs = display_logs.len();

        // Effective position when auto-scrolling: showing the last PAGE_SIZE*2 lines
        // (we use PAGE_SIZE*2 as a reasonable approximation of visible_lines + PAGE_SIZE)
        // After pressing PageUp, we want to show one page earlier
        let effective_offset = total_logs.saturating_sub(PAGE_SIZE * 2);
        app.navigation.scroll_offset = effective_offset;
        app.navigation.auto_scroll = false;
    } else {
        app.navigation.scroll_up(PAGE_SIZE);
    }
}

/// Extend selection to previous line (Shift+Up).
/// Creates a snapshot on first selection.
/// Returns the new selection end ID.
pub fn extend_selection_prev(app: &mut App, manager: &ProcessManager) -> Option<u64> {
    let display_logs = get_display_logs(app, manager);

    if display_logs.is_empty() {
        return None;
    }

    // Create snapshot on first selection (if not already frozen/in trace mode)
    let was_none = app.navigation.selected_line_id.is_none();
    if was_none && app.navigation.snapshot.is_none() {
        let logs = manager.get_all_logs();
        let filtered = crate::ui::apply_filters(logs, &app.filters.filters);
        app.navigation.create_snapshot(filtered);
    }

    // Start multi-select if not already started
    app.navigation.start_multi_select();

    // Find current position: use selection_end if set, otherwise selected_line_id
    let current_id = app.navigation.selection_end.or(app.navigation.selected_line_id);

    let new_id = match current_id {
        None => {
            // No current selection, start at last line
            display_logs.last().map(|log| log.id)
        }
        Some(id) => {
            match find_index_by_id(&display_logs, id) {
                Some(0) => {
                    // At top, stay at top (no wrap for extend selection)
                    Some(display_logs[0].id)
                }
                Some(idx) => {
                    Some(display_logs[idx - 1].id)
                }
                None => {
                    display_logs.last().map(|log| log.id)
                }
            }
        }
    };

    if let Some(id) = new_id {
        app.navigation.set_selection_end(id);
    }
    app.navigation.auto_scroll = false;
    if was_none {
        app.navigation.freeze_display();
    }
    new_id
}

/// Extend selection to next line (Shift+Down).
/// Creates a snapshot on first selection.
/// Returns the new selection end ID.
pub fn extend_selection_next(app: &mut App, manager: &ProcessManager) -> Option<u64> {
    let display_logs = get_display_logs(app, manager);

    if display_logs.is_empty() {
        return None;
    }

    // Create snapshot on first selection (if not already frozen/in trace mode)
    let was_none = app.navigation.selected_line_id.is_none();
    if was_none && app.navigation.snapshot.is_none() {
        let logs = manager.get_all_logs();
        let filtered = crate::ui::apply_filters(logs, &app.filters.filters);
        app.navigation.create_snapshot(filtered);
    }

    // Start multi-select if not already started
    app.navigation.start_multi_select();

    // Find current position: use selection_end if set, otherwise selected_line_id
    let current_id = app.navigation.selection_end.or(app.navigation.selected_line_id);

    let new_id = match current_id {
        None => {
            // No current selection, start at first line
            display_logs.first().map(|log| log.id)
        }
        Some(id) => {
            let len = display_logs.len();
            match find_index_by_id(&display_logs, id) {
                Some(idx) if idx >= len - 1 => {
                    // At bottom, stay at bottom (no wrap for extend selection)
                    Some(display_logs[len - 1].id)
                }
                Some(idx) => {
                    Some(display_logs[idx + 1].id)
                }
                None => {
                    display_logs.first().map(|log| log.id)
                }
            }
        }
    };

    if let Some(id) = new_id {
        app.navigation.set_selection_end(id);
    }
    app.navigation.auto_scroll = false;
    if was_none {
        app.navigation.freeze_display();
    }
    new_id
}

/// Get all log line IDs that are currently selected (single or multi-select).
pub fn get_selected_log_ids(app: &App, display_logs: &[LogLine]) -> Vec<u64> {
    if app.navigation.has_multi_select() {
        display_logs
            .iter()
            .filter(|log| app.navigation.is_in_selection(log.id, display_logs))
            .map(|log| log.id)
            .collect()
    } else if let Some(id) = app.navigation.selected_line_id {
        vec![id]
    } else {
        vec![]
    }
}

/// Move the selection down by a page (20 lines).
/// If no line is selected, scrolls the view instead.
pub fn page_down(app: &mut App, manager: &ProcessManager) {
    const PAGE_SIZE: usize = 20;

    if app.navigation.selected_line_id.is_some() {
        let display_logs = get_display_logs(app, manager);
        let total_logs = display_logs.len();

        if let Some(current_id) = app.navigation.selected_line_id {
            if let Some(current_idx) = find_index_by_id(&display_logs, current_id) {
                let new_idx = (current_idx + PAGE_SIZE).min(total_logs.saturating_sub(1));
                app.navigation.selected_line_id = Some(display_logs[new_idx].id);
                app.navigation.auto_scroll = false;
            }
        }
    } else {
        let total_logs = manager.get_all_logs().len();
        let max_offset = total_logs.saturating_sub(1);
        app.navigation.scroll_down(PAGE_SIZE, max_offset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::LogSource;

    fn create_manager_with_logs(count: usize) -> (ProcessManager, Vec<u64>) {
        let mut manager = ProcessManager::new();
        let mut ids = Vec::new();
        for i in 0..count {
            let log = LogLine::new(
                LogSource::ProcessStdout("test".to_string()),
                format!("Log line {}", i),
            );
            ids.push(log.id);
            manager.add_test_log(log);
        }
        (manager, ids)
    }

    #[test]
    fn test_extend_selection_prev_starts_multi_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Select the middle line first
        app.navigation.selected_line_id = Some(ids[2]);

        let result = extend_selection_prev(&mut app, &manager);

        // Should move to the line before (index 1)
        assert_eq!(result, Some(ids[1]));
        // Multi-select should be active
        assert!(app.navigation.has_multi_select());
        // Anchor should be set to original position
        assert_eq!(app.navigation.selection_anchor, Some(ids[2]));
        // End should be at new position
        assert_eq!(app.navigation.selection_end, Some(ids[1]));
    }

    #[test]
    fn test_extend_selection_prev_continues_multi_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Set up existing multi-select
        app.navigation.selected_line_id = Some(ids[3]);
        app.navigation.selection_anchor = Some(ids[3]);
        app.navigation.selection_end = Some(ids[2]);

        let result = extend_selection_prev(&mut app, &manager);

        // Should move from selection_end (index 2) to index 1
        assert_eq!(result, Some(ids[1]));
        // Anchor should remain unchanged
        assert_eq!(app.navigation.selection_anchor, Some(ids[3]));
        // End should be updated
        assert_eq!(app.navigation.selection_end, Some(ids[1]));
    }

    #[test]
    fn test_extend_selection_prev_at_top_stays() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Start at the first line
        app.navigation.selected_line_id = Some(ids[0]);

        let result = extend_selection_prev(&mut app, &manager);

        // Should stay at first line (no wrap for extend)
        assert_eq!(result, Some(ids[0]));
        assert_eq!(app.navigation.selection_end, Some(ids[0]));
    }

    #[test]
    fn test_extend_selection_next_starts_multi_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Select the middle line first
        app.navigation.selected_line_id = Some(ids[2]);

        let result = extend_selection_next(&mut app, &manager);

        // Should move to the line after (index 3)
        assert_eq!(result, Some(ids[3]));
        // Multi-select should be active
        assert!(app.navigation.has_multi_select());
        // Anchor should be set to original position
        assert_eq!(app.navigation.selection_anchor, Some(ids[2]));
        // End should be at new position
        assert_eq!(app.navigation.selection_end, Some(ids[3]));
    }

    #[test]
    fn test_extend_selection_next_continues_multi_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Set up existing multi-select
        app.navigation.selected_line_id = Some(ids[1]);
        app.navigation.selection_anchor = Some(ids[1]);
        app.navigation.selection_end = Some(ids[2]);

        let result = extend_selection_next(&mut app, &manager);

        // Should move from selection_end (index 2) to index 3
        assert_eq!(result, Some(ids[3]));
        // Anchor should remain unchanged
        assert_eq!(app.navigation.selection_anchor, Some(ids[1]));
        // End should be updated
        assert_eq!(app.navigation.selection_end, Some(ids[3]));
    }

    #[test]
    fn test_extend_selection_next_at_bottom_stays() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // Start at the last line
        app.navigation.selected_line_id = Some(ids[4]);

        let result = extend_selection_next(&mut app, &manager);

        // Should stay at last line (no wrap for extend)
        assert_eq!(result, Some(ids[4]));
        assert_eq!(app.navigation.selection_end, Some(ids[4]));
    }

    #[test]
    fn test_extend_selection_with_no_prior_selection() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        // No selection at all
        assert!(app.navigation.selected_line_id.is_none());

        let result = extend_selection_prev(&mut app, &manager);

        // Should select the last line
        assert_eq!(result, Some(ids[4]));
        // Display should be frozen
        assert!(app.navigation.frozen);
    }

    #[test]
    fn test_extend_selection_next_with_no_prior_selection() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();

        assert!(app.navigation.selected_line_id.is_none());

        let result = extend_selection_next(&mut app, &manager);

        // Should select the first line
        assert_eq!(result, Some(ids[0]));
        assert!(app.navigation.frozen);
    }

    #[test]
    fn test_get_selected_log_ids_single_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();
        app.navigation.selected_line_id = Some(ids[2]);

        let logs = manager.get_all_logs();
        let display_logs: Vec<LogLine> = logs.iter().map(|l| (*l).clone()).collect();

        let selected = get_selected_log_ids(&app, &display_logs);

        assert_eq!(selected, vec![ids[2]]);
    }

    #[test]
    fn test_get_selected_log_ids_multi_select() {
        let (manager, ids) = create_manager_with_logs(5);
        let mut app = App::new();
        // Multi-select from index 1 to 3
        app.navigation.selection_anchor = Some(ids[1]);
        app.navigation.selection_end = Some(ids[3]);

        let logs = manager.get_all_logs();
        let display_logs: Vec<LogLine> = logs.iter().map(|l| (*l).clone()).collect();

        let selected = get_selected_log_ids(&app, &display_logs);

        assert_eq!(selected, vec![ids[1], ids[2], ids[3]]);
    }

    fn make_timed_log(msg: &str, arrival_offset_ms: i64) -> LogLine {
        use chrono::{Local, TimeZone};
        let base = Local.with_ymd_and_hms(2024, 12, 10, 12, 0, 0).unwrap();
        let mut log = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            msg.to_string(),
            base,
        );
        log.arrival_time = base + chrono::Duration::milliseconds(arrival_offset_ms);
        log
    }

    #[test]
    fn test_navigation_in_batch_view_ignores_search_pattern() {
        let mut manager = ProcessManager::new();
        let l1 = make_timed_log("ERROR one", 0);
        let l2 = make_timed_log("info two", 20);
        let l3 = make_timed_log("ERROR three", 40);
        let (id1, id2, id3) = (l1.id, l2.id, l3.id);
        manager.add_test_log(l1);
        manager.add_test_log(l2);
        manager.add_test_log(l3);

        let mut app = App::new();
        crate::operations::search::execute_search(&mut app, &manager, "ERROR").unwrap();
        assert_eq!(select_prev_line(&mut app, &manager), Some(id1));

        crate::operations::batch::focus_batch(&mut app, &manager).unwrap();

        assert_eq!(select_next_line(&mut app, &manager), Some(id2));
        assert_eq!(select_next_line(&mut app, &manager), Some(id3));
        assert_eq!(select_next_line(&mut app, &manager), Some(id1));
        assert_eq!(select_prev_line(&mut app, &manager), Some(id3));
        assert_eq!(select_prev_line(&mut app, &manager), Some(id2));
        assert_eq!(select_prev_line(&mut app, &manager), Some(id1));
    }

    #[test]
    fn test_navigation_in_batch_view_multi_batch_stays_in_focused_batch() {
        let mut manager = ProcessManager::new();
        let b1_a = make_timed_log("info a", 0);
        let b1_b = make_timed_log("info b", 20);
        let b2_1 = make_timed_log("ERROR one", 10_000);
        let b2_2 = make_timed_log("info two", 10_020);
        let b2_3 = make_timed_log("ERROR three", 10_040);
        let b3_1 = make_timed_log("ERROR four", 20_000);
        let (id_b2_1, id_b2_2, id_b2_3, id_b3_1) = (b2_1.id, b2_2.id, b2_3.id, b3_1.id);
        for log in [b1_a, b1_b, b2_1, b2_2, b2_3, b3_1] {
            manager.add_test_log(log);
        }

        let mut app = App::new();
        crate::operations::search::execute_search(&mut app, &manager, "ERROR").unwrap();
        assert_eq!(app.navigation.selected_line_id, Some(id_b3_1));

        // Move up from "ERROR four" -> "ERROR three" -> "ERROR one"
        assert_eq!(select_prev_line(&mut app, &manager), Some(id_b2_3));
        assert_eq!(select_prev_line(&mut app, &manager), Some(id_b2_1));

        crate::operations::batch::focus_batch(&mut app, &manager).unwrap();
        assert_eq!(app.batch.current_batch, Some(1));

        // Cycles strictly within Batch 2 and never leaves to Batch 3
        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_2));
        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_3));
        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_1));
    }

    #[test]
    fn test_navigation_in_batch_view_out_of_bounds_batch_clamps_to_last() {
        let mut manager = ProcessManager::new();
        let b1 = make_timed_log("first batch", 0);
        let b2_1 = make_timed_log("second batch 1", 10_000);
        let b2_2 = make_timed_log("second batch 2", 10_020);
        let (id_b2_1, id_b2_2) = (b2_1.id, b2_2.id);
        for log in [b1, b2_1, b2_2] {
            manager.add_test_log(log);
        }

        let mut app = App::new();
        app.batch.batch_view_mode = true;
        app.batch.current_batch = Some(99);

        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_1));
        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_2));
        assert_eq!(select_next_line(&mut app, &manager), Some(id_b2_1));
    }
}
