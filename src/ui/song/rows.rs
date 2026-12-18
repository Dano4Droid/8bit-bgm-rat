//! Song-page table rows and pool columns: the pool and arrangement cells derived
//! from the song, and the pool pane's width budget.

use std::collections::HashMap;

use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::song::{Pattern, Song};

use super::super::format::layout_text;
use super::super::operations::song_analysis::AnalyzedPattern;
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

/// The Song page's derived rows and lookup/count maps for one document
/// revision.
///
/// The rows are built once from the song and its per-pattern diagnostics;
/// selection, destination and use-count lookups read the maps instead of
/// scanning the pool or arrangement again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SongRows {
    pub(crate) pool_rows: Vec<Vec<String>>,
    pub(crate) arrangement_rows: Vec<Vec<String>>,
    pub(crate) pool_ids: Vec<PatternId>,
    pattern_index: HashMap<PatternId, usize>,
    slot_pattern_index: Vec<Option<usize>>,
    use_counts: HashMap<PatternId, usize>,
}

impl SongRows {
    /// The pool index for the selected id, falling back to the first row.
    pub(crate) fn pool_selection_index(&self, selection: Option<PatternId>) -> Option<usize> {
        selection
            .and_then(|id| self.pattern_index(id))
            .or_else(|| (!self.pool_ids.is_empty()).then_some(0))
    }

    /// The pool pattern id at `index`.
    pub(crate) fn pool_id(&self, index: usize) -> Option<PatternId> {
        self.pool_ids.get(index).copied()
    }

    /// The first pool index holding `id`.
    pub(crate) fn pattern_index(&self, id: PatternId) -> Option<usize> {
        self.pattern_index.get(&id).copied()
    }

    /// How many arrangement slots reference `id`.
    pub(crate) fn uses(&self, id: PatternId) -> usize {
        self.use_counts.get(&id).copied().unwrap_or(0)
    }

    /// The destination pool index for the arrangement slot, `None` for a
    /// missing slot or an unknown pattern reference.
    pub(crate) fn slot_pattern_index(&self, slot: usize) -> Option<usize> {
        self.slot_pattern_index.get(slot).copied().flatten()
    }
}

/// Derive the rows and maps from the song and its per-pattern diagnostics.
pub(crate) fn derive_rows(song: &Song, diagnostics: &[AnalyzedPattern]) -> SongRows {
    let mut pattern_index = HashMap::with_capacity(song.patterns.len());
    for (index, pattern) in song.patterns.iter().enumerate() {
        pattern_index.entry(pattern.id).or_insert(index);
    }
    let mut use_counts = HashMap::new();
    for id in &song.arrangement {
        *use_counts.entry(*id).or_insert(0) += 1;
    }
    let slot_pattern_index: Vec<Option<usize>> = song
        .arrangement
        .iter()
        .map(|id| pattern_index.get(id).copied())
        .collect();

    let mut pool_rows = Vec::with_capacity(song.patterns.len());
    let mut pool_ids = Vec::with_capacity(song.patterns.len());
    for (index, pattern) in song.patterns.iter().enumerate() {
        let uses = use_counts.get(&pattern.id).copied().unwrap_or(0);
        let (chord, progression) = provenance_cells(song, pattern);
        let spans = match pattern.chord_spans.len() {
            0 => "-".to_owned(),
            count => count.to_string(),
        };
        // The inline warning marker comes from the shared per-pattern
        // diagnostics, the same text the `w` popup's Analysis section lists,
        // so a row can never carry a marker the analysis would not report.
        let warned = diagnostics
            .get(index)
            .is_some_and(|diagnostics| !diagnostics.warnings.is_empty());
        let label = if warned {
            format!("{:02}!", index + 1)
        } else {
            format!("{:02}", index + 1)
        };
        pool_rows.push(vec![
            label,
            pattern.name.clone(),
            uses.to_string(),
            layout_label(pattern.layout, song.generator.layout),
            chord,
            progression,
            spans,
        ]);
        pool_ids.push(pattern.id);
    }

    let arrangement_rows = song
        .arrangement
        .iter()
        .enumerate()
        .map(|(slot, id)| {
            let destination = slot_pattern_index[slot];
            let pattern = destination.and_then(|index| song.patterns.get(index));
            let index = destination.unwrap_or(0);
            let uses = use_counts.get(id).copied().unwrap_or(0);
            vec![
                format!("{slot:02}"),
                format!("{:02}", index + 1),
                pattern.map_or_else(|| "MISSING".to_owned(), |pattern| pattern.name.clone()),
                uses.to_string(),
                pattern.map_or_else(
                    || "-".to_owned(),
                    |pattern| layout_label(pattern.layout, song.generator.layout),
                ),
            ]
        })
        .collect();

    SongRows {
        pool_rows,
        arrangement_rows,
        pool_ids,
        pattern_index,
        slot_pattern_index,
        use_counts,
    }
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

/// Freshly derive the Song page rows and maps without the revision cache.
/// Test-only reference over the same pure derivation the cache wraps.
#[cfg(test)]
pub(crate) fn fresh_rows(song: &Song) -> SongRows {
    let diagnostics = super::super::operations::song_analysis::analyze_patterns(song);
    derive_rows(song, &diagnostics)
}

/// The fresh pool cells and their pattern ids, for direct callers/tests.
#[cfg(test)]
pub(crate) fn pool_rows(song: &Song) -> (Vec<Vec<String>>, Vec<PatternId>) {
    let rows = fresh_rows(song);
    (rows.pool_rows, rows.pool_ids)
}
