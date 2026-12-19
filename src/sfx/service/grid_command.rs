//! Command-cell and voice-end-tail editing on the SFX service seam.
//!
//! Snippets are free-text Pyxel state commands validated strictly before
//! commit; a single voice's leading `T` (row 0 or an eventless tail)
//! normalizes into the shared start tempo instead of duplicating a tempo
//! command, while later single-voice `T` commands stay in their row cells.

use super::super::error::SfxError;
use super::super::mml::regenerate::regenerate_document;
use super::super::mml::snippet::parse_snippet;
use super::super::mml::spans::{remove_spans, tempo_spans};
use super::SfxService;

const STALE_MESSAGE: &str = "Convert to grid first (Ctrl+G)";

enum Target {
    Row { voice: usize, row: usize },
    Tail { voice: usize, eventless: bool },
}

impl SfxService {
    /// Edit one command cell. `row < L_v` targets a timed row command cell;
    /// `row == L_v` targets the voice-end tail (row 0 for an eventless
    /// voice). Commands emit verbatim at the row start before that row's
    /// note/rest; invalid snippets are rejected leaving the previous value.
    pub fn set_grid_command(
        &mut self,
        voice: usize,
        row: usize,
        snippet: &str,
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
        let len = target.cells.len();
        if row < len {
            self.apply_command(Target::Row { voice, row }, snippet)
        } else if row == len {
            self.apply_command(
                Target::Tail {
                    voice,
                    eventless: len == 0,
                },
                snippet,
            )
        } else {
            Err(SfxError::Grid {
                message: "command cell is beyond the voice end; use the voice-end tail".to_owned(),
            })
        }
    }

    /// Edit one voice's end-tail state commands (post-final-event commands
    /// or all commands of an eventless voice).
    pub fn set_grid_tail(&mut self, voice: usize, snippet: &str) -> Result<bool, SfxError> {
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
        let eventless = target.cells.is_empty();
        self.apply_command(Target::Tail { voice, eventless }, snippet)
    }

    fn apply_command(&mut self, target: Target, snippet: &str) -> Result<bool, SfxError> {
        let trimmed = snippet.trim();
        let single_voice = self.voice_count() == 1;
        let normalizes_tempo = match &target {
            Target::Row { row, .. } => single_voice && *row == 0,
            Target::Tail { eventless, .. } => single_voice && *eventless,
        };
        let parsed =
            parse_snippet(trimmed, single_voice).map_err(|message| SfxError::Grid { message })?;
        let tempo = if normalizes_tempo {
            parsed.iter().rev().find_map(|command| match command {
                super::super::mml::command::MmlCommand::Tempo { bpm, .. } => Some(*bpm),
                _ => None,
            })
        } else {
            None
        };
        let stored = if tempo.is_some() {
            let spans = tempo_spans(trimmed).map_err(|message| SfxError::Grid { message })?;
            remove_spans(trimmed, &spans)
        } else {
            trimmed.to_owned()
        };
        let before = self.snapshot();
        let mut changed = false;
        if let Some(bpm) = tempo {
            if self.grid.tempo != bpm {
                self.grid.tempo = bpm;
                changed = true;
            }
        }
        match target {
            Target::Row { voice, row } => {
                let slot = &mut self.grid.voices[voice].commands[row];
                if *slot != stored {
                    *slot = stored;
                    changed = true;
                }
            }
            Target::Tail { voice, .. } => {
                let slot = &mut self.grid.voices[voice].tail;
                if *slot != stored {
                    *slot = stored;
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(false);
        }
        self.regenerate_all_texts();
        if let Err(error) = self.document.validate() {
            self.restore(before);
            return Err(SfxError::Grid {
                message: error.message(),
            });
        }
        self.history.record(&before, false);
        self.dirty = true;
        Ok(true)
    }
}

/// Regenerate every document voice from grid state, applying the shared
/// tempo carrier rules atomically.
impl SfxService {
    pub(super) fn regenerate_all_texts(&mut self) {
        let texts = regenerate_document(&self.grid);
        for (index, text) in texts.into_iter().enumerate() {
            self.document.set_voice(index, text);
        }
    }
}
