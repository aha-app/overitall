use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use crate::log::LogLine;
use crate::operations::logs::get_display_logs_view;
use crate::process::ProcessManager;
use crate::ui::app::App;
use crate::ui::utils::{centered_rect, parse_ansi_to_spans};

/// Context for rendering the expanded line view (shared between overlay and panel)
struct ExpandedLineContext<'a> {
    log: &'a LogLine,
    selected_idx: usize,
    total_logs: usize,
    batch_num: Option<usize>,
}

/// Get the selected log with context for rendering
fn get_selected_log_context<'a>(
    manager: &'a ProcessManager,
    app: &'a App,
) -> Option<ExpandedLineContext<'a>> {
    let selected_line_id = app.navigation.selected_line_id?;

    let view = get_display_logs_view(app, manager);

    // Find the selected log by ID
    let (selected_idx, selected_log) = view
        .logs
        .iter()
        .enumerate()
        .find(|(_, log)| log.id == selected_line_id)?;

    let batch_num = view.current_batch.map(|idx| idx + 1).or_else(|| {
        if !view.batches.is_empty() {
            let filtered_idx = view.display_start_in_filtered + selected_idx;
            view.batches
                .iter()
                .enumerate()
                .find(|(_, (start, end))| filtered_idx >= *start && filtered_idx <= *end)
                .map(|(batch_idx, _)| batch_idx + 1)
        } else {
            None
        }
    });

    Some(ExpandedLineContext {
        log: selected_log,
        selected_idx,
        total_logs: view.logs.len(),
        batch_num,
    })
}

/// Build the content lines for the expanded line view
fn build_expanded_line_content(ctx: &ExpandedLineContext, for_panel: bool) -> Vec<Line<'static>> {
    let mut content = vec![
        Line::from(vec![Span::styled(
            if for_panel {
                "Line Details"
            } else {
                "Expanded Log Line"
            },
            Style::default().add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
    ];

    content.push(Line::from(vec![
        Span::styled("Timestamp: ", Style::default().add_modifier(Modifier::BOLD)),
        Span::styled(
            ctx.log.timestamp.format("%Y-%m-%d %H:%M:%S").to_string(),
            Style::default().fg(Color::Cyan),
        ),
    ]));

    content.push(Line::from(vec![
        Span::styled("Process: ", Style::default().add_modifier(Modifier::BOLD)),
        Span::styled(
            ctx.log.source.process_name().to_string(),
            Style::default().fg(Color::Yellow),
        ),
    ]));

    if let Some(batch_num) = ctx.batch_num {
        content.push(Line::from(vec![
            Span::styled("Batch: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(format!("{}", batch_num), Style::default().fg(Color::Green)),
        ]));
    }

    content.push(Line::from(vec![
        Span::styled("Line: ", Style::default().add_modifier(Modifier::BOLD)),
        Span::styled(
            format!("{} of {}", ctx.selected_idx + 1, ctx.total_logs),
            Style::default().fg(Color::Magenta),
        ),
    ]));

    content.push(Line::from(""));
    content.push(Line::from(vec![Span::styled(
        "Message:",
        Style::default().add_modifier(Modifier::BOLD),
    )]));
    content.push(Line::from(""));

    let parsed_spans = parse_ansi_to_spans(&ctx.log.line);
    let spans: Vec<Span> = parsed_spans
        .into_iter()
        .map(|(text, style)| Span::styled(text, style))
        .collect();
    content.push(Line::from(spans));

    content.push(Line::from(""));

    if for_panel {
        content.push(Line::from(vec![
            Span::styled("ESC", Style::default().fg(Color::Yellow)),
            Span::styled(" close | ", Style::default()),
            Span::styled("c", Style::default().fg(Color::Yellow)),
            Span::styled(" copy", Style::default()),
        ]));
    } else {
        content.push(Line::from(vec![
            Span::styled("Press ", Style::default()),
            Span::styled("ESC", Style::default().fg(Color::Yellow)),
            Span::styled(" to close | ", Style::default()),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::styled(" to show context | ", Style::default()),
            Span::styled("c", Style::default().fg(Color::Yellow)),
            Span::styled(" to copy", Style::default()),
        ]));
    }

    content
}

/// Draw the expanded line view as a side panel (for wide split-screen mode)
pub fn draw_expanded_line_panel(f: &mut Frame, area: Rect, manager: &ProcessManager, app: &App) {
    let ctx = match get_selected_log_context(manager, app) {
        Some(ctx) => ctx,
        None => {
            // No line selected or not found, draw empty panel
            let block = Block::default()
                .title(" Line Details ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray));
            let paragraph = Paragraph::new(vec![
                Line::from(""),
                Line::from(vec![Span::styled(
                    "Select a line to view details",
                    Style::default().fg(Color::DarkGray),
                )]),
            ])
            .block(block);
            f.render_widget(paragraph, area);
            return;
        }
    };

    let content = build_expanded_line_content(&ctx, true);

    let block = Block::default()
        .title(" Line Details ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(paragraph, area);
}

/// Draw the expanded line view overlay
pub fn draw_expanded_line_overlay(f: &mut Frame, manager: &ProcessManager, app: &App) {
    let ctx = match get_selected_log_context(manager, app) {
        Some(ctx) => ctx,
        None => return,
    };

    let content = build_expanded_line_content(&ctx, false);

    let block = Block::default()
        .title(" Expanded Line View ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    let area = centered_rect(80, 60, f.area());

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
}
