//! The regeneration overlay's state: fixed target, form, cursor, last inline
//! error and the latest preview/commit result block.

use crate::model::ids::PatternId;
use crate::model::melody::CandidateStats;

use super::form::{RegenerationForm, RegenerationTarget, Row};

/// Which surface opened the overlay. Only a Tracker-originated overlay stores
/// its form into the Tracker's retained settings on close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegenerationOrigin {
    Song,
    Tracker,
}

/// A Tracker pattern's retained form: the last values entered in its
/// Regeneration overlay, reused by `Ctrl+E` and the quick regenerate keys
/// while that pattern stays open.
#[derive(Debug, Clone)]
pub(crate) struct RetainedRegeneration {
    pub pattern_id: PatternId,
    pub form: RegenerationForm,
}

/// The latest preview or commit result block, replaced by the next action and
/// cleared by any field edit.
#[derive(Debug, Clone)]
pub(crate) struct RegenerationResult {
    pub header: String,
    pub candidate: CandidateStats,
}

impl RegenerationResult {
    /// The rendered block lines: header plus the candidate stat/warning lines.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.header.clone()];
        let pitches = if self.candidate.melody_pitches.is_empty() {
            "none".to_owned()
        } else {
            self.candidate
                .melody_pitches
                .iter()
                .map(|pitch| pitch.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let warnings = if self.candidate.warnings.is_empty() {
            "none".to_owned()
        } else {
            self.candidate.warnings.join("; ")
        };
        lines.push(format!(
            "melody {} onsets  pitches {}",
            self.candidate.melody_onsets, pitches
        ));
        lines.push(format!("bass {} onsets", self.candidate.bass_onsets));
        lines.push(format!("sub {} onsets", self.candidate.sub_onsets));
        lines.push(format!("drums {} onsets", self.candidate.drum_onsets));
        lines.push(format!("warnings: {warnings}"));
        lines
    }
}

/// The open overlay's state: fixed target, form, cursor row, scroll window,
/// last inline error and last result block.
#[derive(Debug, Clone)]
pub(crate) struct RegenerationState {
    pub target: RegenerationTarget,
    pub origin: RegenerationOrigin,
    pub form: RegenerationForm,
    pub row: usize,
    pub scroll: usize,
    pub error: Option<String>,
    pub result: Option<RegenerationResult>,
}

impl RegenerationState {
    pub(super) fn new(target: RegenerationTarget, origin: RegenerationOrigin) -> Self {
        Self {
            target,
            origin,
            form: RegenerationForm::default(),
            row: 0,
            scroll: 0,
            error: None,
            result: None,
        }
    }

    /// Every row the overlay shows, in display order.
    pub fn rows(&self) -> &'static [Row] {
        Row::all()
    }

    /// The row under the cursor.
    pub fn current(&self) -> Row {
        let rows = self.rows();
        rows[self.row.min(rows.len().saturating_sub(1))]
    }

    pub(super) fn clear_feedback(&mut self) {
        self.error = None;
        self.result = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_lines_join_pitches_and_semicolon_warnings_with_none_fallbacks() {
        let result = RegenerationResult {
            header: "Preview — seed 9".to_owned(),
            candidate: CandidateStats {
                melody_onsets: 2,
                melody_pitches: vec![30, 33],
                bass_onsets: 1,
                sub_onsets: 0,
                drum_onsets: 4,
                warnings: vec!["first warning".to_owned(), "second warning".to_owned()],
            },
        };
        assert_eq!(
            result.lines(),
            vec![
                "Preview — seed 9",
                "melody 2 onsets  pitches 30,33",
                "bass 1 onsets",
                "sub 0 onsets",
                "drums 4 onsets",
                "warnings: first warning; second warning",
            ]
        );
        let clean = RegenerationResult {
            header: "Committed — x".to_owned(),
            candidate: CandidateStats {
                melody_onsets: 0,
                melody_pitches: Vec::new(),
                bass_onsets: 0,
                sub_onsets: 0,
                drum_onsets: 0,
                warnings: Vec::new(),
            },
        };
        assert_eq!(clean.lines()[1], "melody 0 onsets  pitches none");
        assert_eq!(clean.lines()[5], "warnings: none");
    }
}
