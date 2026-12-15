//! The read-only pattern provenance popup on the Song page.
//!
//! It reports the selected pool pattern's stored generator origin, seed and chord spans
//! without touching the song: opening it pushes no undo snapshot and sets no dirty flag.
//! `Esc`, `Enter` or `i` closes it, and no other key reaches the page while it is open.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use crate::model::chord::{Chord, ChordMask, ChordSpan};
use crate::model::song::{Pattern, Song};

use super::super::app::App;
use super::super::format::layout_text;
use super::super::widgets::centered;
use super::regen_rows::row_label;

/// Open the popup for the selected pool pattern.
pub(super) fn open(app: &mut App) {
    if app.selected_pool().is_some() {
        app.song_info = true;
    }
}

/// Handle a key while the popup is open; `true` when it consumed the key.
pub(super) fn key(app: &mut App, key: KeyEvent) -> bool {
    if matches!(
        key.code,
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('i') | KeyCode::Char('I')
    ) {
        app.song_info = false;
        return true;
    }
    false
}

/// Draw the popup centered over the content area.
pub(super) fn draw(app: &App, frame: &mut Frame, area: Rect) {
    let Some((title, mut lines)) = content(app) else {
        return;
    };
    if area.width == 0 || area.height == 0 {
        return;
    }
    lines.push(String::new());
    lines.push("Esc / Enter / i close".to_owned());
    let widest = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(title.chars().count());
    let width = (widest as u16).saturating_add(4).max(12).min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let dialog = centered(area, width, height);
    frame.render_widget(Clear, dialog);
    let dim = Style::default().add_modifier(Modifier::DIM);
    let paragraph: Vec<Line> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let style = if index == lines.len() - 1 {
                dim
            } else {
                Style::default()
            };
            Line::styled(line.clone(), style)
        })
        .collect();
    frame.render_widget(
        Paragraph::new(paragraph).block(Block::bordered().title(title)),
        dialog,
    );
}

/// The popup title and body lines for the selected pool pattern.
fn content(app: &App) -> Option<(String, Vec<String>)> {
    let song = app.song.as_ref()?;
    let index = app
        .selected_pool()
        .and_then(|id| song.patterns.iter().position(|pattern| pattern.id == id))?;
    let pattern = &song.patterns[index];
    let title = format!("Pattern {:02} · {}", index + 1, pattern.name);
    Some((title, body(song, pattern)))
}

fn body(song: &Song, pattern: &Pattern) -> Vec<String> {
    let mut lines = Vec::new();
    match pattern.origin.as_ref() {
        None => lines.push("hand-made pattern - no generator settings".to_owned()),
        Some(origin) => {
            let params = &origin.params;
            lines.push("origin generated".to_owned());
            lines.push(format!("seed {}", origin.seed));
            lines.push(format!(
                "progression {}  {}",
                params.chord,
                song.libraries
                    .chord(params.chord)
                    .map_or("-", |chord| chord.name.as_str())
            ));
            lines.push(match inferred_entry(song, pattern, params.chord) {
                Some(index) => format!("entry {} (inferred)", index + 1),
                None => "entry unknown".to_owned(),
            });
            lines.push(format!(
                "preset {}",
                named(
                    params.preset,
                    params
                        .preset
                        .and_then(|id| song.libraries.preset(id))
                        .map(|preset| preset.name.as_str())
                )
            ));
            lines.push(format!("speed {}", params.speed));
            lines.push(format!(
                "meter {}/{}  step {}",
                params.meter.num, params.meter.den, params.step
            ));
            lines.push(format!(
                "bass {}  quantize {} · regen row {}",
                named(
                    Some(params.bass),
                    song.libraries
                        .bass(params.bass)
                        .map(|bass| bass.name.as_str())
                ),
                params.bass_quantize,
                row_label(origin.bass_row)
            ));
            lines.push(format!(
                "drums {} · regen row {}",
                named(
                    Some(params.drums),
                    song.libraries
                        .drums(params.drums)
                        .map(|drums| drums.name.as_str())
                ),
                row_label(origin.drums_row)
            ));
            lines.push(format!(
                "tones melo {} / sub {}",
                params.melo_tone, params.sub_tone
            ));
            lines.push(format!(
                "melody low {}  density {}  16ths {}",
                params.melo_lowest_note,
                params.melo_density,
                if params.melo_use16 { "on" } else { "off" }
            ));
            lines.push(format!("transpose {}", params.transpose));
            lines.push(format!(
                "layout {}",
                pattern
                    .layout
                    .map_or_else(|| "song default".to_owned(), layout_text)
            ));
            lines.push(format!(
                "share identical {}",
                if params.share_identical { "on" } else { "off" }
            ));
        }
    }
    for span in &pattern.chord_spans {
        lines.push(format!(
            "chord step {}  {}  base {}",
            span.loc,
            span_label(span),
            span.base
                .map_or_else(|| "-".to_owned(), |base| base.to_string())
        ));
    }
    lines
}

/// The progression entry the pattern's sole span came from, when exactly one
/// entry resolves to it. Display-only: nothing is stored back on the pattern.
///
/// A match requires a single span at step 0 whose mask and base equal the
/// entry's resolved mask and base. Zero matches, duplicate matches (including
/// a `repeat` of the matched entry) and an unresolvable progression all yield
/// `None`, so the caller reports `entry unknown` instead of guessing.
fn inferred_entry(song: &Song, pattern: &Pattern, chord_id: u32) -> Option<usize> {
    let [span] = pattern.chord_spans.as_slice() else {
        return None;
    };
    if span.loc != 0 {
        return None;
    }
    let progression = song.libraries.chord(chord_id)?;
    let mut found = None;
    for index in 0..progression.entries.len() {
        if let Some((notes, base)) = resolved_entry(progression, index)
            && notes == span.notes
            && base == span.base
        {
            if found.is_some() {
                return None;
            }
            found = Some(index);
        }
    }
    found
}

/// Resolve an entry through its `repeat` chain to mask and explicit base.
/// Cycles and out-of-range targets resolve to `None`.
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

/// An id with its resolved name, or `-` where either is missing.
fn named(id: Option<u32>, name: Option<&str>) -> String {
    match (id, name) {
        (Some(id), Some(name)) => format!("{id}  {name}"),
        (Some(id), None) => format!("{id}  -"),
        _ => "-  -".to_owned(),
    }
}

/// The lowercase root note of a span, matching the tracker's chord label.
fn span_label(span: &ChordSpan) -> String {
    const NAMES: [&str; 12] = [
        "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
    ];
    let root = span.notes.root(span.base);
    NAMES[usize::from(root % 12)].to_owned()
}
