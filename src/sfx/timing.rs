//! Exact row-to-seconds timing plan for grid-synced SFX playback and status.
//!
//! Row durations use Pyxel's rounded tempo-to-clocks-per-tick conversion and
//! integer tick arithmetic; a single voice's later `T` row command creates a
//! piecewise tempo change from that row onward.

use super::grid::SfxGrid;
use super::mml::command::{AUDIO_CLOCK_RATE, bpm_to_clocks_per_tick};
use super::mml::snippet::snippet_tempo;

/// Row timing table for the current synced grid, in exact audio clocks.
#[derive(Debug, Clone, PartialEq)]
pub struct SfxTimingPlan {
    row_ticks: u32,
    rows: usize,
    initial_tempo: u32,
    /// Per row start clock (`rows + 1` entries; the last is total clocks).
    start_clocks: Vec<u64>,
    /// Effective tempo at the start of each row.
    tempos: Vec<u32>,
}

impl SfxTimingPlan {
    /// Build the plan from a synced grid.
    pub(crate) fn from_grid(grid: &SfxGrid) -> Self {
        let rows = grid.timed_rows();
        let mut start_clocks = Vec::with_capacity(rows + 1);
        start_clocks.push(0);
        let mut tempos = Vec::with_capacity(rows);
        let mut clocks: u64 = 0;
        let mut tempo = grid.tempo;
        for row in 0..rows {
            for voice in &grid.voices {
                if let Some(command) = voice.commands.get(row) {
                    if let Ok(Some(bpm)) = snippet_tempo(command) {
                        tempo = bpm;
                    }
                }
            }
            tempos.push(tempo);
            let clocks_per_tick = u64::from(bpm_to_clocks_per_tick(tempo));
            clocks =
                clocks.saturating_add(u64::from(grid.row_ticks).saturating_mul(clocks_per_tick));
            start_clocks.push(clocks);
        }
        Self {
            row_ticks: grid.row_ticks,
            rows,
            initial_tempo: grid.tempo,
            start_clocks,
            tempos,
        }
    }

    /// Timed rows in the document.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Ticks per grid row.
    pub fn row_ticks(&self) -> u32 {
        self.row_ticks
    }

    /// Start time of `row` in seconds (clamped to the plan's end).
    pub fn row_start_seconds(&self, row: usize) -> f64 {
        let clocks = self.start_clocks[self.clamped_row(row)];
        clocks as f64 / f64::from(AUDIO_CLOCK_RATE)
    }

    /// End time of `row` in seconds (clamped to the plan's end).
    pub fn row_end_seconds(&self, row: usize) -> f64 {
        let clocks = self.start_clocks[self.clamped_row(row).saturating_add(1).min(self.rows)];
        clocks as f64 / f64::from(AUDIO_CLOCK_RATE)
    }

    /// Total timed duration in seconds.
    pub fn total_seconds(&self) -> f64 {
        let clocks = *self.start_clocks.last().unwrap_or(&0);
        clocks as f64 / f64::from(AUDIO_CLOCK_RATE)
    }

    /// Effective tempo in BPM at `row` (clamped to the last row's tempo).
    pub fn tempo_at_row(&self, row: usize) -> u32 {
        if self.tempos.is_empty() {
            return self.initial_tempo;
        }
        self.tempos[row.min(self.rows - 1)]
    }

    /// Row containing `seconds` from the sound start (clamped to the last
    /// valid row; `0` for an empty plan).
    pub fn seconds_to_row(&self, seconds: f64) -> usize {
        if self.rows == 0 {
            return 0;
        }
        let clocks = if seconds.is_finite() && seconds > 0.0 {
            seconds * f64::from(AUDIO_CLOCK_RATE)
        } else {
            0.0
        };
        let mut row = 0usize;
        while row + 1 < self.rows && clocks >= self.start_clocks[row + 1] as f64 {
            row += 1;
        }
        row
    }

    fn clamped_row(&self, row: usize) -> usize {
        row.min(self.rows)
    }
}
