//! Convert to grid on the SFX service seam: validation, tempo/resolution
//! rules, exact conversion and all-or-nothing grid replacement.

use super::super::document::validate_voice;
use super::super::error::{ConversionReason, SfxError};
use super::super::grid::{GridCell, GridVoice, SfxGrid};
use super::super::mml::command::DEFAULT_TEMPO;
use super::super::mml::convert::{ConvertedVoice, EventKind, convert_voice};
use super::SfxService;

const MAX_GRID_ROWS: usize = 1_000_000;

impl SfxService {
    /// Convert all voices to the grid together from the authoritative texts.
    /// On any failure the whole conversion is refused with per-voice reasons
    /// and the grid is left stale.
    pub fn convert_to_grid(&mut self) -> Result<(), SfxError> {
        self.history.close_typing_group();
        let texts: Vec<String> = self.document.voices().to_vec();
        let mut reasons: Vec<ConversionReason> = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            if let Err(message) = validate_voice(text) {
                reasons.push(ConversionReason {
                    voice: index + 1,
                    message,
                });
            }
        }
        if !reasons.is_empty() {
            return self.fail_conversion(reasons);
        }

        let mut converted: Vec<ConvertedVoice> = Vec::with_capacity(texts.len());
        for (index, text) in texts.iter().enumerate() {
            match convert_voice(text) {
                Ok(voice) => converted.push(voice),
                Err(message) => {
                    reasons.push(ConversionReason {
                        voice: index + 1,
                        message,
                    });
                    converted.push(ConvertedVoice {
                        effective_tempo: DEFAULT_TEMPO,
                        content: false,
                        has_events: false,
                        total_ticks: 0,
                        boundaries: Vec::new(),
                        events: Vec::new(),
                        tokens: Vec::new(),
                        has_post_event_tempo: false,
                    });
                }
            }
        }
        if !reasons.is_empty() {
            return self.fail_conversion(reasons);
        }

        let content: Vec<usize> = converted
            .iter()
            .enumerate()
            .filter(|(_, voice)| voice.content)
            .map(|(index, _)| index)
            .collect();
        if content.len() >= 2 {
            let first = content[0];
            let first_tempo = converted[first].effective_tempo;
            for &index in &content {
                let voice = &converted[index];
                if voice.effective_tempo != first_tempo {
                    reasons.push(ConversionReason {
                        voice: index + 1,
                        message: format!(
                            "start tempo T{} differs from voice {} T{first_tempo}",
                            voice.effective_tempo,
                            first + 1
                        ),
                    });
                }
                if voice.has_post_event_tempo {
                    reasons.push(ConversionReason {
                        voice: index + 1,
                        message: "post-event tempo cannot be converted with multiple voices"
                            .to_owned(),
                    });
                }
            }
        }
        if !reasons.is_empty() {
            return self.fail_conversion(reasons);
        }
        let shared_tempo = content
            .first()
            .map(|&index| converted[index].effective_tempo)
            .unwrap_or(DEFAULT_TEMPO);

        let mut row_ticks: u64 = 192;
        let mut any_timed = false;
        for voice in &converted {
            if !voice.has_events {
                continue;
            }
            any_timed = true;
            for &boundary in &voice.boundaries {
                row_ticks = gcd(row_ticks, boundary);
            }
        }
        if !any_timed {
            row_ticks = u64::from(SfxGrid::DEFAULT_ROW_TICKS);
        }
        let row_ticks = row_ticks as u32;

        let mut grid_voices = Vec::with_capacity(converted.len());
        for (index, voice) in converted.iter().enumerate() {
            match build_grid_voice(voice, row_ticks) {
                Ok(grid_voice) => grid_voices.push(grid_voice),
                Err(message) => {
                    reasons.push(ConversionReason {
                        voice: index + 1,
                        message,
                    });
                }
            }
        }
        if !reasons.is_empty() {
            return self.fail_conversion(reasons);
        }

        self.grid = SfxGrid {
            tempo: shared_tempo,
            row_ticks,
            synced: true,
            voices: grid_voices,
        };
        Ok(())
    }

    fn fail_conversion<T>(&mut self, reasons: Vec<ConversionReason>) -> Result<T, SfxError> {
        self.grid.synced = false;
        let message = reasons
            .iter()
            .map(|reason| format!("voice {}: {}", reason.voice, reason.message))
            .collect::<Vec<_>>()
            .join("; ");
        Err(SfxError::Conversion { message, reasons })
    }
}

fn build_grid_voice(voice: &ConvertedVoice, row_ticks: u32) -> Result<GridVoice, String> {
    let row_ticks = u64::from(row_ticks);
    if !voice.has_events {
        let mut tail_parts = Vec::new();
        for token in &voice.tokens {
            if token.tick != 0 {
                return Err("state command is not at the voice start".to_owned());
            }
            tail_parts.push(token.text.clone());
        }
        return Ok(GridVoice {
            cells: Vec::new(),
            commands: Vec::new(),
            tail: tail_parts.join(" "),
        });
    }
    if voice.total_ticks % row_ticks != 0 {
        return Err("voice end does not align to grid resolution".to_owned());
    }
    let row_count = voice.total_ticks / row_ticks;
    let rows = usize::try_from(row_count)
        .ok()
        .filter(|rows| *rows <= MAX_GRID_ROWS)
        .ok_or_else(|| "voice needs more grid rows than representable".to_owned())?;
    if rows == 0 {
        return Err("timed voice has zero rows".to_owned());
    }
    let mut cells = vec![GridCell::Hold; rows];
    let mut commands = vec![String::new(); rows];
    for event in &voice.events {
        if event.start_tick % row_ticks != 0 || event.ticks % row_ticks != 0 {
            return Err("event boundary does not align to grid resolution".to_owned());
        }
        let start_row = usize::try_from(event.start_tick / row_ticks)
            .map_err(|_| "event start is out of grid range".to_owned())?;
        let span = usize::try_from(event.ticks / row_ticks)
            .map_err(|_| "event duration is out of grid range".to_owned())?;
        if span == 0 || start_row + span > rows {
            return Err("event cannot be placed on the grid".to_owned());
        }
        cells[start_row] = match event.kind {
            EventKind::Note(pitch) => {
                let pitch = u8::try_from(pitch)
                    .ok()
                    .filter(|pitch| *pitch <= 132)
                    .ok_or_else(|| format!("note pitch {pitch} is outside 0..=132"))?;
                GridCell::Note(pitch)
            }
            EventKind::Rest => GridCell::Rest,
        };
        for cell in &mut cells[start_row + 1..start_row + span] {
            *cell = GridCell::Hold;
        }
    }
    let mut tail_parts = Vec::new();
    for token in &voice.tokens {
        if token.tick == voice.total_ticks {
            tail_parts.push(token.text.clone());
            continue;
        }
        if token.tick > voice.total_ticks || token.tick % row_ticks != 0 {
            return Err("state command cannot be placed on the grid".to_owned());
        }
        let row = usize::try_from(token.tick / row_ticks)
            .map_err(|_| "state command is out of grid range".to_owned())?;
        if row >= rows {
            return Err("state command lies beyond the voice end".to_owned());
        }
        let slot = &mut commands[row];
        if slot.is_empty() {
            *slot = token.text.clone();
        } else {
            slot.push(' ');
            slot.push_str(&token.text);
        }
    }
    Ok(GridVoice {
        cells,
        commands,
        tail: tail_parts.join(" "),
    })
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}
