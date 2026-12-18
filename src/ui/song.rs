//! The Song page: the pattern pool, the arrangement, transport and the play range.
//!
//! The page owns no song settings editor: timing is edited through the tracker. Pattern
//! and arrangement edits mutate the open song, push one undo snapshot and set the dirty
//! flag. Pool labels are derived from pool order, never stored.

mod arrangement;
mod info;
mod key;
mod ops;
mod range_ops;
mod regen_rows;

pub(crate) use self::regen_rows::row_label;
mod rows;
mod warnings;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

pub use self::key::key;
pub(crate) use self::key::{command, info_key};
use self::rows::arrangement_rows;
pub(crate) use self::rows::{pool_columns, pool_rows};

use super::app::App;
use super::format::ensure_visible;
use super::mouse::{MouseAction, SongPatternCommand};
use super::operations::song_analysis;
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

    let (pool_rows, arrangement, playback, pool_selection, bpm, loop_seam) = {
        let song = app.song.as_ref().expect("song checked above");
        let (pool_rows, ids) = pool_rows(song);
        let selected = app
            .pool_selection
            .and_then(|id| ids.iter().position(|candidate| *candidate == id))
            .or_else(|| (!ids.is_empty()).then_some(0));
        // Live shared analysis: the loop seam the `w` popup lists, so the
        // header can never contradict it.
        let loop_seam =
            song_analysis::live_analysis(app.song.as_ref()).and_then(|analysis| analysis.loop_seam);
        (
            pool_rows,
            arrangement_rows(song),
            song.playback.clone(),
            selected,
            super::tracker::bpm(song.generator.speed),
            loop_seam,
        )
    };

    let seam_lines = loop_seam
        .as_ref()
        .map(|seam| Line::from(song_analysis::seam_line(seam)))
        .into_iter();
    let header_line_count = 2 + seam_lines.len();
    let ranges = Layout::vertical([
        Constraint::Length(header_line_count as u16),
        Constraint::Min(3),
    ])
    .split(area);
    let header = vec![
        Line::from(format!(
            "pattern pool  {} patterns   arrangement  {} slots   BPM {}",
            pool_rows.len(),
            arrangement.len(),
            bpm
        )),
        Line::from(format!(
            "play {}-{}   loop {}   [Space] play/stop  [L] loop  [Ctrl+Left/Right] range  [Ctrl+Shift+Backspace] whole",
            playback.play_start,
            playback.play_end,
            if playback.looping { "on" } else { "off" }
        )),
    ]
    .into_iter()
    .chain(seam_lines)
    .collect::<Vec<Line>>();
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
            &[
                "New",
                "Copy",
                "Generate",
                "Regenerate",
                "Delete",
                "Info",
                "Open",
            ],
            &[
                SongPatternCommand::New,
                SongPatternCommand::Copy,
                SongPatternCommand::Generate,
                SongPatternCommand::Regenerate,
                SongPatternCommand::Delete,
                SongPatternCommand::Info,
                SongPatternCommand::Open,
            ],
        )
    } else {
        (
            &[
                "Insert ref",
                "Replace",
                "Duplicate",
                "Regenerate",
                "Remove",
                "Open",
            ],
            &[
                SongPatternCommand::Insert,
                SongPatternCommand::Replace,
                SongPatternCommand::Duplicate,
                SongPatternCommand::Regenerate,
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
    if app.warnings_open {
        warnings::draw(app, frame, area);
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
