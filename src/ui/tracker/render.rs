//! Tracker grid rendering: the header, lane headings, the 16 step rows and styling.

use std::borrow::Cow;
use std::fmt::Write as _;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::model::note::LaneNote;
use crate::model::song::{PATTERN_STEPS, Pattern};

use super::super::app::App;
use super::{TRACKER_ROWS, TrackerState, range, resolve};

/// Render the grid and header lines.
pub(crate) fn render_lines(
    app: &App,
    tracker: &TrackerState,
    pattern: &Pattern,
    header: &str,
) -> Vec<Line<'static>> {
    let mut lines = Vec::with_capacity(TRACKER_ROWS + 2);
    lines.push(Line::from(header.to_owned()));
    // The heading prefix is exactly as wide as a step row's prefix (`marker + step`,
    // one space, then the 13-cell timing block) and lanes join without a separator,
    // so every `|` column sits above its step-row `|`.
    let mut heading = String::with_capacity(18 + tracker.lanes.len() * 13);
    heading.push_str("  st BPM Beat Tick");
    for lane in &tracker.lanes {
        let _ = write!(heading, "| {:<11}", lane.name());
    }
    lines.push(Line::from(heading));

    let Some(song) = app.song.as_ref() else {
        return lines;
    };
    let rows = resolve::resolve_rows(song, pattern, tracker.anchor);
    let (_, _, step1, step2) = range::block(tracker);
    for step in 0..TRACKER_ROWS {
        if step >= PATTERN_STEPS {
            let mut line = Line::from(format!("  {:02}  -- pad row --", step + 1));
            if step == tracker.cursor_step {
                line = line.style(Style::default().add_modifier(Modifier::BOLD));
            }
            lines.push(line);
            continue;
        }
        let resolved = &rows[step];
        let mut spans = Vec::with_capacity(2 + tracker.lanes.len() * 8);
        let marker = if tracker.start_row == Some(step) {
            "<<"
        } else {
            "  "
        };
        spans.push(Span::raw(format!("{marker}{step:02} ")));
        spans.push(Span::styled(
            format!(
                "{:>3} {:>2}/{:<1} 1/{:<2}",
                resolve::bpm(resolved.speed),
                resolved.meter.num,
                resolved.meter.den,
                resolved.step
            ),
            field_style(
                resolved.speed_explicit || resolved.meter_explicit || resolved.step_explicit,
                step == tracker.cursor_step && tracker.column == 0,
            ),
        ));
        for (index, lane) in tracker.lanes.iter().enumerate() {
            let selected = step == tracker.cursor_step && tracker.column == index + 1;
            let style = |explicit: bool| field_style(explicit, selected);
            let state = resolved.lanes[resolve::lane_index(*lane)];
            let Some(state) = state else {
                spans.push(Span::raw("| -----------"));
                continue;
            };
            spans.push(Span::raw("| "));
            spans.push(Span::styled(
                tone_text(state.tone),
                style(state.explicit_tone),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                volume_text(state.volume),
                style(state.explicit_volume),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                gate_text(state.gate),
                style(state.explicit_gate),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::raw(note_cell(state.note)));
        }
        let mut line = Line::from(spans);
        if tracker.last_played_row == Some(step) && app.is_playing() {
            line = line.style(Style::default().add_modifier(Modifier::REVERSED));
        } else if step >= step1 && step <= step2 && tracker.range_anchor.is_some() {
            line = line.style(Style::default().add_modifier(Modifier::UNDERLINED));
        } else if step == tracker.cursor_step {
            line = line.style(Style::default().add_modifier(Modifier::BOLD));
        }
        lines.push(line);
    }
    lines
}

fn field_style(explicit: bool, selected: bool) -> Style {
    let base = if explicit {
        Style::default()
    } else {
        Style::default().add_modifier(Modifier::DIM)
    };
    if selected {
        base.add_modifier(Modifier::REVERSED)
    } else {
        base
    }
}

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const PAD2_DIGITS: [&str; 10] = [" 0", " 1", " 2", " 3", " 4", " 5", " 6", " 7", " 8", " 9"];

fn tone_text(value: crate::model::ids::ToneId) -> Cow<'static, str> {
    if value < 10 {
        Cow::Borrowed(PAD2_DIGITS[value as usize])
    } else {
        Cow::Owned(format!("{:>2}", value))
    }
}

fn volume_text(value: u8) -> Cow<'static, str> {
    match value {
        0..=9 => Cow::Borrowed(DIGITS[usize::from(value)]),
        _ => Cow::Owned(value.to_string()),
    }
}

fn gate_text(value: u8) -> Cow<'static, str> {
    match value {
        0..=9 => Cow::Borrowed(PAD2_DIGITS[usize::from(value)]),
        _ => Cow::Owned(format!("{:>2}", value)),
    }
}

fn note_cell(note: LaneNote) -> Cow<'static, str> {
    const NAMES: [&str; 12] = [
        "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
    ];
    match note {
        LaneNote::Hold => Cow::Borrowed("---"),
        LaneNote::Rest => Cow::Borrowed("RST"),
        LaneNote::Pitch(value) => {
            let name = NAMES[usize::from(value % 12)];
            let octave = value / 12;
            let octave_len = usize::from(octave >= 10) + 1;
            let pad = 3usize.saturating_sub(name.len() + octave_len);
            let mut text = String::with_capacity(pad + name.len() + octave_len);
            for _ in 0..pad {
                text.push(' ');
            }
            text.push_str(name);
            if octave >= 10 {
                text.push(char::from(b'0' + octave / 10));
            }
            text.push(char::from(b'0' + octave % 10));
            Cow::Owned(text)
        }
        LaneNote::DrumKey(key) => {
            let mut text = String::with_capacity(3);
            text.push(' ');
            text.push(':');
            text.push(key.label().to_ascii_lowercase());
            Cow::Owned(text)
        }
    }
}
