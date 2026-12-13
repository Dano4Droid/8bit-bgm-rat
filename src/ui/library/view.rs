//! The Library page's split layout, item list and action buttons.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::super::app::App;
use super::super::format::{draw_buttons, ensure_visible};
use super::super::mouse::MouseAction;
use super::edit;
use super::rows::{self, Page};
use super::state::{LibraryFocus, LibraryState};
use super::{bass, chords, drums, instruments, presets, rhythms, tones};

pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let mut state = std::mem::take(&mut app.library);
    draw_inner(app, &mut state, frame, area);
    app.library = state;
}

fn draw_inner(app: &mut App, state: &mut LibraryState, frame: &mut Frame, area: Rect) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .split(area);
    draw_subtabs(app, state, frame, chunks[0]);
    draw_body(app, state, frame, chunks[1]);
    draw_actions(app, state.page, frame, chunks[2]);
}

fn draw_subtabs(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let mut spans = Vec::new();
    let mut x = area.x;
    for (index, page) in Page::ALL.iter().enumerate() {
        let label = format!(" {} ", page.label());
        let width = label.chars().count() as u16;
        if x + width > area.x + area.width {
            break;
        }
        let style = if *page == state.page {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else if state.focus == LibraryFocus::Subtabs && index == state.page as usize {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
        };
        spans.push(Span::styled(label, style));
        app.mouse.push(
            Rect::new(x, area.y, width, 1),
            MouseAction::LibrarySubtab(index),
        );
        x += width;
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_body(app: &mut App, state: &mut LibraryState, frame: &mut Frame, area: Rect) {
    let panes =
        Layout::horizontal([Constraint::Percentage(32), Constraint::Percentage(68)]).split(area);
    draw_list(app, state, frame, panes[0]);
    let block = Block::bordered().title(state.page.label());
    let inner = block.inner(panes[1]);
    frame.render_widget(block, panes[1]);
    if app.song.is_none() {
        frame.render_widget(
            Paragraph::new("open a song to edit its library")
                .style(Style::default().add_modifier(Modifier::DIM)),
            inner,
        );
        return;
    }
    edit::sync_name_field(app, state);
    match state.page {
        Page::Presets => presets::draw_editor(app, state, frame, inner),
        Page::Chords => chords::draw_editor(app, state, frame, inner),
        Page::Bass => bass::draw_editor(app, state, frame, inner),
        Page::Drums => drums::draw_editor(app, state, frame, inner),
        Page::Rhythms => rhythms::draw_editor(app, state, frame, inner),
        Page::Tones => tones::draw_editor(app, state, frame, inner),
        Page::Instruments => instruments::draw_editor(app, state, frame, inner),
    }
}

fn draw_list(app: &mut App, state: &mut LibraryState, frame: &mut Frame, area: Rect) {
    let library = app.library();
    let len = state.page.len(library);
    if state.item >= len {
        state.item = len.saturating_sub(1);
    }
    let labels: Vec<String> = (0..len)
        .map(|index| state.page.item_label(library, index))
        .collect();
    let block = Block::bordered().title(format!("{} items", len));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let capacity = usize::from(inner.height);
    ensure_visible(state.item, &mut state.list_scroll, capacity);
    let focused = state.focus == LibraryFocus::List;
    let mut lines = Vec::new();
    for index in state.list_scroll..state.list_scroll.saturating_add(capacity) {
        if index >= len {
            break;
        }
        let label = labels.get(index).cloned().unwrap_or_default();
        let selected = index == state.item;
        let style = if selected && focused {
            Style::default().add_modifier(Modifier::REVERSED)
        } else if selected {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
        };
        let marker = if selected { ">" } else { " " };
        lines.push(Line::from(Span::styled(format!("{marker} {label}"), style)));
        let y = inner.y + (index - state.list_scroll) as u16;
        if y < inner.bottom() {
            app.mouse.push(
                Rect::new(inner.x, y, inner.width, 1),
                MouseAction::LibraryItem(index),
            );
        }
    }
    if len == 0 {
        lines.push(Line::from("no items"));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_actions(app: &mut App, page: Page, frame: &mut Frame, area: Rect) {
    let actions = rows::actions(page);
    let labels: Vec<&str> = actions.iter().map(|action| action.label()).collect();
    let rects = draw_buttons(frame, area, &labels);
    for (index, rect) in rects.into_iter().enumerate() {
        app.mouse.push(rect, MouseAction::LibraryAction(index));
    }
}

/// A focused/unfocused form row, shared by every Library page.
pub(super) fn field_line(
    state: &LibraryState,
    row: usize,
    label: &str,
    value: &str,
) -> Line<'static> {
    let marker = if state.row == row { ">" } else { " " };
    let line = Line::from(format!("{marker} {label:<12} {value}"));
    if state.row == row {
        line.style(Style::default().add_modifier(Modifier::REVERSED))
    } else {
        line
    }
}
