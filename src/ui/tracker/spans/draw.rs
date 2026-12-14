//! Span-editor rendering: the span list, the three source fields and the footer.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::model::chord::ChordSpan;

use super::super::super::app::App;
use super::super::{chord_label, dim, popup_area};
use super::{FOOTER, SpanEditor, SpanFocus, editor, source, state_mut};

/// The scroll offset keeping a span-row focus in view, minimally moved;
/// a field focus never moves it for the highlight.
fn adjusted_scroll(editor: &SpanEditor, span_count: usize, viewport: usize) -> usize {
    if span_count == 0 || viewport == 0 {
        return 0;
    }
    let max_scroll = span_count.saturating_sub(viewport);
    let mut scroll = editor.scroll.min(max_scroll);
    if let SpanFocus::Span(index) = editor.focus {
        let index = index.min(span_count - 1);
        if index < scroll {
            scroll = index;
        } else if index >= scroll + viewport {
            scroll = index - viewport + 1;
        }
    }
    scroll
}

pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(editor) = editor(app) else {
        return;
    };
    let (span_texts, chord_text, entry_text) = {
        let Some(song) = app.song.as_ref() else {
            return;
        };
        let Some(tracker) = app.tracker.as_ref() else {
            return;
        };
        let Some(pattern) = song.pattern(tracker.pattern_id) else {
            return;
        };
        let span_texts: Vec<String> = pattern
            .chord_spans
            .iter()
            .map(|span| format!("step {} {}", span.loc, chord_label(span)))
            .collect();
        let progression = song.libraries.chords.get(editor.chord_index);
        let chord_text = progression.map_or_else(
            || "chord -".to_owned(),
            |chord| format!("chord {} {}", chord.id, chord.name),
        );
        let entry_text = progression
            .and_then(|chord| chord.entries.get(editor.entry))
            .map_or_else(
                || format!("entry {} - -", editor.entry + 1),
                |entry| {
                    let root = source(app, &editor).map_or_else(
                        || "-".to_owned(),
                        |(mask, base)| {
                            chord_label(&ChordSpan {
                                loc: 0,
                                notes: mask,
                                base,
                            })
                        },
                    );
                    format!(
                        "entry {} {}.{} {}",
                        editor.entry + 1,
                        entry.loc / 16 + 1,
                        entry.loc % 16,
                        root
                    )
                },
            );
        (span_texts, chord_text, entry_text)
    };
    let span_count = span_texts.len();
    let list_rows = if span_count == 0 { 1 } else { span_count };
    let width = span_texts
        .iter()
        .chain([&chord_text, &entry_text])
        .map(|text| text.chars().count() + 2)
        .chain([
            format!("step {}", editor.step).chars().count() + 2,
            FOOTER.chars().count(),
        ])
        .max()
        .unwrap_or(0) as u16;
    let panel = popup_area(area, width, (list_rows + 4) as u16);
    let viewport = panel.height.saturating_sub(4) as usize;
    let scroll = adjusted_scroll(&editor, span_count, viewport);
    if scroll != editor.scroll
        && let Some(state) = app
            .tracker
            .as_mut()
            .and_then(|tracker| tracker.spans.as_mut())
    {
        state.scroll = scroll;
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    if span_count == 0 {
        lines.push(Line::from(dim("no spans")));
    } else {
        let highlight = editor.highlight.min(span_count - 1);
        for (index, text) in span_texts.iter().enumerate().skip(scroll).take(viewport) {
            let focused = editor.focus == SpanFocus::Span(index);
            let marker = if focused {
                '>'
            } else if index == highlight {
                '*'
            } else {
                ' '
            };
            let mut line = Line::from(format!("{marker} {text}"));
            if focused {
                line = line.style(Style::default().add_modifier(Modifier::REVERSED));
            }
            lines.push(line);
        }
    }
    for (label, focused) in [
        (chord_text, editor.focus == SpanFocus::Chord),
        (entry_text, editor.focus == SpanFocus::Entry),
        (
            format!("step {}", editor.step),
            editor.focus == SpanFocus::Step,
        ),
    ] {
        let mut line = Line::from(format!("{} {label}", if focused { '>' } else { ' ' }));
        if focused {
            line = line.style(Style::default().add_modifier(Modifier::REVERSED));
        }
        lines.push(line);
    }
    lines.push(Line::from(dim(FOOTER)));
    super::super::clear(frame, panel);
    frame.render_widget(Paragraph::new(lines), panel);
}
