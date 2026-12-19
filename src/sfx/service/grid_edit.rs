//! Grid accessors, cell writes and trim on the SFX service seam.

use super::super::error::SfxError;
use super::super::grid::{GridCell, GridVoice, SfxGrid};
use super::super::mml::regenerate::regenerate_voice;
use super::SfxService;

const MAX_GRID_ROWS: usize = 1_000_000;
const STALE_MESSAGE: &str = "Convert to grid first (Ctrl+G)";

impl SfxService {
    /// The current grid projection (synced or stale).
    pub fn grid(&self) -> &SfxGrid {
        &self.grid
    }

    /// Whether the grid is currently in sync with the texts.
    pub fn grid_synced(&self) -> bool {
        self.grid.synced
    }

    /// Read-only grid resolution `1/L` while synced, `None` while stale/open.
    pub fn grid_resolution(&self) -> Option<u32> {
        self.grid.resolution()
    }

    /// Header resolution label (`1/16`, `1/4`, ...) while synced, `None` (`-`).
    pub fn grid_resolution_label(&self) -> Option<String> {
        self.grid.resolution_label()
    }

    /// Shared start tempo in BPM.
    pub fn shared_tempo(&self) -> u32 {
        self.grid.tempo
    }

    /// Document timed height: max timed `L_v` across timed voices.
    pub fn grid_timed_rows(&self) -> usize {
        self.grid.timed_rows()
    }

    /// Display rows: timed height plus one editable pad row.
    pub fn grid_display_rows(&self) -> usize {
        self.grid.display_rows()
    }

    /// One note cell, if the row lies inside that voice's timed length.
    pub fn grid_cell(&self, voice: usize, row: usize) -> Option<GridCell> {
        self.grid.cell(voice, row)
    }

    /// One row's command snippet (read-only until ticket 06).
    pub fn grid_command(&self, voice: usize, row: usize) -> Option<&str> {
        self.grid.command(voice, row)
    }

    /// One voice's end-tail commands.
    pub fn grid_tail(&self, voice: usize) -> Option<&str> {
        self.grid.tail(voice)
    }

    /// Whether a voice currently has timed rows.
    pub fn grid_voice_timed(&self, voice: usize) -> Option<bool> {
        self.grid.voice(voice).map(GridVoice::is_timed)
    }

    /// Write one cell of a synced grid voice. Writing at row `r` extends a
    /// timed voice to at least `r + 1`; writing the first Note/Rest on an
    /// eventless voice creates its timeline with leading holds and moves its
    /// tail commands into row 0. Regenerates that voice's canonical MML and
    /// records one atomic history step.
    pub fn set_grid_cell(
        &mut self,
        voice: usize,
        row: usize,
        cell: GridCell,
    ) -> Result<bool, SfxError> {
        if !self.grid.synced {
            return Err(SfxError::Grid {
                message: STALE_MESSAGE.to_owned(),
            });
        }
        let Some(target) = self.grid.voices.get(voice) else {
            return Err(SfxError::Grid {
                message: format!("no SFX voice at index {voice}"),
            });
        };
        if let GridCell::Note(pitch) = cell {
            if pitch > 132 {
                return Err(SfxError::Grid {
                    message: format!("note pitch {pitch} is outside 0..=132"),
                });
            }
        }
        if row >= MAX_GRID_ROWS {
            return Err(SfxError::Grid {
                message: "row is too large for the grid".to_owned(),
            });
        }
        if !target.is_timed() && cell == GridCell::Hold {
            return Ok(false);
        }
        let before = self.snapshot();
        let mut changed = false;
        {
            let target = &mut self.grid.voices[voice];
            if !target.is_timed() {
                let mut cells = vec![GridCell::Hold; row + 1];
                cells[row] = cell;
                let mut commands = vec![String::new(); row + 1];
                commands[0] = target.tail.trim().to_owned();
                target.cells = cells;
                target.commands = commands;
                target.tail = String::new();
                changed = true;
            } else {
                let old_len = target.cells.len();
                if row >= old_len {
                    target.cells.resize(row + 1, GridCell::Hold);
                    target.commands.resize(row + 1, String::new());
                    let tail = target.tail.trim().to_owned();
                    if !tail.is_empty() {
                        target.commands[old_len] = tail;
                        target.tail.clear();
                    }
                    changed = true;
                }
                if target.cells[row] != cell {
                    target.cells[row] = cell;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(false);
        }
        let plain = regenerate_voice(
            &self.grid.voices[voice],
            self.grid.row_ticks,
            self.grid.tempo,
        );
        self.history.record(&before, false);
        self.document.set_voice(voice, plain);
        self.dirty = true;
        Ok(true)
    }

    /// Trim one timed voice's `L_v` to the cursor row plus one. Only shortens
    /// when `row + 1 < L_v`, discarding cells and row commands beyond the new
    /// end while leaving the end tail intact. Eventless voices and rows at or
    /// beyond the length are no-ops (`Ok(false)`).
    pub fn trim_grid_voice(&mut self, voice: usize, row: usize) -> Result<bool, SfxError> {
        if !self.grid.synced {
            return Err(SfxError::Grid {
                message: STALE_MESSAGE.to_owned(),
            });
        }
        let Some(target) = self.grid.voices.get(voice) else {
            return Err(SfxError::Grid {
                message: format!("no SFX voice at index {voice}"),
            });
        };
        if !target.is_timed() || row.saturating_add(1) >= target.len() {
            return Ok(false);
        }
        let before = self.snapshot();
        let new_len = row + 1;
        {
            let target = &mut self.grid.voices[voice];
            target.cells.truncate(new_len);
            target.commands.truncate(new_len);
        }
        let plain = regenerate_voice(
            &self.grid.voices[voice],
            self.grid.row_ticks,
            self.grid.tempo,
        );
        self.history.record(&before, false);
        self.document.set_voice(voice, plain);
        self.dirty = true;
        Ok(true)
    }
}
