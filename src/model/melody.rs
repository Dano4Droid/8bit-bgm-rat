//! Shared melody-lane statistics and warnings, plus the whole-candidate
//! lane facts regeneration operations report.
//!
//! Generation and analysis both count only stored melody pitch notes (holds
//! and rests are not onsets) and speak one warning dialect. The shipped
//! generation contract keeps its three rules; `analyze_song` additionally
//! applies a fourth, lowest-precedence concentrated-onsets rule. The
//! candidate facts count every lane by the same rule a melody onset uses:
//! a stored pitch or drum key counts, holds and rests do not.

use crate::model::note::LaneNote;
use crate::model::song::Pattern;
use crate::model::step::Lane;

/// The melody facts shared by warnings and analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MelodyStats {
    /// Number of stored melody pitch notes.
    pub onsets: usize,
    /// Sorted distinct MIDI pitches of those onsets.
    pub pitches: Vec<u8>,
    /// Whether every onset falls in steps 0..=4 (vacuously true when empty).
    pub all_early: bool,
}

/// Whether a stored lane cell is an onset: a pitch or a drum key; holds and
/// rests are not. One rule for every lane, matching how the pattern stats
/// view counts lanes (non-null, non-`-1` notes).
fn is_onset(note: LaneNote) -> bool {
    matches!(note, LaneNote::Pitch(_) | LaneNote::DrumKey(_))
}

/// Count one lane's stored onsets: [`is_onset`] cells only.
pub(crate) fn lane_onsets(pattern: &Pattern, lane: Lane) -> usize {
    pattern
        .steps
        .iter()
        .filter(|step| is_onset(step.lane(lane).note))
        .count()
}

/// The whole-candidate facts the regeneration operations report: the melody
/// stats, the other counted lanes, and the melody warnings. A dry-run preview
/// carries one of these; the commit of the same seed echoes the identical
/// object, so preview numbers always describe what commit wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateStats {
    /// Number of stored melody pitch notes.
    pub melody_onsets: usize,
    /// Sorted distinct MIDI pitches of those onsets.
    pub melody_pitches: Vec<u8>,
    /// Stored bass onsets (pitch or drum key cells).
    pub bass_onsets: usize,
    /// Stored sub onsets.
    pub sub_onsets: usize,
    /// Stored drums onsets.
    pub drum_onsets: usize,
    /// The shipped three melody rules, melody-only, on this pattern.
    pub warnings: Vec<String>,
}

/// Collect the candidate facts from one post-freeze pattern. Counts read the
/// final candidate (frozen lanes count as stored, overridden rows as
/// overridden), and the reverb lane is deliberately excluded.
pub(crate) fn candidate_stats(pattern: &Pattern) -> CandidateStats {
    let stats = melody_stats(pattern);
    CandidateStats {
        melody_onsets: stats.onsets,
        melody_pitches: stats.pitches,
        bass_onsets: lane_onsets(pattern, Lane::Bass),
        sub_onsets: lane_onsets(pattern, Lane::Sub),
        drum_onsets: lane_onsets(pattern, Lane::Drums),
        warnings: melody_warnings(std::slice::from_ref(pattern)),
    }
}

/// Count the stored melody pitch notes and collect their sorted distinct pitches.
pub(crate) fn melody_stats(pattern: &Pattern) -> MelodyStats {
    let mut onsets = 0_usize;
    let mut pitches = Vec::new();
    let mut all_early = true;
    for (step, cell) in pattern.steps.iter().enumerate() {
        if let LaneNote::Pitch(pitch) = cell.melody.note {
            onsets += 1;
            if step > 4 {
                all_early = false;
            }
            if !pitches.contains(&pitch) {
                pitches.push(pitch);
            }
        }
    }
    pitches.sort_unstable();
    MelodyStats {
        onsets,
        pitches,
        all_early,
    }
}

fn label(pattern: &Pattern) -> String {
    format!("pattern {} ({})", pattern.id, pattern.name)
}

/// The shipped three-rule warning (empty > single-pitch > sparse).
fn shipped_warning(pattern: &Pattern, stats: &MelodyStats) -> Option<String> {
    let label = label(pattern);
    if stats.onsets == 0 {
        Some(format!("{label}: melody lane empty"))
    } else if stats.pitches.len() == 1 {
        Some(format!("{label}: single-pitch melody"))
    } else if stats.onsets <= 3 {
        Some(format!("{label}: sparse melody ({} onsets)", stats.onsets))
    } else {
        None
    }
}

/// The generation warning: the shipped three rules only.
pub(crate) fn melody_warning(pattern: &Pattern) -> Option<String> {
    shipped_warning(pattern, &melody_stats(pattern))
}

/// The analysis warning: the shipped three rules plus the concentrated-onsets
/// category for otherwise-healthy melodies whose onsets all fall in steps 0-4.
pub(crate) fn analysis_warning(pattern: &Pattern, stats: &MelodyStats) -> Option<String> {
    // A `None` from the shipped rules already means >= 4 onsets over >= 2
    // pitches; the extra category only asks whether they all land early.
    shipped_warning(pattern, stats).or_else(|| {
        stats.all_early.then(|| {
            format!(
                "{}: concentrated melody (all onsets in steps 0-4)",
                label(pattern)
            )
        })
    })
}

/// Melody warnings for `patterns`: at most one per pattern, in order.
pub(crate) fn melody_warnings(patterns: &[Pattern]) -> Vec<String> {
    patterns.iter().filter_map(melody_warning).collect()
}
