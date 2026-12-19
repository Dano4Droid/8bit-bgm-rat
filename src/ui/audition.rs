//! Input octave shifting and the audition tone precedence.

use crate::model::ids::ToneId;
use crate::model::library::Library;
use crate::model::settings::INPUT_OCTAVE_MAX;

use super::app::App;
use super::operations::{OperationRequest, execute};

impl App {
    /// Change the input octave, clamped, and persist it. Refused inside a tracker
    /// range selection, where a shift would desync the range's note-entry anchor.
    pub(crate) fn shift_octave(&mut self, delta: i8) {
        if self.sfx.is_some() {
            return;
        }
        let target = (i16::from(self.input_octave) + i16::from(delta))
            .clamp(0, i16::from(INPUT_OCTAVE_MAX)) as u8;
        if target == self.input_octave {
            return;
        }
        // The operation owns the range-selection refusal and the settings
        // persistence; like every strip-arrow failure before, this stays
        // silent (no status text).
        let _ = execute(
            self,
            OperationRequest::SetInputOctave {
                input_octave: target,
            },
        );
    }

    /// Shift whichever octave context the active document owns.
    pub(crate) fn shift_active_octave(&mut self, delta: i8) {
        if self.sfx.is_some() {
            self.shift_sfx_entry_octave(delta);
        } else {
            self.shift_octave(delta);
        }
    }

    /// Audition `note` through the audio seam, honouring the tone precedence.
    /// Runs on the reserved audition channel, so playback never refuses it.
    pub(crate) fn audition(&mut self, note: u8) {
        if self.sfx.is_some() {
            self.sfx_audition_note(note.saturating_add(super::strip::STRIP_WRITTEN_LOWEST_PITCH));
            return;
        }
        let library = self.library();
        if library.tones.is_empty() {
            return;
        }
        let fallback = if library.tone(0).is_some() {
            0
        } else {
            library.tones[0].id
        };
        let selected_tone = self.selected_tone.filter(|id| library.tone(*id).is_some());
        let selected_instrument = self
            .selected_instrument
            .filter(|id| library.instrument(*id).is_some());
        let tracker_tone = self
            .tracker_lane_tone
            .filter(|id| library.tone(*id).is_some());
        let pool_tone = self.pool_pattern_tone(library);
        if let Some(instrument) = selected_instrument {
            self.audio.preview_instrument(note, instrument, fallback);
            return;
        }
        let tone = selected_tone
            .or(tracker_tone)
            .or(pool_tone)
            .unwrap_or(fallback);
        self.audio.preview_note(note, tone);
    }

    fn pool_pattern_tone(&self, library: &Library) -> Option<ToneId> {
        let id = self.pool_selection?;
        let pattern = self.song.as_ref()?.pattern(id)?;
        let tone = pattern.steps.first()?.melody.tone?;
        library.tone(tone).map(|_| tone)
    }
}
