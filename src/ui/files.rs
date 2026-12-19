//! The Files tab: the `<name>.bgmrat` table and its file actions.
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
use super::mouse::{FileCommand, ListId, MouseAction};
use super::operations::{OperationOutput, OperationRequest, execute};
use super::screen::Tab;
use super::widgets::{Column, Table, row_at};
use crate::sfx::SfxService;
use crate::storage::FileEntry;

const BUTTONS: [(FileCommand, &str); 8] = [
    (FileCommand::New, "New Song"),
    (FileCommand::NewSfx, "New SFX"),
    (FileCommand::Open, "Open"),
    (FileCommand::Save, "Save"),
    (FileCommand::SaveAs, "Save As"),
    (FileCommand::Rename, "Rename"),
    (FileCommand::Delete, "Delete"),
    (FileCommand::Refresh, "Refresh"),
];

const COLUMNS: [Column; 6] = [
    Column::new("name", 30),
    Column::new("kind", 6),
    Column::new("BPM", 6),
    Column::new("bars", 6),
    Column::new("patterns", 10),
    Column::new("modified", 10),
];

/// Which document kind a Files row describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Song,
    Sfx,
}

impl FileKind {
    /// The kind column value.
    pub fn label(self) -> &'static str {
        match self {
            Self::Song => "song",
            Self::Sfx => "sfx",
        }
    }
}

/// One row of the Files table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    pub kind: FileKind,
    pub name: String,
    pub title: String,
    pub bpm: Option<u16>,
    pub bars: usize,
    pub patterns: usize,
    pub modified: Option<SystemTime>,
}

impl FileRow {
    /// A song row with its header metadata.
    pub fn song(
        name: String,
        title: String,
        bpm: Option<u16>,
        bars: usize,
        patterns: usize,
        modified: Option<SystemTime>,
    ) -> Self {
        Self {
            kind: FileKind::Song,
            name,
            title,
            bpm,
            bars,
            patterns,
            modified,
        }
    }

    /// A saved SFX row: its listing metadata only, never parsed.
    pub fn sfx(entry: FileEntry) -> Self {
        Self {
            kind: FileKind::Sfx,
            name: entry.name,
            title: String::new(),
            bpm: None,
            bars: 0,
            patterns: 0,
            modified: entry.modified,
        }
    }

    /// The name column: the title when non-empty, else the file name.
    pub fn display_name(&self) -> &str {
        if self.title.is_empty() {
            &self.name
        } else {
            &self.title
        }
    }

    fn cells(&self) -> Vec<String> {
        match self.kind {
            FileKind::Song => vec![
                self.display_name().to_owned(),
                FileKind::Song.label().to_owned(),
                self.bpm
                    .map_or_else(|| "-".to_owned(), |bpm| bpm.to_string()),
                self.bars.to_string(),
                self.patterns.to_string(),
                format_modified(self.modified),
            ],
            FileKind::Sfx => vec![
                self.name.clone(),
                FileKind::Sfx.label().to_owned(),
                "-".to_owned(),
                "-".to_owned(),
                "-".to_owned(),
                format_modified(self.modified),
            ],
        }
    }
}

/// Rescan the working directory's song files through the read operation and
/// the workspace SFX folder through the stateless SFX listing.
///
/// The selected file (kind + name) is kept across a refresh when it still
/// exists; otherwise the previous index clamps to the new length. A failing
/// source empties only its group and shows an error status.
pub fn refresh(app: &mut App) {
    refresh_with_selection(app, None);
}

/// Refresh the list and select `(kind, name)` when it is present, otherwise
/// fall back to the normal same-file or clamped-index rule.
pub fn refresh_with_selection(app: &mut App, prefer: Option<(FileKind, &str)>) {
    let previous_index = app.file_selection;
    let previous_selection = app
        .files
        .get(app.file_selection)
        .map(|row| (row.kind, row.name.clone()));
    let mut errors = Vec::new();
    let songs = match execute(app, OperationRequest::ListSongs) {
        Ok(OperationOutput::SongList(rows)) => rows,
        Ok(_) => Vec::new(),
        Err(error) => {
            errors.push(format!("cannot list songs: {}", error.message()));
            Vec::new()
        }
    };
    let sfx = match SfxService::list_workspace(&app.dir) {
        Ok(entries) => entries.into_iter().map(FileRow::sfx).collect(),
        Err(error) => {
            errors.push(error.message());
            Vec::new()
        }
    };
    let mut rows: Vec<FileRow> = songs;
    rows.extend(sfx);
    app.files = rows;
    app.file_selection = prefer
        .and_then(|(kind, name)| {
            app.files
                .iter()
                .position(|row| row.kind == kind && row.name == name)
        })
        .or_else(|| {
            previous_selection.and_then(|(kind, name)| {
                app.files
                    .iter()
                    .position(|row| row.kind == kind && row.name == name)
            })
        })
        .unwrap_or_else(|| previous_index.min(app.files.len().saturating_sub(1)));
    app.file_scroll = app.file_scroll.min(app.file_selection);
    if !errors.is_empty() {
        app.set_status(errors.join("; "));
    }
}

/// Draw the Files page.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .split(area);

    frame.render_widget(
        Paragraph::new("Files in this folder").style(Style::default().add_modifier(Modifier::BOLD)),
        chunks[0],
    );

    let table_area = chunks[1];
    let capacity = Table::capacity(table_area);
    ensure_visible(app.file_selection, &mut app.file_scroll, capacity);
    let rows: Vec<Vec<String>> = app
        .files
        .iter()
        .skip(app.file_scroll)
        .take(capacity)
        .map(FileRow::cells)
        .collect();
    let selected = app
        .file_selection
        .checked_sub(app.file_scroll)
        .filter(|index| *index < rows.len());
    Table {
        columns: &COLUMNS,
        rows: &rows,
        selected,
        scroll: 0,
        focused: app.tab() == Tab::Files,
    }
    .render(frame, table_area);

    app.mouse
        .push(table_area, MouseAction::Scroll(ListId::Files));
    for row in 0..table_area.height.saturating_sub(1) {
        let y = table_area.y + 1 + row;
        if let Some(index) = row_at(table_area, y, app.file_scroll, app.files.len()) {
            app.mouse.push(
                Rect::new(table_area.x, y, table_area.width, 1),
                MouseAction::FileRow(index),
            );
        }
    }

    let rects = draw_buttons(
        frame,
        chunks[2],
        &BUTTONS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
    );
    for (rect, (command, _)) in rects.into_iter().zip(BUTTONS) {
        app.mouse.push(rect, MouseAction::FileCommand(command));
    }
}

/// Handle a Files-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: ratatui::crossterm::event::KeyEvent) -> bool {
    use ratatui::crossterm::event::KeyCode;
    match key.code {
        KeyCode::Up => move_selection(&mut app.file_selection, app.files.len(), -1),
        KeyCode::Down => move_selection(&mut app.file_selection, app.files.len(), 1),
        KeyCode::PageUp => move_selection(&mut app.file_selection, app.files.len(), -10),
        KeyCode::PageDown => move_selection(&mut app.file_selection, app.files.len(), 10),
        KeyCode::Home => app.file_selection = 0,
        KeyCode::End => app.file_selection = app.files.len().saturating_sub(1),
        KeyCode::Enter => app.open_selected_row(),
        KeyCode::F(2) => app.prompt_rename_selected_file(),
        KeyCode::Delete => app.prompt_delete_selected_file(),
        KeyCode::F(5) => refresh(app),
        KeyCode::Char('n') => app.request_new_song(),
        KeyCode::Char('N') => app.request_new_sfx_from_files(),
        _ => return false,
    }
    true
}
