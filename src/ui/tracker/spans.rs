//! The tracker's chord-span editor (`Ctrl+K`): the pattern's spans over three
//! cycle-only source fields.
//!
//! Writes touch only the stored span snapshot: steps, playback and export are
//! untouched, and the next `Regenerate`/`Rebuild` is the only reader. One undo
//! snapshot covers a whole editor session, taken on its first mutation.

mod draw;
mod edit;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use crate::model::chord::{Chord, ChordMask, ChordSpan};
use crate::model::ids::PatternId;

use super::super::app::App;

pub(crate) use draw::draw;

/// The popup's one footer hint line.
pub(crate) const FOOTER: &str =
    "Ins write  Del delete  Esc close · spans affect Regenerate/Rebuild only";

/// The focused row: a span row, or one of the three source fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanFocus {
    Span(usize),
    Chord,
    Entry,
    Step,
}

/// Open chord-span-editor state.
#[derive(Debug, Clone)]
pub struct SpanEditor {
    pub focus: SpanFocus,
    /// The `Del` target: focusing a span row sets it, focusing a field leaves it.
    pub highlight: usize,
    /// First visible span row; adjusted in `draw` to keep the focus in view.
    pub scroll: usize,
    /// Index into the library's progressions, in library order.
    pub chord_index: usize,
    /// Stored 0-based entry index; displayed 1-based.
    pub entry: usize,
    pub step: u8,
    /// Whether the session already pushed its one undo snapshot.
    pub pushed: bool,
}

/// Open the span editor on the tracker's current pattern, refusing while the
/// transport runs. The source defaults to the pattern origin's progression,
/// else the song generator's, with the step taken from the tracker cursor.
pub(crate) fn open(app: &mut App) {
    if app.generator.is_some() {
        return;
    }
    if app.is_playing() {
        app.set_status("cannot open spans while playing");
        return;
    }
    let Some((pattern_id, cursor_step)) = app
        .tracker
        .as_ref()
        .map(|tracker| (tracker.pattern_id, tracker.cursor_step))
    else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(pattern_id) else {
        return;
    };
    let default = pattern
        .origin
        .as_ref()
        .map_or(song.generator.chord, |origin| origin.params.chord);
    let chord_index = song
        .libraries
        .chords
        .iter()
        .position(|chord| chord.id == default)
        .unwrap_or(0);
    let focus = if pattern.chord_spans.is_empty() {
        SpanFocus::Chord
    } else {
        SpanFocus::Span(0)
    };
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.spans = Some(SpanEditor {
            focus,
            highlight: 0,
            scroll: 0,
            chord_index,
            entry: 0,
            step: cursor_step.min(15) as u8,
            pushed: false,
        });
    }
}

/// Handle one key while the span editor is open; every key is consumed.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Esc | KeyCode::Tab => {
            if let Some(tracker) = app.tracker.as_mut() {
                tracker.spans = None;
            }
        }
        KeyCode::Up | KeyCode::Down => {
            let delta = if key.code == KeyCode::Up { -1 } else { 1 };
            move_focus(app, delta);
        }
        KeyCode::Left | KeyCode::Right => {
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            cycle(app, delta);
        }
        KeyCode::Insert | KeyCode::Enter => edit::write(app),
        KeyCode::Delete => edit::delete(app),
        _ => {}
    }
    true
}

pub(super) fn editor(app: &App) -> Option<SpanEditor> {
    app.tracker
        .as_ref()
        .and_then(|tracker| tracker.spans.clone())
}

pub(super) fn pattern_id(app: &App) -> Option<PatternId> {
    app.tracker.as_ref().map(|tracker| tracker.pattern_id)
}

pub(super) fn spans_of(app: &App, pattern_id: PatternId) -> Vec<ChordSpan> {
    app.song
        .as_ref()
        .and_then(|song| song.pattern(pattern_id))
        .map_or_else(Vec::new, |pattern| pattern.chord_spans.clone())
}

pub(super) fn uses_of(app: &App, pattern_id: PatternId) -> usize {
    app.song.as_ref().map_or(0, |song| {
        song.arrangement
            .iter()
            .filter(|id| **id == pattern_id)
            .count()
    })
}

/// Focus index over span rows then `chord`, `entry`, `step`.
fn focus_row(focus: SpanFocus, span_count: usize) -> usize {
    match focus {
        SpanFocus::Span(index) => {
            if span_count == 0 {
                0
            } else {
                index.min(span_count - 1)
            }
        }
        SpanFocus::Chord => span_count,
        SpanFocus::Entry => span_count + 1,
        SpanFocus::Step => span_count + 2,
    }
}

fn move_focus(app: &mut App, delta: i32) {
    let Some(editor) = editor(app) else {
        return;
    };
    let Some(pattern_id) = pattern_id(app) else {
        return;
    };
    let count = spans_of(app, pattern_id).len();
    let total = count + 3;
    let current = focus_row(editor.focus, count) as i32;
    let next = (current + delta).rem_euclid(total as i32) as usize;
    let (focus, highlight) = if next < count {
        (SpanFocus::Span(next), next)
    } else {
        (
            match next - count {
                0 => SpanFocus::Chord,
                1 => SpanFocus::Entry,
                _ => SpanFocus::Step,
            },
            editor.highlight,
        )
    };
    if let Some(state) = app
        .tracker
        .as_mut()
        .and_then(|tracker| tracker.spans.as_mut())
    {
        state.focus = focus;
        state.highlight = highlight;
    }
}

/// Cycle the focused field's value with wrapping; a span row has no value.
fn cycle(app: &mut App, delta: i32) {
    let Some(editor) = editor(app) else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let (chord_index, entry, step) = match editor.focus {
        SpanFocus::Span(_) => return,
        SpanFocus::Chord => {
            let len = song.libraries.chords.len();
            if len == 0 {
                return;
            }
            let next = (editor.chord_index as i32 + delta).rem_euclid(len as i32) as usize;
            let entries = song.libraries.chords[next].entries.len();
            (
                next,
                editor.entry.min(entries.saturating_sub(1)),
                editor.step,
            )
        }
        SpanFocus::Entry => {
            let Some(progression) = song.libraries.chords.get(editor.chord_index) else {
                return;
            };
            let len = progression.entries.len();
            if len == 0 {
                return;
            }
            let next = (editor.entry as i32 + delta).rem_euclid(len as i32) as usize;
            (editor.chord_index, next, editor.step)
        }
        SpanFocus::Step => (
            editor.chord_index,
            editor.entry,
            (i32::from(editor.step) + delta).rem_euclid(16) as u8,
        ),
    };
    if let Some(state) = app
        .tracker
        .as_mut()
        .and_then(|tracker| tracker.spans.as_mut())
    {
        state.chord_index = chord_index;
        state.entry = entry;
        state.step = step;
    }
}

/// Resolve an entry through its repeat chain to mask and explicit base.
fn resolved_entry(progression: &Chord, mut index: usize) -> Option<(ChordMask, Option<u8>)> {
    let mut guard = 0usize;
    loop {
        let entry = progression.entries.get(index)?;
        if let Some(mask) = entry.notes {
            return Some((mask, entry.base));
        }
        index = entry.repeat?;
        guard += 1;
        if guard > progression.entries.len() {
            return None;
        }
    }
}

pub(super) fn source(app: &App, editor: &SpanEditor) -> Option<(ChordMask, Option<u8>)> {
    let song = app.song.as_ref()?;
    let progression = song.libraries.chords.get(editor.chord_index)?;
    resolved_entry(progression, editor.entry)
}

pub(super) fn ensure_push(app: &mut App) {
    let needed = app
        .tracker
        .as_ref()
        .is_some_and(|tracker| tracker.spans.as_ref().is_some_and(|state| !state.pushed));
    if needed {
        app.push_undo();
    }
    if needed
        && let Some(state) = app
            .tracker
            .as_mut()
            .and_then(|tracker| tracker.spans.as_mut())
    {
        state.pushed = true;
    }
}
