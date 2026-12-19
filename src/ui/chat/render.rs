//! Chat tab rendering: header with the running indicator, the scrolling
//! transcript, and the input. The draft stays single-line; only its
//! presentation soft-wraps, over at most three rows. Disabled (unsaved
//! song) shows the save-first banner and an inert input; enabled is
//! decided solely by the bound saved filename.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::RunnerAvailability;
use super::input_view;
use super::is_enabled;
use super::skill::skill_missing_message;
use super::state::{ChatFocus, LineKind, RunState};
use crate::ui::App;
use crate::ui::mouse::{ListId, MouseAction};

/// The banner shown while the active song has no saved file.
const DISABLED_BANNER: &str = "Chat is disabled: save the song first.";

/// The header session box's label; the draft text follows it.
const SESSION_ID_PREFIX: &str = "Session id: ";

/// Draw the Chat page into the content area.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let enabled = is_enabled(app);

    let mut header = Line::from(Span::styled(
        "Chat",
        Style::default().add_modifier(Modifier::BOLD),
    ));
    if matches!(app.chat.run, RunState::Running { .. }) {
        header.spans.push(Span::raw(format!(
            "  running {}s - Esc to stop",
            app.chat.run.elapsed_secs()
        )));
    } else if enabled {
        header.spans.push(Span::styled(
            "  Tab focus - Enter sends - Ctrl+R session - Ctrl+Shift+X clears",
            Style::default().add_modifier(Modifier::DIM),
        ));
    }
    match &app.chat.availability {
        RunnerAvailability::Available { version, outdated } => {
            let suffix = if *outdated {
                format!("  omp {version} (older than 19.4.1 - update recommended)")
            } else {
                format!("  omp {version}")
            };
            header.spans.push(Span::styled(
                suffix,
                Style::default().add_modifier(Modifier::DIM),
            ));
        }
        RunnerAvailability::Probing => {
            header.spans.push(Span::styled(
                "  omp: checking...",
                Style::default().add_modifier(Modifier::DIM),
            ));
        }
        RunnerAvailability::Unknown | RunnerAvailability::Unavailable { .. } => {}
    }
    let mut header_lines = vec![header];
    // The session id line sits directly beneath the title, above any
    // warning lines, showing the box draft (never the committed id
    // directly). The enabled box renders normal when focused and dim
    // when unfocused; disabled and unsaved boxes stay dim.
    let session_focused = app.chat.focus == ChatFocus::SessionId;
    // One active predicate for the box's normal styling and cursor:
    // focused and editable (saved, enabled, and no run in flight).
    let session_box_active = session_focused && super::session_box::session_editable(app);
    let mut session_line = format!("{SESSION_ID_PREFIX}{}", app.chat.session_id_input.value());
    if app.chat.session.disabled {
        session_line.push_str("  (disabled — no session)");
    }
    let session_style = if session_box_active {
        Style::default()
    } else {
        Style::default().add_modifier(Modifier::DIM)
    };
    header_lines.push(Line::from(Span::styled(session_line, session_style)));
    if let RunnerAvailability::Unavailable { message } = &app.chat.availability {
        header_lines.push(Line::from(Span::styled(
            format!("! {message}"),
            Style::default()
                .fg(ratatui::style::Color::Red)
                .add_modifier(Modifier::BOLD),
        )));
    }
    if enabled && app.chat.skill_missing {
        header_lines.push(Line::from(Span::styled(
            format!("! {}", skill_missing_message()),
            Style::default()
                .fg(ratatui::style::Color::Red)
                .add_modifier(Modifier::BOLD),
        )));
    }
    let header_height = header_lines.len() as u16;
    // The draft's wrapped height decides the input chunk before the
    // split, so the transcript above it gives up exactly those rows.
    let input_view = input_view::layout(
        &app.chat.input.value(),
        app.chat.input.cursor(),
        usize::from(area.width),
    );
    let input_height = input_view.lines.len() as u16;
    let chunks = Layout::vertical([
        Constraint::Length(header_height),
        Constraint::Min(0),
        Constraint::Length(input_height),
    ])
    .split(area);
    frame.render_widget(Paragraph::new(header_lines), chunks[0]);
    if chunks[0].height > 1 {
        let session_rect = Rect {
            x: chunks[0].x,
            y: chunks[0].y + 1,
            width: chunks[0].width,
            height: 1,
        };
        app.mouse
            .push(session_rect, MouseAction::ChatFocusSessionId);
    }

    // Committed entries plus the in-flight live items, which the tail
    // follows while the run streams.
    let mut items: Vec<(LineKind, String)> = app
        .chat
        .entries
        .iter()
        .map(|entry| (entry.kind, entry.text.clone()))
        .collect();
    if app.chat.run.is_running() {
        if !app.chat.live_thinking.is_empty() {
            items.push((LineKind::Thinking, app.chat.live_thinking.clone()));
        }
        if !app.chat.live_text.is_empty() {
            items.push((LineKind::Assistant, app.chat.live_text.clone()));
        }
    }

    let width = usize::from(chunks[1].width.max(1));
    let mut lines: Vec<Line> = Vec::new();
    if !enabled {
        lines.push(Line::from(Span::styled(
            DISABLED_BANNER,
            Style::default().add_modifier(Modifier::BOLD),
        )));
    }
    for (kind, text) in &items {
        lines.extend(wrapped_entry(*kind, text, width));
    }

    let viewport = usize::from(chunks[1].height);
    app.chat.transcript_height = viewport.max(1);
    let max_offset = lines.len().saturating_sub(viewport);
    app.chat.scroll_offset = app.chat.scroll_offset.min(max_offset);
    let end = lines.len() - app.chat.scroll_offset;
    let start = end.saturating_sub(viewport);
    frame.render_widget(Paragraph::new(lines[start..end].to_vec()), chunks[1]);
    app.mouse.push(chunks[1], MouseAction::Scroll(ListId::Chat));
    app.mouse.push(chunks[1], MouseAction::ChatFocusTranscript);

    let focused = app.chat.focus == ChatFocus::Input;
    let style = input_style(focused, enabled);
    let input_lines: Vec<Line> = input_view
        .lines
        .iter()
        .map(|line| Line::from(Span::styled(line.clone(), style)))
        .collect();
    frame.render_widget(Paragraph::new(input_lines), chunks[2]);
    app.mouse.push(chunks[2], MouseAction::ChatFocusInput);
    if focused && chunks[2].width > 2 && chunks[2].height > 0 {
        let column = chunks[2]
            .x
            .saturating_add(input_view.cursor_offset as u16)
            .min(chunks[2].right().saturating_sub(1));
        let row = chunks[2]
            .y
            .saturating_add(input_view.cursor_row as u16)
            .min(chunks[2].bottom().saturating_sub(1));
        frame.set_cursor_position((column, row));
    }
    if session_box_active && chunks[0].width > SESSION_ID_PREFIX.len() as u16 {
        let column = chunks[0]
            .x
            .saturating_add(SESSION_ID_PREFIX.len() as u16)
            .saturating_add(app.chat.session_id_input.cursor() as u16)
            .min(chunks[0].right().saturating_sub(1));
        frame.set_cursor_position((column, chunks[0].y + 1));
    }
}

fn input_style(focused: bool, enabled: bool) -> Style {
    let mut style = Style::default();
    if !focused || !enabled {
        style = style.add_modifier(Modifier::DIM);
    }
    style
}

/// One entry's wrapped, prefixed lines: the kind prefix heads the first
/// line and continuation lines align under the text.
fn wrapped_entry(kind: LineKind, text: &str, width: usize) -> Vec<Line<'static>> {
    let prefix = kind_prefix(kind);
    let indent = " ".repeat(prefix.len());
    let text_width = width.saturating_sub(prefix.len()).max(1);
    let mut lines = Vec::new();
    for segment in text.split('\n') {
        for (index, piece) in wrap(segment, text_width).into_iter().enumerate() {
            let head = if index == 0 { prefix } else { &indent };
            lines.push(Line::from(Span::styled(
                format!("{head}{piece}"),
                kind_style(kind),
            )));
        }
        if segment.is_empty() {
            lines.push(Line::from(Span::styled(
                prefix.to_owned(),
                kind_style(kind),
            )));
        }
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            prefix.to_owned(),
            kind_style(kind),
        )));
    }
    lines
}

fn kind_prefix(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Prompt => "> ",
        LineKind::Operation => "• ",
        LineKind::Assistant => "  ",
        LineKind::Thinking => "~ ",
        LineKind::Activity => "• ",
        LineKind::Error => "! ",
        LineKind::Usage => "  ",
    }
}

fn kind_style(kind: LineKind) -> Style {
    match kind {
        LineKind::Prompt => Style::default().add_modifier(Modifier::BOLD),
        LineKind::Thinking | LineKind::Usage => Style::default().add_modifier(Modifier::DIM),
        LineKind::Error => Style::default().fg(ratatui::style::Color::Red),
        LineKind::Operation | LineKind::Assistant | LineKind::Activity => Style::default(),
    }
}

/// Greedy word wrap at `width` columns; a word longer than the width is
/// hard-split so no text is ever dropped.
fn wrap(text: &str, width: usize) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let mut rest = word;
        // Hard-split a word that cannot fit any line on its own.
        while rest.chars().count() > width {
            if !current.is_empty() {
                let room = width.saturating_sub(current.chars().count() + 1);
                if room >= 2 {
                    let take: String = rest.chars().take(room).collect();
                    current.push(' ');
                    current.push_str(&take);
                    rest = &rest[take.len()..];
                }
                lines.push(std::mem::take(&mut current));
            } else {
                let take: String = rest.chars().take(width).collect();
                lines.push(take.clone());
                rest = &rest[take.len()..];
            }
        }
        if current.is_empty() {
            current = rest.to_owned();
        } else if current.chars().count() + 1 + rest.chars().count() <= width {
            current.push(' ');
            current.push_str(rest);
        } else {
            lines.push(std::mem::take(&mut current));
            current = rest.to_owned();
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_keeps_every_word_and_hard_splits_long_ones() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
        // Multiple spaces collapse, but no word is lost at a tight width.
        let joined = wrap("alpha beta gamma", 5).join(" ");
        assert_eq!(joined, "alpha beta gamma");
    }
}
