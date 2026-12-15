//! Chord-span tiling: the song-wide span list and the one-bar pattern contexts.
//!
//! A span spec is one resolved progression entry: its absolute location, mask, root and
//! the flat index of the entry it repeats (in the same cycle). The generated chord list
//! is rebuilt from the specs whenever `set_chord_lists` runs in the source.

use crate::model::chord::{Chord, ChordMask, ChordSpan};

use super::GeneratorError;

/// One resolved progression entry. `repeat` indexes the flat spec list.
#[derive(Debug, Clone)]
pub(crate) struct SpanSpec {
    /// Absolute step location in the generated song (or inside the one bar).
    pub loc: usize,
    pub notes: ChordMask,
    /// Explicit root override, `None` when the mask derives it.
    pub base: Option<u8>,
    pub repeat: Option<usize>,
    /// Zero-based index of the progression entry that produced this spec, for
    /// whole-song provenance. `None` for specs built from a pattern's stored
    /// spans, which carry no progression entry of their own.
    pub entry_index: Option<usize>,
}

impl SpanSpec {
    fn notes(loc: usize, mask: ChordMask, base: Option<u8>, entry_index: Option<usize>) -> Self {
        Self {
            loc,
            notes: mask,
            base,
            repeat: None,
            entry_index,
        }
    }
}

/// Tile the progression across the whole song.
///
/// Each cycle places its entries at `c * progression.bars * 16 + entry.loc`. The first
/// span back-fills the song start only; later cycles begin at their own first entry, so a
/// cycle's last span extends to the next cycle's first entry. Entries at or past the song
/// end are dropped.
pub(crate) fn song_span_specs(
    progression: &Chord,
    total_len: usize,
) -> Result<Vec<SpanSpec>, GeneratorError> {
    if progression.entries.is_empty() {
        return Err(GeneratorError::EmptyProgression);
    }
    let cycle = usize::from(progression.bars) * 16;
    if cycle == 0 {
        return Err(GeneratorError::EmptyProgression);
    }

    let mut specs: Vec<SpanSpec> = Vec::new();
    let mut cycle_start = 0usize;
    while cycle_start < total_len {
        // Entry index -> spec index for this cycle, used by `repeat` in the same cycle.
        let mut placed: Vec<Option<usize>> = vec![None; progression.entries.len()];
        for (entry_index, entry) in progression.entries.iter().enumerate() {
            let mut loc = cycle_start + usize::from(entry.loc);
            if loc >= total_len {
                continue;
            }
            if cycle_start == 0 && entry_index == 0 && usize::from(entry.loc) > 0 {
                // The source's `get_chord` fallback: the first entry covers step 0.
                loc = 0;
            }
            let spec_index = specs.len();
            placed[entry_index] = Some(spec_index);
            let spec = if let Some(target) = entry.repeat {
                let target_index = *placed
                    .get(target)
                    .and_then(Option::as_ref)
                    .ok_or(GeneratorError::NoEntry(progression.id, target))?;
                SpanSpec {
                    loc,
                    notes: specs[target_index].notes,
                    base: specs[target_index].base,
                    repeat: Some(target_index),
                    entry_index: Some(entry_index),
                }
            } else {
                let mask = entry
                    .notes
                    .ok_or(GeneratorError::NoEntry(progression.id, entry_index))?;
                SpanSpec::notes(loc, mask, entry.base, Some(entry_index))
            };
            specs.push(spec);
        }
        cycle_start += cycle;
    }
    if specs.is_empty() {
        return Err(GeneratorError::EmptyProgression);
    }
    Ok(specs)
}

/// One-bar specs straight from a pattern's stored spans. Stored spans are already
/// resolved, so a `repeat` is never re-resolved here.
pub(crate) fn pattern_span_specs(spans: &[ChordSpan]) -> Vec<SpanSpec> {
    spans
        .iter()
        .map(|span| SpanSpec::notes(usize::from(span.loc), span.notes, span.base, None))
        .collect()
}

/// A single span for the selected progression entry, resolving a `repeat` target.
pub(crate) fn entry_span_specs(
    progression: &Chord,
    entry_index: usize,
) -> Result<Vec<SpanSpec>, GeneratorError> {
    let entry = progression
        .entries
        .get(entry_index)
        .ok_or(GeneratorError::NoEntry(progression.id, entry_index))?;
    let mut mask = entry.notes;
    let mut base = entry.base;
    let mut target = entry.repeat;
    let mut guard = 0usize;
    while let Some(index) = target {
        guard += 1;
        if guard > progression.entries.len() {
            return Err(GeneratorError::NoEntry(progression.id, index));
        }
        let resolved = progression
            .entries
            .get(index)
            .ok_or(GeneratorError::NoEntry(progression.id, index))?;
        mask = resolved.notes;
        base = resolved.base;
        target = resolved.repeat;
    }
    let mask = mask.ok_or(GeneratorError::NoEntry(progression.id, entry_index))?;
    Ok(vec![SpanSpec::notes(0, mask, base, Some(entry_index))])
}
