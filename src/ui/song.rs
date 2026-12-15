//! The Song page: the pattern pool, the arrangement, transport and the play range.
//!
//! The page owns no song settings editor: timing is edited through the tracker. Pattern
//! and arrangement edits mutate the open song, push one undo snapshot and set the dirty
//! flag. Pool labels are derived from pool order, never stored.

mod info;
mod ops;
mod range_ops;
mod regen_rows;
mod rows;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use self::rows::arrangement_rows;
pub(crate) use self::rows::{pool_columns, pool_rows};

use super::app::App;
use super::dialog::{ConfirmAction, Dialog};
use super::format::ensure_visible;
use super::generator;
use super::mouse::{MouseAction, SongPatternCommand};
use super::screen::Tab;
use super::widgets::{Column, Table};

/// Which Song pane has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongPane {
    Pool,
    Arrangement,
}

/// A play-range drag: a handle directly, or the `S`/`E` tie cell, whose handle the
/// first drag direction picks (`Start` on a left move, `End` on a right move).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayDrag {
    Handle(RangeHandle),
    Tie { column: u16 },
}

/// Which play-range handle a drag is moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeHandle {
    Start,
    End,
}

const ARRANGEMENT_COLUMNS: [Column; 5] = [
    Column::new("slot", 5),
    Column::new("label", 6),
    Column::new("pattern", 20),
    Column::new("uses", 5),
    Column::new("layout", 16),
];

/// Draw the Song page.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    if app.song.is_none() {
        frame.render_widget(
            Paragraph::new("open or create a song to see the Song page")
                .block(Block::bordered().title("Song")),
            area,
        );
        return;
    }

    let (pool_rows, arrangement, playback, pool_selection) = {
        let song = app.song.as_ref().expect("song checked above");
        let (pool_rows, ids) = pool_rows(song);
        let selected = app
            .pool_selection
            .and_then(|id| ids.iter().position(|candidate| *candidate == id))
            .or_else(|| (!ids.is_empty()).then_some(0));
        (
            pool_rows,
            arrangement_rows(song),
            song.playback.clone(),
            selected,
        )
    };

    let ranges = Layout::vertical([Constraint::Length(2), Constraint::Min(3)]).split(area);
    let header = vec![
        Line::from(format!(
            "pattern pool  {} patterns   arrangement  {} slots",
            pool_rows.len(),
            arrangement.len()
        )),
        Line::from(format!(
            "play {}-{}   loop {}   [Space] play/stop  [L] loop  [Ctrl+Left/Right] range  [Ctrl+Shift+Backspace] whole",
            playback.play_start,
            playback.play_end,
            if playback.looping { "on" } else { "off" }
        )),
    ];
    frame.render_widget(Paragraph::new(header), ranges[0]);

    let panes = Layout::horizontal([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(ranges[1]);
    let pool_capacity = Table::capacity(panes[0]);
    if let Some(selected) = pool_selection {
        ensure_visible(selected, &mut app.song_pool_scroll, pool_capacity);
    }
    let pool_block = Block::bordered().title("Pattern pool");
    let pool_inner = pool_block.inner(panes[0]);
    let columns = pool_columns(pool_inner.width);
    let pool = Table {
        columns: &columns,
        rows: &pool_rows,
        selected: pool_selection,
        scroll: app.song_pool_scroll,
        focused: app.song_focus == SongPane::Pool,
    };
    frame.render_widget(pool_block, panes[0]);
    pool.render(frame, pool_inner);

    let len = arrangement.len();
    let block = Block::bordered().title("Arrangement");
    let inner = block.inner(panes[1]);
    frame.render_widget(block, panes[1]);

    let range_row = Rect::new(inner.x, inner.y, inner.width, 1).intersection(inner);
    let table_inner = Rect::new(
        inner.x,
        inner.y.saturating_add(1),
        inner.width,
        inner.height.saturating_sub(1),
    );
    app.range_strip = (len > 0).then_some((range_row, len));
    draw_range_strip(frame, range_row, &playback, len);
    if len > 0 && range_row.width > 0 {
        let start = handle_cell(playback.play_start, len, range_row.width);
        let end = handle_cell(playback.play_end, len, range_row.width);
        if start == end {
            // The `S` and `E` handles overlap: a tie cell whose first drag
            // direction picks the handle, so the collapsed end can be dragged
            // back apart instead of clamping against the other.
            app.mouse.push(
                Rect::new(range_row.x + start as u16, range_row.y, 1, 1),
                MouseAction::PlayRangeTie,
            );
        } else {
            app.mouse.push(
                Rect::new(range_row.x + start as u16, range_row.y, 1, 1),
                MouseAction::PlayRangeStart,
            );
            app.mouse.push(
                Rect::new(range_row.x + end as u16, range_row.y, 1, 1),
                MouseAction::PlayRangeEnd,
            );
        }
    }

    ensure_visible(
        app.arrangement_selection,
        &mut app.song_arrangement_scroll,
        Table::capacity(table_inner),
    );
    let table = Table {
        columns: &ARRANGEMENT_COLUMNS,
        rows: &arrangement,
        selected: (len > 0).then(|| app.arrangement_selection.min(len - 1)),
        scroll: app.song_arrangement_scroll,
        focused: app.song_focus == SongPane::Arrangement,
    };
    table.render(frame, table_inner);

    for (index, _) in pool_rows.iter().enumerate() {
        if let Some(y) = row_y(pool_inner, index, app.song_pool_scroll) {
            app.mouse.push(
                Rect::new(pool_inner.x, y, pool_inner.width, 1),
                MouseAction::SongPatternRow(index),
            );
        }
    }
    for index in 0..len {
        if let Some(y) = row_y(table_inner, index, app.song_arrangement_scroll) {
            app.mouse.push(
                Rect::new(table_inner.x, y, table_inner.width, 1),
                MouseAction::SongSlotRow(index),
            );
        }
    }

    let actions = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
    let (labels, commands): (&[&str], &[SongPatternCommand]) = if app.song_focus == SongPane::Pool {
        (
            &["New", "Copy", "Generate", "Delete", "Info", "Open"],
            &[
                SongPatternCommand::New,
                SongPatternCommand::Copy,
                SongPatternCommand::Generate,
                SongPatternCommand::Delete,
                SongPatternCommand::Info,
                SongPatternCommand::Open,
            ],
        )
    } else {
        (
            &["Insert ref", "Replace", "Duplicate", "Remove", "Open"],
            &[
                SongPatternCommand::Insert,
                SongPatternCommand::Replace,
                SongPatternCommand::Duplicate,
                SongPatternCommand::Remove,
                SongPatternCommand::Open,
            ],
        )
    };
    let buttons = super::format::draw_buttons(frame, actions, labels);
    for (rect, command) in buttons.into_iter().zip(commands.iter().copied()) {
        app.mouse.push(rect, MouseAction::SongPattern(command));
    }
    if app.song_info {
        info::draw(app, frame, area);
    }
}

fn draw_range_strip(
    frame: &mut Frame,
    area: Rect,
    playback: &crate::model::song::Playback,
    len: usize,
) {
    if area.width == 0 || len == 0 {
        return;
    }
    let mut cells = vec![' '; usize::from(area.width)];
    let start = handle_cell(playback.play_start, len, area.width);
    let end = handle_cell(playback.play_end, len, area.width);
    cells[start] = 'S';
    cells[end] = 'E';
    let text: String = cells.into_iter().collect();
    frame.render_widget(Paragraph::new(text), area);
}

fn handle_cell(slot: usize, len: usize, width: u16) -> usize {
    if width <= 1 {
        return 0;
    }
    (slot * usize::from(width - 1) / len.max(1)).min(usize::from(width - 1))
}

fn row_y(inner: Rect, index: usize, scroll: usize) -> Option<u16> {
    if index < scroll {
        return None;
    }
    let y = inner.y + 1 + (index - scroll) as u16;
    (y < inner.bottom()).then_some(y)
}

/// Handle a Song-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: KeyEvent) -> bool {
    if app.song.is_none() {
        return false;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Left => app.set_play_start(app.arrangement_selection),
            KeyCode::Right => app.set_play_end(app.arrangement_selection),
            KeyCode::Up => app.move_song_item(-1),
            KeyCode::Down => app.move_song_item(1),
            KeyCode::Backspace if key.modifiers.contains(KeyModifiers::SHIFT) => {
                app.reset_play_range();
            }
            _ => return false,
        }
        return true;
    }

    // `Shift+P` inserts and plain `p` replaces, whichever pane has focus; the
    // uppercase arm accepts SHIFT with or without it, but never CONTROL/ALT.
    // `Shift+G` opens the pattern generator and plain `g` the song generator.
    // `b`/`d` toggle regen rows only from pool focus, while `d` duplicates only
    // from arrangement focus.
    let no_ctrl_alt = !key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    match key.code {
        KeyCode::Tab => {
            if app.song_focus == SongPane::Pool {
                app.stop_playback_if_song();
            }
            app.song_focus = match app.song_focus {
                SongPane::Pool => SongPane::Arrangement,
                SongPane::Arrangement => SongPane::Pool,
            };
        }
        KeyCode::Up => app.move_song_selection(-1),
        KeyCode::Down => app.move_song_selection(1),
        KeyCode::PageUp => app.move_song_selection(-10),
        KeyCode::PageDown => app.move_song_selection(10),
        KeyCode::Home => app.move_song_selection(-1000),
        KeyCode::End => app.move_song_selection(1000),
        KeyCode::Enter => app.open_tracker_for_selection(),
        KeyCode::Char('P') if no_ctrl_alt => app.insert_arrangement_reference(),
        KeyCode::Char('p') if no_ctrl_alt => app.replace_arrangement_reference(),
        KeyCode::Char('b') | KeyCode::Char('B')
            if no_ctrl_alt && app.song_focus == SongPane::Pool =>
        {
            app.toggle_bass_regen_row()
        }
        KeyCode::Char('d') | KeyCode::Char('D')
            if no_ctrl_alt && app.song_focus == SongPane::Pool =>
        {
            app.toggle_drums_regen_row()
        }
        KeyCode::Char('d') | KeyCode::Char('D')
            if no_ctrl_alt && app.song_focus == SongPane::Arrangement =>
        {
            app.duplicate_arrangement_slot()
        }
        KeyCode::Delete => match app.song_focus {
            SongPane::Pool => request_delete_pattern(app),
            SongPane::Arrangement => app.remove_arrangement_slot(),
        },
        KeyCode::Char(' ') => app.toggle_song_transport(),
        KeyCode::Char('l') | KeyCode::Char('L') => {
            if let Some(song) = app.song.as_mut() {
                song.playback.looping = !song.playback.looping;
            }
            app.mark_edited();
        }
        KeyCode::Char('c') | KeyCode::Char('C') => {
            if let Some(id) = app.selected_pool() {
                app.copy_pattern(id);
            }
        }
        KeyCode::F(2) => app.prompt_rename_pattern(),
        KeyCode::Char('i') | KeyCode::Char('I') if app.song_focus == SongPane::Pool => {
            info::open(app);
        }
        KeyCode::Char('n') | KeyCode::Char('N') => app.new_empty_pattern(),
        KeyCode::Char('G') if no_ctrl_alt => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        KeyCode::Char('g') if no_ctrl_alt && key.modifiers.contains(KeyModifiers::SHIFT) => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        KeyCode::Char('g') if no_ctrl_alt => {
            generator::open(app, generator::GeneratorTarget::Song);
        }
        KeyCode::Char('e') | KeyCode::Char('E') => app.set_tab(Tab::Export),
        _ => return false,
    }
    true
}

/// Handle a key while the pattern info popup is open; returns whether it consumed it.
pub(crate) fn info_key(app: &mut App, key: KeyEvent) -> bool {
    info::key(app, key)
}

fn request_delete_pattern(app: &mut App) {
    let Some(id) = app.selected_pool() else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let uses = song.arrangement.iter().filter(|slot| **slot == id).count();
    if uses == 0 {
        app.delete_pattern(id);
        return;
    }
    let name = song
        .pattern(id)
        .map_or_else(|| "pattern".to_owned(), |pattern| pattern.name.clone());
    app.dialog = Some(Dialog::confirm(
        format!("Delete {name}? It is used by {uses} slot(s)."),
        &["Delete", "Cancel"],
        ConfirmAction::DeletePattern(id),
    ));
}

/// Run a Song action button.
pub(crate) fn command(app: &mut App, command: SongPatternCommand) {
    match command {
        SongPatternCommand::New => app.new_empty_pattern(),
        SongPatternCommand::Copy => {
            if let Some(id) = app.selected_pool() {
                app.copy_pattern(id);
            }
        }
        SongPatternCommand::Generate => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        SongPatternCommand::Delete => match app.song_focus {
            SongPane::Pool => request_delete_pattern(app),
            SongPane::Arrangement => app.remove_arrangement_slot(),
        },
        SongPatternCommand::Info => info::open(app),
        SongPatternCommand::Insert => app.insert_arrangement_reference(),
        SongPatternCommand::Replace => app.replace_arrangement_reference(),
        SongPatternCommand::Duplicate => app.duplicate_arrangement_slot(),
        SongPatternCommand::Remove => app.remove_arrangement_slot(),
        SongPatternCommand::Open => app.open_tracker_for_selection(),
    }
}
