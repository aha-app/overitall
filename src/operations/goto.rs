use crate::command::GotoTarget;
use crate::log::LogLine;
use crate::operations::logs::get_display_logs;
use crate::process::ProcessManager;
use crate::ui::App;
use chrono::NaiveTime;

/// Navigate to a specific timestamp in the log view.
/// Returns Ok with a status message, or Err with an error message.
pub fn goto_timestamp(app: &mut App, manager: &ProcessManager, target: GotoTarget) -> Result<String, String> {
    let display_logs = get_display_logs(app, manager);

    if display_logs.is_empty() {
        return Err("No logs to navigate".to_string());
    }

    let target_idx = match target {
        GotoTarget::AbsoluteTime { hour, minute, second } => {
            find_by_absolute_time(&display_logs, hour, minute, second)
        }
        GotoTarget::RelativeTime { seconds } => {
            find_by_relative_time(app, &display_logs, seconds)
        }
    };

    match target_idx {
        Some(idx) => {
            // Create snapshot if not already frozen
            if app.navigation.snapshot.is_none() {
                let logs = manager.get_all_logs();
                let filtered = crate::ui::apply_filters(logs, &app.filters.filters);
                app.navigation.create_snapshot(filtered);
            }

            let log = &display_logs[idx];
            app.navigation.selected_line_id = Some(log.id);
            app.navigation.auto_scroll = false;
            app.navigation.freeze_display();

            let time_str = log.timestamp.format("%H:%M:%S").to_string();
            Ok(format!("Jumped to {}", time_str))
        }
        None => Err("No log found at target time".to_string()),
    }
}

/// Find the first log at or after the specified absolute time.
fn find_by_absolute_time(logs: &[LogLine], hour: u32, minute: u32, second: Option<u32>) -> Option<usize> {
    let target_time = NaiveTime::from_hms_opt(hour, minute, second.unwrap_or(0))?;

    // Find the first log whose time is >= target time
    for (idx, log) in logs.iter().enumerate() {
        let log_time = log.timestamp.time();
        if log_time >= target_time {
            return Some(idx);
        }
    }

    // If no log is at or after target time, return the last log
    if !logs.is_empty() {
        Some(logs.len() - 1)
    } else {
        None
    }
}

/// Find a log at a relative time offset from current position.
/// Negative seconds means go backwards in time.
fn find_by_relative_time(app: &App, logs: &[LogLine], seconds: i64) -> Option<usize> {
    if logs.is_empty() {
        return None;
    }

    // Determine the reference time
    let reference_time = if let Some(selected_id) = app.navigation.selected_line_id {
        // Use currently selected log's time
        logs.iter()
            .find(|log| log.id == selected_id)
            .map(|log| log.timestamp)
    } else {
        // Use the last log's time (current tail position)
        logs.last().map(|log| log.timestamp)
    };

    let reference = reference_time?;
    let target = reference + chrono::Duration::seconds(seconds);

    // Find the log closest to target time
    if seconds < 0 {
        // Going backwards: find first log >= target time
        for (idx, log) in logs.iter().enumerate() {
            if log.timestamp >= target {
                return Some(idx);
            }
        }
        // All logs are after target, return first
        Some(0)
    } else {
        // Going forward: find first log >= target time
        for (idx, log) in logs.iter().enumerate() {
            if log.timestamp >= target {
                return Some(idx);
            }
        }
        // No log at or after target, return last
        Some(logs.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::LogSource;
    use chrono::{Local, NaiveDate, NaiveDateTime};

    fn make_log(_id: u64, hour: u32, minute: u32, second: u32) -> LogLine {
        let date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let time = NaiveTime::from_hms_opt(hour, minute, second).unwrap();
        let timestamp = NaiveDateTime::new(date, time).and_local_timezone(Local).unwrap();

        LogLine::new_with_time(
            LogSource::ProcessStdout("test".to_string()),
            format!("Log line at {}:{:02}:{:02}", hour, minute, second),
            timestamp,
        )
    }

    #[test]
    fn test_find_by_absolute_time_exact_match() {
        let logs = vec![
            make_log(1, 10, 0, 0),
            make_log(2, 10, 30, 0),
            make_log(3, 11, 0, 0),
        ];

        let result = find_by_absolute_time(&logs, 10, 30, None);
        assert_eq!(result, Some(1));
    }

    #[test]
    fn test_find_by_absolute_time_no_exact_match() {
        let logs = vec![
            make_log(1, 10, 0, 0),
            make_log(2, 10, 30, 0),
            make_log(3, 11, 0, 0),
        ];

        // Should find first log at or after 10:15
        let result = find_by_absolute_time(&logs, 10, 15, None);
        assert_eq!(result, Some(1)); // 10:30 is first >= 10:15
    }

    #[test]
    fn test_find_by_absolute_time_before_all() {
        let logs = vec![
            make_log(1, 10, 0, 0),
            make_log(2, 10, 30, 0),
        ];

        let result = find_by_absolute_time(&logs, 9, 0, None);
        assert_eq!(result, Some(0)); // First log
    }

    #[test]
    fn test_find_by_absolute_time_after_all() {
        let logs = vec![
            make_log(1, 10, 0, 0),
            make_log(2, 10, 30, 0),
        ];

        let result = find_by_absolute_time(&logs, 12, 0, None);
        assert_eq!(result, Some(1)); // Last log
    }

    #[test]
    fn test_find_by_absolute_time_with_seconds() {
        let logs = vec![
            make_log(1, 10, 0, 0),
            make_log(2, 10, 0, 30),
            make_log(3, 10, 0, 45),
        ];

        let result = find_by_absolute_time(&logs, 10, 0, Some(30));
        assert_eq!(result, Some(1));
    }

    #[test]
    fn test_goto_timestamp_in_batch_view_ignores_search_pattern() {
        use chrono::TimeZone;

        let mut manager = ProcessManager::new();
        let base = Local.with_ymd_and_hms(2024, 12, 10, 12, 0, 0).unwrap();

        let mut l1 = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            "ERROR one".to_string(),
            base,
        );
        l1.arrival_time = base;

        let mut l2 = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            "info two".to_string(),
            base + chrono::Duration::seconds(1),
        );
        l2.arrival_time = base + chrono::Duration::milliseconds(20);

        let mut l3 = LogLine::new_with_time(
            LogSource::ProcessStdout("web".to_string()),
            "ERROR three".to_string(),
            base + chrono::Duration::seconds(2),
        );
        l3.arrival_time = base + chrono::Duration::milliseconds(40);

        let (id2, id3) = (l2.id, l3.id);
        manager.add_test_log(l1);
        manager.add_test_log(l2);
        manager.add_test_log(l3);

        let mut app = App::new();
        crate::operations::search::execute_search(&mut app, &manager, "ERROR").unwrap();
        crate::operations::batch::focus_batch(&mut app, &manager).unwrap();

        let res = goto_timestamp(
            &mut app,
            &manager,
            GotoTarget::AbsoluteTime {
                hour: 12,
                minute: 0,
                second: Some(1),
            },
        );
        assert!(res.is_ok());
        assert_eq!(app.navigation.selected_line_id, Some(id2));

        let rel_res = goto_timestamp(&mut app, &manager, GotoTarget::RelativeTime { seconds: 1 });
        assert!(rel_res.is_ok());
        assert_eq!(app.navigation.selected_line_id, Some(id3));
    }
}
