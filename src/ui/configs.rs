//! The Configs tab: `<name>.bgmrat-config` templates with New/Rename/Delete/Refresh.
//!
//! Templates are snapshots: this page only creates, renames, deletes and lists files.
//! Saving from a song and applying to one belong to ticket 10.

use std::time::SystemTime;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Paragraph;

use super::App;
use super::format::{draw_buttons, ensure_visible, format_modified, move_selection};
use super::mouse::{ConfigCommand, ListId, MouseAction};
use super::screen::Tab;
use super::widgets::{Column, Table, row_at};
use crate::storage::{list_templates, load_template, template_path};

const BUTTONS: [(ConfigCommand, &str); 6] = [
    (ConfigCommand::New, "New"),
    (ConfigCommand::SaveFromSong, "Save from song"),
    (ConfigCommand::ApplyToSong, "Apply to song"),
    (ConfigCommand::Rename, "Rename"),
    (ConfigCommand::Delete, "Delete"),
    (ConfigCommand::Refresh, "Refresh"),
];

const COLUMNS: [Column; 3] = [
    Column::new("name", 30),
    Column::new("libraries", 24),
    Column::new("modified", 12),
];

/// One row of the template table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigRow {
    pub name: String,
    pub counts: String,
    pub modified: Option<SystemTime>,
}

impl ConfigRow {
    fn cells(&self) -> Vec<String> {
        vec![
            self.name.clone(),
            self.counts.clone(),
            format_modified(self.modified),
        ]
    }
}

/// Rescan the working directory's template files.
pub fn refresh(app: &mut App) {
    let mut rows = Vec::new();
    if let Ok(entries) = list_templates(&app.dir) {
        for entry in entries {
            let path = template_path(&app.dir, &entry.name);
            let counts = load_template(&path).map_or_else(
                |_| "-".to_owned(),
                |template| {
                    let libraries = template.libraries;
                    format!(
                        "{}/{}/{}/{}/{}/{}/{}",
                        libraries.presets.len(),
                        libraries.chords.len(),
                        libraries.bass.len(),
                        libraries.drums.len(),
                        libraries.rhythms.len(),
                        libraries.tones.len(),
                        libraries.instruments.len()
                    )
                },
            );
            rows.push(ConfigRow {
                name: entry.name,
                counts,
                modified: entry.modified,
            });
        }
    }
    app.templates = rows;
    if app.template_selection >= app.templates.len() {
        app.template_selection = app.templates.len().saturating_sub(1);
    }
    app.template_scroll = app.template_scroll.min(app.template_selection);
}

/// Draw the Configs page.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .split(area);

    frame.render_widget(
        Paragraph::new("Library templates in this folder")
            .style(Style::default().add_modifier(Modifier::BOLD)),
        chunks[0],
    );

    let rows: Vec<Vec<String>> = app.templates.iter().map(ConfigRow::cells).collect();
    let table_area = chunks[1];
    let selected = (!rows.is_empty()).then_some(app.template_selection);
    ensure_visible(
        app.template_selection,
        &mut app.template_scroll,
        Table::capacity(table_area),
    );
    Table {
        columns: &COLUMNS,
        rows: &rows,
        selected,
        scroll: app.template_scroll,
        focused: app.tab() == Tab::Configs,
    }
    .render(frame, table_area);

    app.mouse
        .push(table_area, MouseAction::Scroll(ListId::Templates));
    for row in 0..table_area.height.saturating_sub(1) {
        let y = table_area.y + 1 + row;
        if let Some(index) = row_at(table_area, y, app.template_scroll, rows.len()) {
            app.mouse.push(
                Rect::new(table_area.x, y, table_area.width, 1),
                MouseAction::TemplateRow(index),
            );
        }
    }

    let rects = draw_buttons(
        frame,
        chunks[2],
        &BUTTONS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
    );
    for (rect, (command, _)) in rects.into_iter().zip(BUTTONS) {
        app.mouse.push(rect, MouseAction::ConfigCommand(command));
    }
}

/// Handle a Configs-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: ratatui::crossterm::event::KeyEvent) -> bool {
    use ratatui::crossterm::event::KeyCode;
    match key.code {
        KeyCode::Up => move_selection(&mut app.template_selection, app.templates.len(), -1),
        KeyCode::Down => move_selection(&mut app.template_selection, app.templates.len(), 1),
        KeyCode::PageUp => move_selection(&mut app.template_selection, app.templates.len(), -10),
        KeyCode::PageDown => move_selection(&mut app.template_selection, app.templates.len(), 10),
        KeyCode::Home => app.template_selection = 0,
        KeyCode::End => app.template_selection = app.templates.len().saturating_sub(1),
        KeyCode::Char('n') | KeyCode::Char('N') => app.prompt_new_template(),
        KeyCode::Char('s') | KeyCode::Char('S') => app.save_template_from_song(),
        KeyCode::Char('a') | KeyCode::Char('A') => app.apply_template_to_song(),
        KeyCode::F(2) => app.prompt_rename_template(),
        KeyCode::Delete => app.prompt_delete_template(),
        KeyCode::F(5) => refresh(app),
        _ => return false,
    }
    true
}
