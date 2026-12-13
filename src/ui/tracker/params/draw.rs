//! Params-popup rendering: the control rows or the focused lane's three controls.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use crate::model::layout::Layout;

use super::super::super::app::App;
use super::super::{dim, popup_area, resolve};

pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(tracker.pattern_id) else {
        return;
    };
    let resolved = resolve::resolve(song, pattern, tracker.anchor, tracker.cursor_step);
    let row = tracker.params.map_or(0, |params| params.row);
    let panel = popup_area(area, 52, 7);
    super::super::clear(frame, panel);
    let mut lines = Vec::new();
    if tracker.column == 0 {
        let labels = ["BPM", "Beat", "Tick", "Layout"];
        let values = [
            format!("{}", 28800u16.checked_div(resolved.speed).unwrap_or(0)),
            format!("{}/{}", resolved.meter.num, resolved.meter.den),
            format!("1/{}", resolved.step),
            scale_text(pattern.layout.unwrap_or(song.generator.layout)),
        ];
        for (index, (label, value)) in labels.iter().zip(values.iter()).enumerate() {
            lines.push(param_line(index == row, label, value));
        }
    } else {
        let lane = tracker.cursor_lane();
        let state = lane.and_then(|lane| {
            resolved
                .lanes
                .iter()
                .find(|(candidate, _)| *candidate == lane)
                .map(|(_, state)| *state)
        });
        let (tone, volume, gate) =
            state.map_or((0, 7, 16), |state| (state.tone, state.volume, state.gate));
        for (index, (label, value)) in [
            ("Instrument", tone.to_string()),
            ("Volume", volume.to_string()),
            ("Gate", gate.to_string()),
        ]
        .iter()
        .enumerate()
        {
            lines.push(param_line(index == row, label, value));
        }
    }
    lines.push(Line::from(dim(
        "up/down row  left/right adjust  Backspace inherit  Esc close",
    )));
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title("Params")),
        panel,
    );
}

fn scale_text(layout: Layout) -> String {
    let mut parts = Vec::new();
    if layout.sub {
        parts.push("sub");
    }
    if layout.drums {
        parts.push("drums");
    }
    if layout.reverb {
        parts.push("reverb");
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("+")
    }
}

fn param_line(selected: bool, label: &str, value: &str) -> Line<'static> {
    let line = Line::from(format!(
        "{} {label:<10} {value}",
        if selected { ">" } else { " " }
    ));
    if selected {
        line.style(Style::default().add_modifier(Modifier::REVERSED))
    } else {
        line
    }
}
