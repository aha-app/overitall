use chrono::{DateTime, Local};

use crate::log::LogLine;
use crate::process::ProcessManager;
use crate::ui::{self, App, Filter, FilterType};

/// Holds filtered logs and their detected batches.
/// This struct consolidates the common pattern of:
/// 1. Getting all logs from the process manager
/// 2. Applying filters
/// 3. Detecting batches
pub struct FilteredLogs {
    pub logs: Vec<LogLine>,
    pub batches: Vec<(usize, usize)>,
}

impl FilteredLogs {
    /// Create a new FilteredLogs from a ProcessManager, applying filters and detecting batches.
    pub fn from_manager(manager: &ProcessManager, filters: &[Filter], batch_window_ms: i64) -> Self {
        let logs = manager.get_all_logs();
        let filtered = ui::apply_filters(logs, filters);
        let refs: Vec<&LogLine> = filtered.iter().collect();
        let batches = ui::detect_batches_from_logs(&refs, batch_window_ms);
        Self { logs: filtered, batches }
    }

    /// Calculate the visible count based on batch view mode.
    /// Returns the number of logs visible in the current view.
    #[allow(dead_code)]
    pub fn visible_count(&self, app: &App) -> usize {
        if app.batch.batch_view_mode {
            if let Some(batch_idx) = app.batch.current_batch {
                if !self.batches.is_empty() && batch_idx < self.batches.len() {
                    let (start, end) = self.batches[batch_idx];
                    return end - start + 1;
                }
            }
        }
        self.logs.len()
    }
}

/// Display logs alongside batch metadata for the current view state.
pub struct DisplayLogsView<'a> {
    pub logs: Vec<&'a LogLine>,
    pub batches: Vec<(usize, usize)>,
    pub current_batch: Option<usize>,
    pub display_start_in_filtered: usize,
}

/// Source candidate logs from the active snapshot or the live buffer (respecting freeze timestamp).
pub fn source_logs<'a>(
    snapshot: Option<&'a [LogLine]>,
    frozen: bool,
    frozen_at: Option<DateTime<Local>>,
    manager: &'a ProcessManager,
) -> Vec<&'a LogLine> {
    if let Some(snapshot) = snapshot {
        snapshot.iter().collect()
    } else {
        let mut logs = manager.get_all_logs();
        if frozen {
            if let Some(frozen_at) = frozen_at {
                logs.retain(|log| log.timestamp <= frozen_at);
            }
        }
        logs
    }
}

/// Return the search pattern applied to the log list, skipping search in batch view mode.
pub fn active_search_pattern(app: &App) -> &str {
    if app.batch.batch_view_mode {
        ""
    } else if app.input.search_mode && !app.input.input.is_empty() {
        &app.input.input
    } else if !app.input.search_pattern.is_empty() {
        &app.input.search_pattern
    } else {
        ""
    }
}

/// Validate and clamp `current_batch` when batch view mode is enabled.
pub fn validate_current_batch(
    batch_view_mode: bool,
    current_batch: Option<usize>,
    batch_count: usize,
) -> Option<usize> {
    if !batch_view_mode || batch_count == 0 {
        return None;
    }

    match current_batch {
        Some(idx) if idx < batch_count => Some(idx),
        Some(_) => Some(batch_count - 1),
        None => Some(0),
    }
}

/// Apply persistent filters, active search, process visibility, and trace filter to `logs_vec`.
pub fn filter_logs_for_app<'a>(logs_vec: Vec<&'a LogLine>, app: &App) -> Vec<&'a LogLine> {
    let mut filtered_logs: Vec<&LogLine> = if app.filters.filters.is_empty() {
        logs_vec
    } else {
        let include_filters: Vec<_> = app
            .filters
            .filters
            .iter()
            .filter(|f| matches!(f.filter_type, FilterType::Include))
            .collect();

        logs_vec
            .into_iter()
            .filter(|log| {
                let line_lower = log.line_lowercase();

                for filter in &app.filters.filters {
                    if matches!(filter.filter_type, FilterType::Exclude)
                        && filter.matches_lowercase(line_lower)
                    {
                        return false;
                    }
                }

                if include_filters.is_empty() {
                    return true;
                }

                include_filters
                    .iter()
                    .any(|filter| filter.matches_lowercase(line_lower))
            })
            .collect()
    };

    let search_pattern = active_search_pattern(app);
    if !search_pattern.is_empty() {
        let pattern_lower = search_pattern.to_lowercase();
        filtered_logs.retain(|log| log.line_lowercase().contains(&pattern_lower));
    }

    filtered_logs.retain(|log| !app.filters.hidden_processes.contains(log.source.process_name()));

    if app.trace.trace_filter_mode {
        if let (Some(trace_id), Some(start), Some(end)) = (
            &app.trace.active_trace_id,
            app.trace.trace_time_start,
            app.trace.trace_time_end,
        ) {
            let expanded_start = start - app.trace.trace_expand_before;
            let expanded_end = end + app.trace.trace_expand_after;
            let has_expansion = app.trace.trace_expand_before.num_seconds() > 0
                || app.trace.trace_expand_after.num_seconds() > 0;

            filtered_logs.retain(|log| {
                let contains_trace = log.line.contains(trace_id.as_str());
                let in_time_window =
                    log.arrival_time >= expanded_start && log.arrival_time <= expanded_end;
                contains_trace || (in_time_window && has_expansion)
            });
        }
    }

    filtered_logs
}

/// Build the filtered display logs and batch slice matching `draw_log_viewer`.
pub fn get_display_logs_view<'a>(app: &'a App, manager: &'a ProcessManager) -> DisplayLogsView<'a> {
    let logs_vec = source_logs(
        app.navigation.snapshot.as_deref(),
        app.navigation.frozen,
        app.navigation.frozen_at,
        manager,
    );

    let filtered_logs = filter_logs_for_app(logs_vec, app);
    let batches = ui::detect_batches_from_logs(&filtered_logs, app.batch.batch_window_ms);
    let current_batch =
        validate_current_batch(app.batch.batch_view_mode, app.batch.current_batch, batches.len());

    let (logs, display_start_in_filtered) = if let Some(batch_idx) = current_batch {
        let (start, end) = batches[batch_idx];
        (filtered_logs[start..=end].to_vec(), start)
    } else {
        (filtered_logs, 0)
    };

    DisplayLogsView {
        logs,
        batches,
        current_batch,
        display_start_in_filtered,
    }
}

/// Get owned copies of the currently displayed logs.
pub fn get_display_logs(app: &App, manager: &ProcessManager) -> Vec<LogLine> {
    get_display_logs_view(app, manager)
        .logs
        .into_iter()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_current_batch() {
        assert_eq!(validate_current_batch(false, Some(0), 3), None);
        assert_eq!(validate_current_batch(true, Some(0), 0), None);
        assert_eq!(validate_current_batch(true, None, 3), Some(0));
        assert_eq!(validate_current_batch(true, Some(1), 3), Some(1));
        assert_eq!(validate_current_batch(true, Some(5), 3), Some(2));
    }

    #[test]
    fn test_active_search_pattern() {
        let mut app = App::new();
        assert_eq!(active_search_pattern(&app), "");

        app.input.search_pattern = "saved".to_string();
        assert_eq!(active_search_pattern(&app), "saved");

        app.input.search_mode = true;
        app.input.input = "live".to_string();
        assert_eq!(active_search_pattern(&app), "live");

        // Batch view suspends both live and saved search patterns
        app.batch.batch_view_mode = true;
        assert_eq!(active_search_pattern(&app), "");

        app.input.search_mode = false;
        assert_eq!(active_search_pattern(&app), "");
    }
}
