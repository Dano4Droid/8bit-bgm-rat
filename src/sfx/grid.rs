//! The SFX tracker grid: a derived projection of one to four voices.
//!
//! A timed voice has a row timeline of at least one row; an eventless voice
//! has no timed rows and keeps state commands in its virtual end tail.

/// One note cell state: absolute written Pyxel pitch 0..=132, a rest, or hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridCell {
    Note(u8),
    Rest,
    Hold,
}

/// One voice's grid rows: note cells, per-row command snippets and end tail.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GridVoice {
    /// Timed row cells; empty for an eventless voice.
    pub cells: Vec<GridCell>,
    /// Command snippet per timed row (same length as `cells`).
    pub commands: Vec<String>,
    /// State commands after the final event (or all commands when eventless).
    pub tail: String,
}

impl GridVoice {
    /// An eventless voice: no timed rows and no state commands.
    pub fn eventless() -> Self {
        Self::default()
    }

    /// Whether this voice has a timed row timeline.
    pub fn is_timed(&self) -> bool {
        !self.cells.is_empty()
    }

    /// Number of timed rows `L_v` (0 for an eventless voice).
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether the voice has no timed rows and no state commands.
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.tail.trim().is_empty()
    }
}

/// Whole-document SFX grid state, atomically paired with document snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxGrid {
    /// Shared start tempo in BPM.
    pub tempo: u32,
    /// Grid ticks per row (`192 / L`); meaningful while synced.
    pub row_ticks: u32,
    /// Whether the grid is in sync with the authoritative texts.
    pub synced: bool,
    /// One grid voice per document voice.
    pub voices: Vec<GridVoice>,
}

impl SfxGrid {
    /// Default empty grid resolution ticks: 1/16 = 12 ticks.
    pub const DEFAULT_ROW_TICKS: u32 = 12;

    /// A new clean SFX's in-sync empty grid at resolution 1/16.
    pub fn new_synced(voice_count: usize) -> Self {
        Self {
            tempo: 120,
            row_ticks: Self::DEFAULT_ROW_TICKS,
            synced: true,
            voices: vec![GridVoice::eventless(); voice_count],
        }
    }

    /// An empty stale grid (opened SFX before Convert).
    pub fn new_stale(voice_count: usize) -> Self {
        Self {
            tempo: 120,
            row_ticks: Self::DEFAULT_ROW_TICKS,
            synced: false,
            voices: vec![GridVoice::eventless(); voice_count],
        }
    }

    /// Read-only resolution `1/L` while synced, `None` while stale.
    pub fn resolution(&self) -> Option<u32> {
        self.synced.then(|| 192 / self.row_ticks)
    }

    /// Header label `1/L` while synced, `None` (`-`) while stale/open.
    pub fn resolution_label(&self) -> Option<String> {
        self.resolution()
            .map(|resolution| format!("1/{resolution}"))
    }

    /// Document timed height: max timed `L_v` across timed voices.
    pub fn timed_rows(&self) -> usize {
        self.voices.iter().map(GridVoice::len).max().unwrap_or(0)
    }

    /// Display rows: timed height plus one editable pad row (at least one).
    pub fn display_rows(&self) -> usize {
        self.timed_rows().saturating_add(1)
    }

    /// One voice's grid.
    pub fn voice(&self, index: usize) -> Option<&GridVoice> {
        self.voices.get(index)
    }

    /// Number of voices represented in the grid.
    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    /// One note cell, if the row is inside that voice's timed length.
    pub fn cell(&self, voice: usize, row: usize) -> Option<GridCell> {
        self.voices.get(voice)?.cells.get(row).copied()
    }

    /// One row's command snippet (empty when none or beyond length).
    pub fn command(&self, voice: usize, row: usize) -> Option<&str> {
        self.voices
            .get(voice)?
            .commands
            .get(row)
            .map(String::as_str)
    }

    /// One voice's end-tail commands.
    pub fn tail(&self, voice: usize) -> Option<&str> {
        self.voices.get(voice).map(|voice| voice.tail.as_str())
    }
}

/// Canonical display spelling for a grid note cell (e.g. `C4`, `C#-1`, `B#9`).
pub fn display_pitch(pitch: u8) -> String {
    crate::sfx::mml::serialize::display_pitch(u32::from(pitch))
        .unwrap_or_else(|| format!("?{pitch}"))
}
