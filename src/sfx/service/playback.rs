//! Playback preparation and audition helpers on the SFX service seam.
//!
//! Grid-synced playback pads every timed voice with trailing rests to the
//! document timed height and packs only timed voices from channel 0. Raw
//! text-mode playback validates every voice, sends non-empty voices unpadded,
//! and derives the optional finite total from Pyxel's own `total_seconds`.

use std::sync::PoisonError;

use pyxel::Sound;

use super::super::document::validate_voice;
use super::super::error::SfxError;
use super::super::grid::GridCell;
use super::super::mml::command::MmlCommand;
use super::super::mml::parse::parse_mml;
use super::super::mml::regenerate::regenerate_body;
use super::super::mml::snippet::parse_snippet;
use super::super::timing::SfxTimingPlan;
use super::SfxService;

/// Prepared grid-synced playback: padded voices plus the timing plan endpoints.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncedPlayback {
    pub voices: Vec<String>,
    pub start_seconds: f64,
    pub total_seconds: f64,
}

/// Prepared raw text playback: unpadded non-empty voices plus the optional total.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPlayback {
    pub voices: Vec<String>,
    pub total_seconds: Option<f64>,
}

impl SfxService {
    /// Whether any voice contains a Pyxel Note command (empty, rest-only and
    /// state-only documents have none).
    pub fn has_note(&self) -> bool {
        self.document
            .voices()
            .iter()
            .any(|text| parse_mml(text).is_ok_and(|commands| commands_have_note(&commands)))
    }

    /// Prepare grid-synced playback starting at `cursor_row` (clamped by the
    /// timing plan). Refuses with `nothing to play` when no voice has a Note.
    pub fn prepare_synced_playback(&self, cursor_row: usize) -> Result<SyncedPlayback, SfxError> {
        if !self.grid.synced {
            return Err(SfxError::Playback {
                message: "grid is not synced".to_owned(),
            });
        }
        self.document.validate()?;
        if !self.has_note() {
            return Err(SfxError::Playback {
                message: "nothing to play".to_owned(),
            });
        }
        let height = self.grid.timed_rows();
        let mut voices = Vec::with_capacity(self.grid.voices.len());
        for (index, voice) in self.grid.voices.iter().enumerate() {
            if !voice.is_timed() {
                continue;
            }
            let mut padded = voice.clone();
            if padded.cells.len() < height {
                padded.cells.resize(height, GridCell::Rest);
                padded.commands.resize(height, String::new());
            }
            let body = regenerate_body(&padded, self.grid.row_ticks);
            if body.is_empty() {
                continue;
            }
            let text = format!("T{} {body}", self.grid.tempo);
            validate_voice(&text).map_err(|message| SfxError::Validation {
                voice: index + 1,
                message,
            })?;
            voices.push(text);
        }
        if voices.is_empty() {
            return Err(SfxError::Playback {
                message: "nothing to play".to_owned(),
            });
        }
        let plan = SfxTimingPlan::from_grid(&self.grid);
        Ok(SyncedPlayback {
            voices,
            start_seconds: plan.row_start_seconds(cursor_row),
            total_seconds: plan.total_seconds(),
        })
    }

    /// Prepare raw text-mode playback: validate every voice, refuse when no
    /// voice has a Note, and keep every non-empty voice unpadded.
    pub fn prepare_raw_playback(&self) -> Result<RawPlayback, SfxError> {
        self.document.validate()?;
        if !self.has_note() {
            return Err(SfxError::Playback {
                message: "nothing to play".to_owned(),
            });
        }
        let mut voices = Vec::new();
        let mut max_total = 0.0_f64;
        let mut all_finite = true;
        for (index, text) in self.document.voices().iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
            let total = voice_total_seconds(text).map_err(|message| SfxError::Validation {
                voice: index + 1,
                message,
            })?;
            match total {
                Some(seconds) => max_total = max_total.max(seconds),
                None => all_finite = false,
            }
            voices.push(text.clone());
        }
        Ok(RawPlayback {
            voices,
            total_seconds: all_finite.then_some(max_total),
        })
    }

    /// Effective audition tone index for `voice` at `row`: the last `@` at or
    /// before the row (including that row's command) while synced, or the last
    /// `@` before the first Note event in stale/text mode; 0 for note-less or
    /// invalid text.
    pub fn audition_tone(&self, voice: usize, row: usize) -> u32 {
        if self.grid.synced {
            let Some(grid_voice) = self.grid.voice(voice) else {
                return 0;
            };
            let mut tone = 0;
            let len = grid_voice.cells.len();
            if len > 0 {
                let limit = row.min(len - 1);
                for current in 0..=limit {
                    if let Some(command) = grid_voice.commands.get(current) {
                        if let Some(found) = snippet_last_tone(command) {
                            tone = found;
                        }
                    }
                }
            }
            if row >= len {
                if let Some(found) = snippet_last_tone(&grid_voice.tail) {
                    tone = found;
                }
            }
            tone
        } else {
            let Some(text) = self.document.voice(voice) else {
                return 0;
            };
            let Ok(commands) = parse_mml(text) else {
                return 0;
            };
            let mut tone = 0;
            if first_note_has_tone(&commands, &mut tone) {
                tone
            } else {
                0
            }
        }
    }

    /// Sounding written pitch at a synced grid row for one voice: the current
    /// held Note plus any `K` transpose from commands at or before that row.
    pub fn sounding_pitch_at_row(&self, voice: usize, row: usize) -> Option<i32> {
        if !self.grid.synced {
            return None;
        }
        let grid_voice = self.grid.voice(voice)?;
        if row >= grid_voice.cells.len() {
            return None;
        }
        let mut current = None;
        for cell in &grid_voice.cells[..=row] {
            match cell {
                GridCell::Note(pitch) => current = Some(*pitch),
                GridCell::Rest => current = None,
                GridCell::Hold => {}
            }
        }
        let pitch = i32::from(current?);
        let mut transpose = 0i32;
        for command in &grid_voice.commands[..=row] {
            let Ok(commands) = parse_snippet(command.trim(), true) else {
                continue;
            };
            for parsed in commands {
                if let MmlCommand::Transpose { semitones } = parsed {
                    transpose = semitones;
                }
            }
        }
        Some(pitch + transpose)
    }
}

fn commands_have_note(commands: &[MmlCommand]) -> bool {
    commands.iter().any(|command| match command {
        MmlCommand::Note { .. } | MmlCommand::SustainedNote { .. } => true,
        MmlCommand::Sequence { commands, .. } => commands_have_note(commands),
        _ => false,
    })
}

fn snippet_last_tone(snippet: &str) -> Option<u32> {
    let commands = parse_snippet(snippet.trim(), true).ok()?;
    commands.iter().rev().find_map(|command| match command {
        MmlCommand::Tone { tone } => Some(*tone),
        _ => None,
    })
}

/// Track the last `@` before the first Note event; returns whether a Note was seen.
fn first_note_has_tone(commands: &[MmlCommand], tone: &mut u32) -> bool {
    for command in commands {
        match command {
            MmlCommand::Tone { tone: value } => *tone = *value,
            MmlCommand::Note { .. } | MmlCommand::SustainedNote { .. } => return true,
            MmlCommand::Sequence { commands, .. } => {
                if first_note_has_tone(commands, tone) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn voice_total_seconds(text: &str) -> Result<Option<f64>, String> {
    let sound = Sound::new();
    let mut guard = sound.lock().unwrap_or_else(PoisonError::into_inner);
    guard.set_mml(text)?;
    Ok(guard.total_seconds().map(f64::from))
}
