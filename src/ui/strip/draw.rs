//! Strip painting: key labels, the input band, range bars, markers and the arrows.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::model::step::Lane;

use super::{
    ARROW_CELLS, LANE_COLORS, OCTAVE_LABEL_WIDTH, STRIP_WIDTH, StripLayout, WHITE_LABELS,
    WHITE_PITCH_CLASSES, key_rect,
};

/// Draw the strip's bar, sharp-key and white-key rows.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    frame: &mut Frame,
    layout: &StripLayout,
    bar_row: Option<Rect>,
    sharp_row: Rect,
    white_row: Rect,
    show_drums: bool,
    held_key: Option<u8>,
) {
    let limit = frame.area();
    let buffer = frame.buffer_mut();
    let band = layout.area.x + ARROW_CELLS..(layout.area.x + STRIP_WIDTH).min(limit.right());

    let band_style = Style::default().bg(Color::Rgb(28, 28, 34));
    let input_style = Style::default().bg(Color::Rgb(52, 52, 66));
    let strip_rows = [
        bar_row.map(|row| row.y),
        Some(sharp_row.y),
        Some(white_row.y),
    ];
    // Every key sits on the neutral band background; the writable input band is lit up.
    for y in strip_rows.into_iter().flatten() {
        for x in band.clone() {
            if y < limit.bottom() {
                buffer[(x, y)].set_style(band_style);
            }
        }
    }
    let show_input_band = layout
        .sfx_octave
        .is_none_or(|octave| (0..=super::INPUT_OCTAVE_MAX as i8).contains(&octave));
    if show_input_band {
        for note in layout.band.clone() {
            if let Some(rect) = key_rect(note, layout.area.x + ARROW_CELLS) {
                for y in strip_rows.into_iter().flatten() {
                    for x in rect.x..rect.x + rect.width {
                        highlight(buffer, x, y, input_style);
                    }
                }
            }
        }
    }

    // White-key letters and sharps.
    let wide = layout.area.width >= OCTAVE_LABEL_WIDTH;
    for key in &layout.keys {
        let style = Style::default();
        if key.sharp {
            put(buffer, key.x, sharp_row.y, "#", style);
        } else {
            let index = WHITE_PITCH_CLASSES
                .iter()
                .position(|pc| *pc == key.note % 12)
                .unwrap_or(0);
            if key.note % 12 == 0 && wide {
                let octave = key.note / 12 + 1;
                put(buffer, key.x, white_row.y, &format!("C{octave}"), style);
            } else {
                put(buffer, key.x, white_row.y, WHITE_LABELS[index], style);
            }
        }
    }

    // Note-range bars.
    if let Some(row) = bar_row {
        for note in layout.bass_bar.clone() {
            paint_bar(buffer, layout, note, row.y, '▄');
        }
        if let Some(melody) = &layout.melody_bar {
            for note in melody.clone() {
                paint_bar(buffer, layout, note, row.y, '▀');
            }
        }
    }

    // Song name on the sharp row.
    if let Some(name) = &layout.song_name {
        for (offset, c) in name.text.chars().enumerate() {
            put_char(
                buffer,
                name.x + offset as u16,
                sharp_row.y,
                c,
                Style::default().add_modifier(Modifier::BOLD),
            );
        }
    }

    // Drum abbreviations on the bar row.
    if show_drums && let Some(row) = bar_row {
        for label in &layout.drum_labels {
            let style = if label.highlighted {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default().add_modifier(Modifier::DIM)
            };
            for (offset, c) in label.text.chars().enumerate() {
                put_char(buffer, label.x + offset as u16, row.y, c, style);
            }
        }
    }

    // The key held under the mouse stays highlighted until release.
    if let Some(note) = held_key
        && let Some(rect) = key_rect(note, layout.area.x + ARROW_CELLS)
    {
        let y = if rect.sharp { sharp_row.y } else { white_row.y };
        for x in rect.x..rect.x + rect.width {
            highlight(
                buffer,
                x,
                y,
                Style::default().bg(Color::White).fg(Color::Black),
            );
        }
    }

    // Playback markers, then the cursor echo on top.
    for (lane, note) in &layout.markers {
        paint_marker(
            buffer,
            layout,
            *note,
            *lane,
            false,
            sharp_row.y,
            white_row.y,
        );
    }
    if let Some((lane, note)) = layout.echo {
        paint_marker(buffer, layout, note, lane, true, sharp_row.y, white_row.y);
    }

    // Octave arrows on every strip row; dimmed at the ends.
    let arrows = [
        bar_row.map(|row| row.y),
        Some(sharp_row.y),
        Some(white_row.y),
    ];
    for y in arrows.into_iter().flatten() {
        let down = if layout.can_shift(-1) {
            Style::default()
        } else {
            Style::default().add_modifier(Modifier::DIM)
        };
        let up = if layout.can_shift(1) {
            Style::default()
        } else {
            Style::default().add_modifier(Modifier::DIM)
        };
        put(buffer, layout.area.x, y, "<", down);
        put(buffer, layout.area.x + 1, y, "<", down);
        put(buffer, layout.area.x + STRIP_WIDTH - 2, y, ">", up);
        put(buffer, layout.area.x + STRIP_WIDTH - 1, y, ">", up);
    }
}

fn highlight(buffer: &mut ratatui::buffer::Buffer, x: u16, y: u16, style: Style) {
    let limit = buffer.area;
    if x < limit.left() || x >= limit.right() || y < limit.top() || y >= limit.bottom() {
        return;
    }
    let cell = &mut buffer[(x, y)];
    cell.set_style(style);
}

fn put(buffer: &mut ratatui::buffer::Buffer, x: u16, y: u16, symbol: &str, style: Style) {
    let limit = buffer.area;
    if x < limit.left() || x >= limit.right() || y < limit.top() || y >= limit.bottom() {
        return;
    }
    let cell = &mut buffer[(x, y)];
    cell.set_symbol(symbol);
    cell.set_style(style);
}

fn put_char(buffer: &mut ratatui::buffer::Buffer, x: u16, y: u16, symbol: char, style: Style) {
    let mut encoded = [0u8; 4];
    put(buffer, x, y, symbol.encode_utf8(&mut encoded), style);
}

fn paint_bar(
    buffer: &mut ratatui::buffer::Buffer,
    layout: &StripLayout,
    note: u8,
    y: u16,
    symbol: char,
) {
    let Some(rect) = key_rect(note, layout.area.x + ARROW_CELLS) else {
        return;
    };
    put_char(buffer, rect.x, y, symbol, Style::default());
}

fn paint_marker(
    buffer: &mut ratatui::buffer::Buffer,
    layout: &StripLayout,
    note: u8,
    lane: Lane,
    echo: bool,
    sharp_y: u16,
    white_y: u16,
) {
    let Some(rect) = key_rect(note, layout.area.x + ARROW_CELLS) else {
        return;
    };
    let color = LANE_COLORS
        .iter()
        .find(|(candidate, _)| *candidate == lane)
        .map_or(Color::White, |(_, color)| *color);
    let style = if echo {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default().fg(color).add_modifier(Modifier::BOLD)
    };
    let y = if rect.sharp { sharp_y } else { white_y };
    put(buffer, rect.x, y, "●", style);
}
