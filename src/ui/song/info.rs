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

use crate::model::chord::ChordSpan;
use crate::model::song::{Pattern, PatternOrigin, Song};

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
            lines.push(stored_entry_line(song, origin));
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

/// The stored provenance entry line for a generated pattern, shown from the
/// origin's recorded entries (zero-based, ascending) and never derived from
/// the pattern's spans.
///
/// Exactly one stored entry reads `entry <n>` and several read
/// `entries <n>, <m>`, 1-based. An empty list, an unresolvable origin
/// progression, or any out-of-range stored index reads `entry unknown`.
fn stored_entry_line(song: &Song, origin: &PatternOrigin) -> String {
    let entries = &origin.entries;
    let Some(progression) = song.libraries.chord(origin.params.chord) else {
        return "entry unknown".to_owned();
    };
    if entries.is_empty()
        || entries
            .iter()
            .any(|entry| *entry >= progression.entries.len())
    {
        return "entry unknown".to_owned();
    }
    if let [only] = entries.as_slice() {
        return format!("entry {}", only + 1);
    }
    let numbers: Vec<String> = entries
        .iter()
        .map(|entry| (entry + 1).to_string())
        .collect();
    format!("entries {}", numbers.join(", "))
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
