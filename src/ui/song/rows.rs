//! Song-page table rows: the pool and arrangement cells derived from the song.

use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::song::{Pattern, Song};

use super::super::format::layout_text;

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
        rows.push(vec![
            format!("{:02}", index + 1),
            pattern.name.clone(),
            uses.to_string(),
            layout_label(pattern.layout, song.generator.layout),
            chord,
            progression,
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
