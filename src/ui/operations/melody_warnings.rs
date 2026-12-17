//! Shared melody-lane statistics and warnings.
//!
//! Generation and analysis both count only stored melody pitch notes (holds
//! and rests are not onsets) and speak one warning dialect. The shipped
//! generation contract keeps its three rules; `analyze_song` additionally
//! applies a fourth, lowest-precedence concentrated-onsets rule.

use crate::model::note::LaneNote;
use crate::model::song::Pattern;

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
