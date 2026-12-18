//! The tracker overlay: a 16-step grid over four lane columns plus the control block.
//!
//! The grid is always 16 steps. Arrow movement wraps; note, rest and drum entry write the
//! cursor lane and advance; the tone editor and the params popup edit live. One transport
//! at a time and one undo stack are shared with the Song page.

mod grid;
mod params;
mod range;
mod render;
mod resolve;
mod spans;
mod tone;

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::model::chord_symbol::chord_symbol;
use crate::model::ids::{PatternId, ToneId};
use crate::model::song::PATTERN_STEPS;
use crate::model::step::Lane;

use super::app::App;
use super::format::layout_text;
use super::playback::PlaybackKind;

pub(crate) use range::Clipboard;
pub(crate) use resolve::{bpm, effective_timing};
#[cfg(test)]
pub(crate) use spans::{SpanEditor, SpanFocus};

/// The 16 editable steps plus the non-editable pad row below step 15.
pub(crate) const TRACKER_ROWS: usize = PATTERN_STEPS + 1;

/// The tracker cursor and its editing surfaces.
#[derive(Debug, Clone)]
pub struct TrackerState {
    pub pattern_id: PatternId,
    /// The arrangement slot that opened the tracker, if any.
    pub anchor: Option<usize>,
    /// `0` is the control block, `1..=4` a lane column.
    pub column: usize,
    pub cursor_step: usize,
    /// The four displayed lanes in column order.
    pub lanes: Vec<Lane>,
    /// Range-mode anchor `(column, step)`.
    pub range_anchor: Option<(usize, usize)>,
    /// The `<<` start row, when set.
    pub start_row: Option<usize>,
    /// The last row heard in tracker playback; a stop snaps the cursor to it.
    pub last_played_row: Option<usize>,
    pub tone: tone::ToneEditor,
    pub params: Option<params::ParamsState>,
    pub spans: Option<spans::SpanEditor>,
}

impl TrackerState {
    /// The lane under the cursor, if it is not on the control block.
    pub fn cursor_lane(&self) -> Option<Lane> {
        if self.column == 0 {
            None
        } else {
            self.lanes.get(self.column - 1).copied()
        }
    }

    /// Clamp the cursor into the restored song's pattern pool and refresh the
    /// display lanes from the pattern it lands on. Returns `false` when the
    /// restored song has no pattern for this tracker — no song, or an empty
    /// pool — so the caller can close the overlay instead of leaving it open
    /// on a pattern that no longer exists.
    pub fn clamp_to_song(&mut self, song: Option<&crate::model::song::Song>) -> bool {
        let Some(song) = song else {
            return false;
        };
        if song.pattern(self.pattern_id).is_none()
            && let Some(pattern) = song.patterns.first()
        {
            self.pattern_id = pattern.id;
            self.spans = None;
            self.range_anchor = None;
        }
        let Some(pattern) = song.pattern(self.pattern_id) else {
            self.spans = None;
            return false;
        };
        self.lanes = resolve::effective_layout(song, pattern)
            .display_lanes()
            .to_vec();
        if self.column > self.lanes.len() {
            self.column = self.lanes.len();
        }
        self.cursor_step = self.cursor_step.min(TRACKER_ROWS - 1);
        self.anchor = match self.anchor {
            Some(slot) if !song.arrangement.is_empty() => {
                Some(slot.min(song.arrangement.len() - 1))
            }
            _ => None,
        };
        self.start_row = self.start_row.map(|row| row.min(PATTERN_STEPS - 1));
        true
    }
}

/// Open the tracker for `pattern_id`, anchored at an arrangement slot when the pool
/// selection opened it.
pub(crate) fn open(app: &mut App, pattern_id: PatternId, anchor: Option<usize>) {
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(pattern_id) else {
        return;
    };
    let layout = resolve::effective_layout(song, pattern);
    let lanes = layout.display_lanes().to_vec();
    let mut state = TrackerState {
        pattern_id,
        anchor,
        column: 1,
        cursor_step: 0,
        lanes,
        range_anchor: None,
        start_row: None,
        last_played_row: None,
        tone: tone::ToneEditor::default(),
        params: None,
        spans: None,
    };
    let tone = tone::cursor_tone(app, &state).unwrap_or(0);
    state.tone.tone_id = tone;
    // Only the tracker transport may play while the tracker is open, and
    // entering it must not start that transport: stop any song or preview
    // playback instead. A stopped transport emits no stop.
    if matches!(app.playing, PlaybackKind::Song | PlaybackKind::Preview) {
        app.stop_transport();
    }
    app.tracker = Some(state);
    app.tracker_lane_tone = Some(tone);
    // Retained regeneration settings belong to the pattern the Tracker was
    // open on; entering another pattern starts fresh.
    app.tracker_regeneration = None;
    app.step_view = None;
}

/// Refresh the display lanes after a layout override or undo.
pub(crate) fn refresh_lanes(app: &mut App) {
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    let Some(pattern) = song.pattern(tracker.pattern_id) else {
        return;
    };
    tracker.lanes = resolve::effective_layout(song, pattern)
        .display_lanes()
        .to_vec();
    if tracker.column > tracker.lanes.len() {
        tracker.column = tracker.lanes.len();
    }
}

/// Close the tracker overlay.
pub(crate) fn close(app: &mut App) {
    if app.playing == super::playback::PlaybackKind::Tracker {
        app.stop_transport();
    }
    app.tracker = None;
    app.tracker_lane_tone = None;
    app.tracker_regeneration = None;
    app.step_view = None;
}

/// Dispatch one key press while the tracker is open.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    let Some(tracker) = app.tracker.as_ref() else {
        return false;
    };
    if tracker.tone.editing {
        return tone::key(app, key);
    }
    if tracker.params.is_some() {
        return params::key(app, key);
    }
    if tracker.spans.is_some() {
        return spans::key(app, key);
    }
    grid::key(app, key)
}

/// Draw the tracker grid and any open editor.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(tracker) = app.tracker.as_ref() else {
        frame.render_widget(
            Paragraph::new("no pattern open").block(Block::bordered()),
            area,
        );
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(tracker.pattern_id) else {
        frame.render_widget(
            Paragraph::new("the open pattern is missing").block(Block::bordered()),
            area,
        );
        return;
    };
    let uses = song
        .arrangement
        .iter()
        .filter(|id| **id == tracker.pattern_id)
        .count();
    let layout = resolve::effective_layout(song, pattern);
    let label = song
        .patterns
        .iter()
        .position(|candidate| candidate.id == pattern.id)
        .map_or(0, |index| index + 1);
    let chord = pattern
        .chord_spans
        .first()
        .map(chord_label)
        .unwrap_or_else(|| "-".to_owned());
    let suffix = if pattern.chord_spans.len() > 1 {
        let extras: Vec<String> = pattern.chord_spans[1..]
            .iter()
            .take(3)
            .map(|span| span.loc.to_string())
            .collect();
        let ellipsis = if pattern.chord_spans.len() - 1 > 3 {
            ",…"
        } else {
            ""
        };
        format!(" +[{}{ellipsis}]", extras.join(","))
    } else {
        String::new()
    };
    // The header joins the grid and Params popup on cursor-effective timing
    // (the pad row resolves step 15); the song default is named only when the
    // effective raw speed differs from it.
    let (speed, meter, step_den) = resolve::effective_timing(song, pattern, tracker.cursor_step);
    let bpm = resolve::bpm(speed);
    let tempo = if speed != song.generator.speed {
        let song_bpm = resolve::bpm(song.generator.speed);
        format!(
            "tempo {bpm} bpm {}/{} 1/{step_den} (song {song_bpm})",
            meter.num, meter.den
        )
    } else {
        format!("tempo {bpm} bpm {}/{} 1/{step_den}", meter.num, meter.den)
    };
    let header = format!(
        "{label:02}:{}  chord {chord}{suffix}  layout {}  uses {uses}  anchor {}  {tempo}",
        pattern.name,
        layout_text(layout),
        tracker
            .anchor
            .map_or_else(|| "pool".to_owned(), |slot| slot.to_string()),
    );

    let lines = render::render_lines(app, tracker, pattern, &header);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title("Tracker")),
        area,
    );

    let tracker = app.tracker.as_ref().expect("tracker was checked");
    if tracker.tone.editing {
        tone::draw(app, frame, area);
    } else if tracker.params.is_some() {
        params::draw(app, frame, area);
    } else if tracker.spans.is_some() {
        spans::draw(app, frame, area);
    }
}

fn chord_label(span: &crate::model::chord::ChordSpan) -> String {
    chord_symbol(span.notes, span.base)
}

/// The horizontal range the words occupy, used by the popup renderers.
fn popup_area(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width).max(10);
    let height = height.min(area.height).max(3);
    Rect::new(
        area.x + area.width.saturating_sub(width),
        area.y,
        width,
        height,
    )
}

fn clear(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
}

/// A dim label span for popup rows.
fn dim(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::default().add_modifier(Modifier::DIM))
}

/// A tone id resolved for the cursor lane.
pub(crate) fn current_lane_tone(app: &App) -> Option<ToneId> {
    let tracker = app.tracker.as_ref()?;
    let song = app.song.as_ref()?;
    let pattern = song.pattern(tracker.pattern_id)?;
    let state = resolve::resolve(song, pattern, tracker.anchor, tracker.cursor_step);
    let lane = tracker.cursor_lane()?;
    state
        .lanes
        .into_iter()
        .find(|(candidate, _)| *candidate == lane)
        .map(|(_, lane)| lane.tone)
}

/// The line prefix for a lane's note cell.
pub(crate) fn note_text(note: crate::model::note::LaneNote) -> String {
    use crate::model::note::LaneNote;
    const NAMES: [&str; 12] = [
        "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
    ];
    match note {
        LaneNote::Hold => "---".to_owned(),
        LaneNote::Rest => "RST".to_owned(),
        LaneNote::Pitch(note) => {
            format!("{}{}", NAMES[usize::from(note % 12)], note / 12)
        }
        LaneNote::DrumKey(key) => format!(":{}", key.label().to_ascii_lowercase()),
    }
}
