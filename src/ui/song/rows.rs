//! Song-page table rows and pool columns: the pool and arrangement cells derived
//! from the song, and the pool pane's width budget.

use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::melody::{analysis_warning, melody_stats};
use crate::model::song::{Pattern, Song};

use super::super::format::layout_text;
use super::super::widgets::Column;

/// The pool columns budgeted to the pool pane's inner width.
///
/// Full widths total 82; below that the deficit comes from progression,
/// then name, layout and label, each down to its floor, so the columns fit
/// exactly until the floors (42) are reached.
pub(crate) fn pool_columns(inner_width: u16) -> [Column; 7] {
    let (mut label, mut name, mut layout, mut progression) = (6, 20, 16, 24);
    let mut deficit = 82u16.saturating_sub(inner_width);
    for (width, floor) in [
        (&mut progression, 6),
        (&mut name, 8),
        (&mut layout, 9),
        (&mut label, 3),
    ] {
        let take = deficit.min(*width - floor);
        *width -= take;
        deficit -= take;
    }
    [
        Column::new("label", label),
        Column::new("name", name),
        Column::new("uses", 5),
        Column::new("layout", layout),
        Column::new("chord", 5),
        Column::new("progression", progression),
        Column::new("spans", 6),
    ]
}

fn layout_label(layout: Option<Layout>, default: Layout) -> String {
    layout_text(layout.unwrap_or(default))
}

pub(crate) fn pool_rows(song: &Song) -> (Vec<Vec<String>>, Vec<PatternId>) {
    let mut rows = Vec::new();
    let mut ids = Vec::new();
    for (index, pattern) in song.patterns.iter().enumerate() {
        let uses = song
            .arrangement
            .iter()
            .filter(|id| **id == pattern.id)
            .count();
        let (chord, progression) = provenance_cells(song, pattern);
        let spans = match pattern.chord_spans.len() {
            0 => "-".to_owned(),
            count => count.to_string(),
        };
        // The inline warning marker comes from the shared analysis rule, the
        // same text the `w` popup's Analysis section lists, so a row can
        // never carry a marker the analysis would not report.
        let warned = analysis_warning(pattern, &melody_stats(pattern)).is_some();
        let label = if warned {
            format!("{:02}!", index + 1)
        } else {
            format!("{:02}", index + 1)
        };
        rows.push(vec![
            label,
            pattern.name.clone(),
            uses.to_string(),
            layout_label(pattern.layout, song.generator.layout),
            chord,
            progression,
            spans,
        ]);
        ids.push(pattern.id);
    }
    (rows, ids)
}

/// The `chord` and `progression` cells: the origin's progression id and resolved name.
///
/// A hand-made pattern, or an origin naming a progression the library no longer holds,
/// shows `-` in both cells.
fn provenance_cells(song: &Song, pattern: &Pattern) -> (String, String) {
    let Some(origin) = pattern.origin.as_ref() else {
        return ("-".to_owned(), "-".to_owned());
    };
    let chord = origin.params.chord;
    match song.libraries.chord(chord) {
        Some(progression) => (chord.to_string(), progression.name.clone()),
        None => ("-".to_owned(), "-".to_owned()),
    }
}

pub(crate) fn arrangement_rows(song: &Song) -> Vec<Vec<String>> {
    song.arrangement
        .iter()
        .enumerate()
        .map(|(slot, id)| {
            let index = song
                .patterns
                .iter()
                .position(|pattern| pattern.id == *id)
                .unwrap_or(0);
            let pattern = song.pattern(*id);
            let uses = song
                .arrangement
                .iter()
                .filter(|candidate| *candidate == id)
                .count();
            vec![
                format!("{slot:02}"),
                format!("{:02}", index + 1),
                pattern.map_or("MISSING".to_owned(), |pattern| pattern.name.clone()),
                uses.to_string(),
                pattern.map_or("-".to_owned(), |pattern| {
                    layout_label(pattern.layout, song.generator.layout)
                }),
            ]
        })
        .collect()
}
