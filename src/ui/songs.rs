//! The Songs tab: the `<name>.bgmrat` table and its file actions.
//!
//! File mutations run through the shared operation layer, which owns the
//! saved-file binding rules (renaming the open song rebinds it, deleting it
//! clears the binding); this module owns only the table, its selection and
//! the list refresh after a file change.

use std::time::SystemTime;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Paragraph;

use super::App;
use super::format::{draw_buttons, ensure_visible, format_modified, move_selection};
use super::mouse::{ListId, MouseAction, SongCommand};
use super::operations::{OperationOutput, OperationRequest, execute};
use super::screen::Tab;
use super::widgets::{Column, Table, row_at};

const BUTTONS: [(SongCommand, &str); 7] = [
    (SongCommand::New, "New"),
    (SongCommand::Open, "Open"),
    (SongCommand::Save, "Save"),
    (SongCommand::SaveAs, "Save As"),
    (SongCommand::Rename, "Rename"),
    (SongCommand::Delete, "Delete"),
    (SongCommand::Refresh, "Refresh"),
];

const COLUMNS: [Column; 5] = [
    Column::new("name", 30),
    Column::new("BPM", 6),
    Column::new("bars", 6),
    Column::new("patterns", 10),
    Column::new("modified", 10),
];

/// One row of the song table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongRow {
    pub name: String,
    pub title: String,
    pub bpm: Option<u16>,
    pub bars: usize,
    pub patterns: usize,
    pub modified: Option<SystemTime>,
}

impl SongRow {
    /// The name column: the title when non-empty, else the file name.
    pub fn display_name(&self) -> &str {
        if self.title.is_empty() {
            &self.name
        } else {
            &self.title
        }
    }

    fn cells(&self) -> Vec<String> {
        vec![
            self.display_name().to_owned(),
            self.bpm
                .map_or_else(|| "-".to_owned(), |bpm| bpm.to_string()),
            self.bars.to_string(),
            self.patterns.to_string(),
            format_modified(self.modified),
        ]
    }
}

/// Rescan the working directory's song files through the read operation.
/// The selection/scroll clamping is UI-owned and stays here; a failed scan
/// leaves an empty list, as before.
pub fn refresh(app: &mut App) {
    let rows = match execute(app, OperationRequest::ListSongs) {
        Ok(OperationOutput::SongList(rows)) => rows,
        // `ListSongs` only ever returns a list or an io error; a failed scan
        // empties the table, exactly as the direct scan did.
        Ok(_) | Err(_) => Vec::new(),
    };
    app.songs = rows;
    if app.song_selection >= app.songs.len() {
        app.song_selection = app.songs.len().saturating_sub(1);
    }
    app.song_scroll = app.song_scroll.min(app.song_selection);
}

/// Draw the Songs page.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .split(area);

    frame.render_widget(
        Paragraph::new("Songs in this folder").style(Style::default().add_modifier(Modifier::BOLD)),
        chunks[0],
    );

    let table_area = chunks[1];
    let capacity = Table::capacity(table_area);
    ensure_visible(app.song_selection, &mut app.song_scroll, capacity);
    let rows: Vec<Vec<String>> = app
        .songs
        .iter()
        .skip(app.song_scroll)
        .take(capacity)
        .map(SongRow::cells)
        .collect();
    let selected = app
        .song_selection
        .checked_sub(app.song_scroll)
        .filter(|index| *index < rows.len());
    Table {
        columns: &COLUMNS,
        rows: &rows,
        selected,
        scroll: 0,
        focused: app.tab() == Tab::Songs,
    }
    .render(frame, table_area);

    app.mouse
        .push(table_area, MouseAction::Scroll(ListId::Songs));
    for row in 0..table_area.height.saturating_sub(1) {
        let y = table_area.y + 1 + row;
        if let Some(index) = row_at(table_area, y, app.song_scroll, app.songs.len()) {
            app.mouse.push(
                Rect::new(table_area.x, y, table_area.width, 1),
                MouseAction::SongRow(index),
            );
        }
    }

    let rects = draw_buttons(
        frame,
        chunks[2],
        &BUTTONS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
    );
    for (rect, (command, _)) in rects.into_iter().zip(BUTTONS) {
        app.mouse.push(rect, MouseAction::SongCommand(command));
    }
}

/// Handle a Songs-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: ratatui::crossterm::event::KeyEvent) -> bool {
    use ratatui::crossterm::event::KeyCode;
    match key.code {
        KeyCode::Up => move_selection(&mut app.song_selection, app.songs.len(), -1),
        KeyCode::Down => move_selection(&mut app.song_selection, app.songs.len(), 1),
        KeyCode::PageUp => move_selection(&mut app.song_selection, app.songs.len(), -10),
        KeyCode::PageDown => move_selection(&mut app.song_selection, app.songs.len(), 10),
        KeyCode::Home => app.song_selection = 0,
        KeyCode::End => app.song_selection = app.songs.len().saturating_sub(1),
        KeyCode::Enter => app.open_selected_song(),
        KeyCode::F(2) => app.prompt_rename_song(),
        KeyCode::Delete => app.prompt_delete_song(),
        KeyCode::F(5) => refresh(app),
        _ => return false,
    }
    true
}
