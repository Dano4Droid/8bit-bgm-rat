//! The side-effect-free `analyze_song` read: one call answering whether a
//! song is worth arranging. It reports the shared duration object (or `null`
//! when unmeasurable), per-pattern decoded chords, melody counts/pitches and
//! warnings, per-slot drum-fill provenance, and the loop-seam finding.

use crate::model::chord::ChordSpan;
use crate::model::chord_symbol::{chord_symbol, lowest_span_chord};
use crate::model::ids::PatternId;
use crate::model::song::{Pattern, RowChoice, Song};

use super::super::app::App;
use super::outputs::OperationOutput;
use super::song_duration::{self, SongDurationFacts};
use super::support::open_song;
use super::types::OperationError;
use crate::model::melody::{analysis_warning, melody_stats};

/// One pool pattern's diagnostics, in pool order.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzedPattern {
    pub id: PatternId,
    pub name: String,
    /// The decoded symbol of the lowest stored chord span, or `None`.
    pub chord: Option<String>,
    pub melody_onsets: usize,
    pub melody_pitches: Vec<u8>,
    pub warnings: Vec<String>,
}

/// One arrangement slot's diagnostics, in slot order.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalyzedSlot {
    pub slot: usize,
    pub pattern_id: PatternId,
    pub name: String,
    pub drum_fill: bool,
}

/// The loop-seam finding for a looping song whose seam chords match.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopSeam {
    pub from_slot: usize,
    pub to_slot: usize,
    pub warning: String,
}

/// The four sections of an `analyze_song` result.
#[derive(Debug, Clone, PartialEq)]
pub struct SongAnalysis {
    pub duration: Option<SongDurationFacts>,
    pub patterns: Vec<AnalyzedPattern>,
    pub arrangement: Vec<AnalyzedSlot>,
    pub loop_seam: Option<LoopSeam>,
}

/// Analyze the open song. Side-effect free: no snapshot, dirty mark, summary
/// or chat-history entry; no open song answers `not_found`.
pub(crate) fn analyze_song(app: &App) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    Ok(OperationOutput::SongAnalyzed(app.cached_analysis(song)))
}

/// The live analysis of the open song, `None` without one: what the `w`
/// warnings popup reads. Cached per document revision through the same rules
/// the `analyze_song` read reports, so GUI and API never contradict each other
/// and every committed edit refreshes it.
pub(crate) fn live_analysis(app: &App) -> Option<SongAnalysis> {
    let song = app.song.as_ref()?;
    Some(app.cached_analysis(song))
}

/// The `loop seam: {warning}` line both the Song header and the `w` popup
/// render, so the two surfaces cannot drift apart.
pub(crate) fn seam_line(seam: &LoopSeam) -> String {
    format!("loop seam: {}", seam.warning)
}

/// The open song's analysis under the same visibility as the structured
/// result: the GUI reads it for its warning surfaces. Test-only fresh
/// reference over the same pure rules the cache wraps.
#[cfg(test)]
pub(crate) fn analyze(song: &Song, duration: Option<SongDurationFacts>) -> SongAnalysis {
    let patterns = analyze_patterns(song);
    analyze_with_patterns(song, duration, patterns)
}

/// The compile-free per-pattern diagnostics, in pool order.
pub(crate) fn analyze_patterns(song: &Song) -> Vec<AnalyzedPattern> {
    song.patterns
        .iter()
        .map(|pattern| {
            let stats = melody_stats(pattern);
            let warning = analysis_warning(pattern, &stats);
            AnalyzedPattern {
                id: pattern.id,
                name: pattern.name.clone(),
                chord: lowest_span_chord(&pattern.chord_spans),
                melody_onsets: stats.onsets,
                melody_pitches: stats.pitches,
                warnings: warning.into_iter().collect(),
            }
        })
        .collect()
}

/// The full analysis using already computed per-pattern diagnostics.
pub(crate) fn analyze_with_patterns(
    song: &Song,
    duration: Option<SongDurationFacts>,
    patterns: Vec<AnalyzedPattern>,
) -> SongAnalysis {
    let arrangement = song
        .arrangement
        .iter()
        .enumerate()
        .map(|(slot, pattern_id)| {
            let pattern = song.pattern(*pattern_id);
            AnalyzedSlot {
                slot,
                pattern_id: *pattern_id,
                name: pattern.map_or_else(String::new, |pattern| pattern.name.clone()),
                drum_fill: pattern.is_some_and(has_baked_drum_fill),
            }
        })
        .collect();
    SongAnalysis {
        duration,
        patterns,
        arrangement,
        loop_seam: loop_seam(song),
    }
}

fn first_span(pattern: &Pattern) -> Option<&ChordSpan> {
    pattern.chord_spans.iter().min_by_key(|span| span.loc)
}

fn last_span(pattern: &Pattern) -> Option<&ChordSpan> {
    pattern.chord_spans.iter().max_by_key(|span| span.loc)
}

/// The final drum row was baked only when the stored origin chose it and the
/// generation layout that produced those steps activated the drum lane.
fn has_baked_drum_fill(pattern: &Pattern) -> bool {
    pattern
        .origin
        .as_ref()
        .is_some_and(|origin| origin.drums_row == RowChoice::Final && origin.params.layout.drums)
}

/// The compile-free loop-seam finding: depends only on looping, the valid
/// play range, and the boundary patterns' last/first chord spans.
pub(crate) fn loop_seam(song: &Song) -> Option<LoopSeam> {
    if !song.playback.looping {
        return None;
    }
    let (play_start, play_end) = song_duration::play_range(song)?;
    let from = song.pattern(*song.arrangement.get(play_end)?)?;
    let to = song.pattern(*song.arrangement.get(play_start)?)?;
    let from_chord = decode_span(last_span(from)?);
    let to_chord = decode_span(first_span(to)?);
    (from_chord == to_chord).then(|| LoopSeam {
        from_slot: play_end,
        to_slot: play_start,
        warning: format!("same chord ({from_chord}) across loop seam"),
    })
}

fn decode_span(span: &ChordSpan) -> String {
    chord_symbol(span.notes, span.base)
}
