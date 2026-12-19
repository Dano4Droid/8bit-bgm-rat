//! Shared/effective tempo, tempo normalization editing and timing-plan
//! accessors on the SFX service seam.

use super::super::document::validate_voice;
use super::super::error::SfxError;
use super::super::mml::snippet::snippet_tempo;
use super::super::mml::tempo::{
    SharedTempo, normalize_voice_tempo, shared_tempo_state as compute_shared_tempo,
};
use super::super::timing::SfxTimingPlan;
use super::SfxService;

impl SfxService {
    /// Shared start tempo agreement across content voices (empty voices are
    /// ignored; invalid drafts report `Invalid`).
    pub fn shared_tempo_state(&self) -> SharedTempo {
        compute_shared_tempo(self.document.voices())
    }

    /// User-facing shared tempo label: BPM, `mixed` or `-`.
    pub fn tempo_label(&self) -> String {
        self.shared_tempo_state().label()
    }

    /// Shared start tempo in BPM (the agreed value, or the grid's tempo when
    /// mixed/invalid).
    pub fn shared_tempo(&self) -> u32 {
        match self.shared_tempo_state() {
            SharedTempo::Agreed(bpm) => bpm,
            SharedTempo::Mixed | SharedTempo::Invalid => self.grid.tempo,
        }
    }

    /// Effective grid tempo at `row` for `voice` while synced, including that
    /// row's command snippets and, past the voice's end, its tail.
    pub fn grid_tempo_at(&self, voice: usize, row: usize) -> Option<u32> {
        if !self.grid.synced {
            return None;
        }
        let mut tempo = self.grid.tempo;
        if let Some(grid_voice) = self.grid.voices.get(voice) {
            let len = grid_voice.cells.len();
            if len > 0 {
                let limit = row.min(len - 1);
                for current in 0..=limit {
                    if let Some(command) = grid_voice.commands.get(current) {
                        if let Ok(Some(bpm)) = snippet_tempo(command) {
                            tempo = bpm;
                        }
                    }
                }
            }
            if row >= len {
                if let Ok(Some(bpm)) = snippet_tempo(&grid_voice.tail) {
                    tempo = bpm;
                }
            }
        }
        Some(tempo)
    }

    /// Status-line BPM: effective tempo at cursor/playback row when the grid
    /// is synced, otherwise the shared start tempo, `mixed` or `-`.
    pub fn status_tempo_label(&self, voice: usize, row: usize) -> String {
        if self.grid.synced {
            if self
                .document
                .voices()
                .iter()
                .all(|text| text.trim().is_empty())
            {
                return self.tempo_label();
            }
            self.grid_tempo_at(voice, row)
                .unwrap_or(self.grid.tempo)
                .to_string()
        } else {
            self.tempo_label()
        }
    }

    /// Keep a synced grid's shared tempo aligned with remaining content
    /// voices after structural voice changes (all-empty defaults to 120).
    pub(super) fn refresh_synced_tempo(&mut self) {
        if !self.grid.synced {
            return;
        }
        if let SharedTempo::Agreed(bpm) = compute_shared_tempo(self.document.voices()) {
            self.grid.tempo = bpm;
        }
    }

    /// Replace the shared start tempo across all valid content voices as one
    /// undoable edit. Each content voice becomes exactly one leading
    /// `T<bpm>` with post-event commands untouched; an all-empty SFX writes
    /// `T<bpm>` into the first voice and leaves the others empty.
    pub fn set_shared_tempo(&mut self, bpm: u32) -> Result<bool, SfxError> {
        if bpm < 1 {
            return Err(SfxError::Grid {
                message: "tempo must be an integer of at least 1 BPM".to_owned(),
            });
        }
        self.document.validate()?;
        let voices = self.document.voices().to_vec();
        let any_content = voices.iter().any(|text| !text.trim().is_empty());
        let mut texts = Vec::with_capacity(voices.len());
        if !any_content {
            texts.extend(voices.iter().cloned());
            if let Some(first) = texts.first_mut() {
                *first = format!("T{bpm}");
            }
        } else {
            for (index, text) in voices.iter().enumerate() {
                if text.trim().is_empty() {
                    texts.push(text.clone());
                    continue;
                }
                let normalized = normalize_voice_tempo(text, bpm)
                    .map_err(|message| SfxError::Grid { message })?;
                validate_voice(&normalized).map_err(|message| SfxError::Validation {
                    voice: index + 1,
                    message,
                })?;
                texts.push(normalized);
            }
        }
        let tempo_changed = self.grid.synced && self.grid.tempo != bpm;
        if texts == voices && !tempo_changed {
            return Ok(false);
        }
        let before = self.snapshot();
        self.history.record(&before, false);
        for (index, text) in texts.into_iter().enumerate() {
            self.document.set_voice(index, text);
        }
        if self.grid.synced {
            self.grid.tempo = bpm;
        }
        self.dirty = true;
        Ok(true)
    }

    /// Timing plan for the synced grid (`None` while stale).
    pub fn timing_plan(&self) -> Option<SfxTimingPlan> {
        self.grid
            .synced
            .then(|| SfxTimingPlan::from_grid(&self.grid))
    }

    /// Cursor seek row-to-seconds lookup on the synced timing plan.
    pub fn row_to_seconds(&self, row: usize) -> Option<f64> {
        self.timing_plan().map(|plan| plan.row_start_seconds(row))
    }

    /// Playhead seconds-to-row lookup on the synced timing plan.
    pub fn seconds_to_row(&self, seconds: f64) -> Option<usize> {
        self.timing_plan().map(|plan| plan.seconds_to_row(seconds))
    }
}
