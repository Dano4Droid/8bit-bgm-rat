//! Tracker grid rendering: the header, lane headings, the 16 step rows and styling.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::model::song::{PATTERN_STEPS, Pattern};

use super::super::app::App;
use super::{TRACKER_ROWS, TrackerState, note_text, range, resolve};

/// Render the grid and header lines.
pub(crate) fn render_lines(
    app: &App,
    tracker: &TrackerState,
    pattern: &Pattern,
    header: &str,
) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(header.to_owned())];
    // The heading prefix is exactly as wide as a step row's prefix (`marker + step`,
    // one space, then the 13-cell timing block) and lanes join without a separator,
    // so every `|` column sits above its step-row `|`.
    let mut headings = vec!["  st BPM Beat Tick".to_owned()];
    for lane in &tracker.lanes {
        headings.push(format!("| {:<11}", lane.name()));
    }
    lines.push(Line::from(headings.join("")));

    let Some(song) = app.song.as_ref() else {
        return lines;
    };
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
        let resolved = resolve::resolve(song, pattern, tracker.anchor, step);
        let mut spans: Vec<Span<'static>> = Vec::new();
        let marker = if tracker.start_row == Some(step) {
            "<<"
        } else {
            "  "
        };
        spans.push(Span::raw(format!("{marker}{step:02} ")));
        spans.push(Span::styled(
            format!(
                "{:>3} {:>2}/{:<1} 1/{:<2}",
                28800u16.checked_div(resolved.speed).unwrap_or(0),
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
            let state = resolved
                .lanes
                .iter()
                .find(|(candidate, _)| candidate == lane)
                .map(|(_, state)| *state);
            let Some(state) = state else {
                spans.push(Span::raw("| -----------".to_owned()));
                continue;
            };
            spans.push(Span::raw("| "));
            spans.push(Span::styled(
                format!("{:>2}", state.tone),
                style(state.explicit_tone),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                state.volume.to_string(),
                style(state.explicit_volume),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                format!("{:>2}", state.gate),
                style(state.explicit_gate),
            ));
            spans.push(Span::raw(" "));
            spans.push(Span::raw(format!("{:>3}", note_text(state.note))));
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
