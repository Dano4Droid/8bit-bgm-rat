//! Per-tick voice synthesis: the source `putNotes` envelope, note names and `shorten`.
//!
//! `compile` owns the row timeline and lane state transitions; this module turns one
//! cumulative channel state into the one-character-per-tick tone/volume/effect fields and
//! the `notes` token stream, keeping the Python source's f64 arithmetic and truncation.

use crate::model::ids::ToneId;
use crate::model::instrument::Instrument;
use crate::model::library::Library;
use crate::model::note::{LaneNote, NOTE_MAX, NOTE_MIN};
use crate::model::tone::Wave;

use super::compile::CompileError;
use super::compiled::CompiledChannel;

const NOTE_NAMES: [&str; 12] = [
    "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
];

pub(super) struct ChannelState<'a> {
    pub(super) note_cnt: usize,
    pub(super) tone: ToneId,
    pub(super) volume: u8,
    pub(super) quantize: f64,
    pub(super) duration: usize,
    pub(super) note: Option<i32>,
    pub(super) is_rest: bool,
    pub(super) pattern: Option<&'a Instrument>,
    pub(super) pattern_key: u8,
    pub(super) tick: f64,
}

impl ChannelState<'_> {
    pub(super) fn new(tone: ToneId) -> Self {
        Self {
            note_cnt: 0,
            tone,
            volume: 7,
            quantize: 1.0,
            duration: 0,
            note: Some(-1),
            is_rest: true,
            pattern: None,
            pattern_key: 0,
            tick: 0.0,
        }
    }

    /// Restart the tick phase at zero. `compile` resets every channel's phase at
    /// each slot boundary together with its fractional carry (`reset` below then
    /// preserves the just-reset phase).
    pub(super) fn reset_tick_phase(&mut self) {
        self.tick = 0.0;
    }

    /// Reset the musical state on a layout change, keeping the tick phase (just
    /// reset per slot by `compile`) so emitted rows stay aligned with the carry.
    pub(super) fn reset(&mut self, tone: ToneId) {
        self.note_cnt = 0;
        self.tone = tone;
        self.volume = 7;
        self.quantize = 1.0;
        self.duration = 0;
        self.note = Some(-1);
        self.is_rest = true;
        self.pattern = None;
        self.pattern_key = 0;
    }
}

impl<'a> ChannelState<'a> {
    pub(super) fn apply_note(
        &mut self,
        note: Option<LaneNote>,
        note_count: usize,
        library: &'a Library,
    ) -> Result<(), CompileError> {
        let Some(note) = note else {
            return Ok(());
        };
        self.pattern = None;
        self.duration = 0;
        match note {
            LaneNote::Rest => self.is_rest = true,
            LaneNote::Pitch(pitch) => {
                debug_assert!((NOTE_MIN..=NOTE_MAX).contains(&pitch));
                self.is_rest = false;
                self.note = Some(i32::from(pitch));
            }
            LaneNote::DrumKey(key) => {
                let instrument = library
                    .instrument_by_key(key.get())
                    .ok_or(CompileError::MissingInstrument(key.get()))?;
                self.is_rest = false;
                self.note = None;
                self.pattern = Some(instrument);
                self.pattern_key = key.get();
            }
            LaneNote::Hold => {}
        }
        self.note_cnt = note_count;
        Ok(())
    }
}

pub(super) fn put_notes(
    note_len: f64,
    state: &mut ChannelState<'_>,
    library: &Library,
    result: &mut ChannelBuilder,
) -> Result<(), CompileError> {
    let tone = library
        .tone(state.tone)
        .ok_or(CompileError::MissingTone(state.tone))?;
    let pattern = state.pattern;
    let decay = f64::from(pattern.map_or(tone.decay, |pattern| pattern.decay));
    let sustain = f64::from(pattern.map_or(tone.sustain, |pattern| pattern.sustain));
    let velocity = pattern.map_or(1.0, |pattern| f64::from(pattern.velocity) / 100.0);
    let loops = ((note_len + state.tick) / 48.0).floor() - (state.tick / 48.0).floor();

    for _ in 0..loops.max(0.0) as usize {
        state.duration += 1;
        let mut duration = state.duration;
        if !state.is_rest
            && duration as f64 > note_len / 48.0 * state.note_cnt as f64 * state.quantize
        {
            state.is_rest = true;
            state.duration = 0;
            duration = 1;
        }
        let level = if state.is_rest {
            let release = f64::from(tone.release);
            if (duration as f64) < release {
                sustain / 100.0 * (1.0 - duration as f64 / release)
            } else {
                state.note = Some(-1);
                0.0
            }
        } else {
            let attack = f64::from(tone.attack);
            if (duration as f64) < attack {
                duration as f64 / attack
            } else if (duration as f64) < attack + decay {
                1.0 - (1.0 - sustain / 100.0) * ((duration as f64 - attack) / decay)
            } else {
                sustain / 100.0
            }
        };

        if let Some(pattern) = pattern {
            let index = duration
                .saturating_sub(1)
                .min(pattern.notes.len().saturating_sub(1));
            let picked = *pattern
                .notes
                .get(index)
                .ok_or(CompileError::EmptyInstrument(state.pattern_key))?;
            state.note = Some(i32::from(picked));
            push_note_name(&mut result.notes, picked);
        } else if let Some(note) = state.note.filter(|note| *note >= 0) {
            push_note_name(&mut result.notes, note as u8);
        } else {
            result.notes.push('r');
        }
        let skip_vib =
            matches!(tone.wave, Wave::Square | Wave::Triangle) && !duration.is_multiple_of(2);
        let vibrato = usize::from(tone.vibrato);
        let effect = if tone.vibrato == 0 || duration < vibrato || skip_vib {
            "n"
        } else {
            "v"
        };
        let volume = (level * f64::from(state.volume) * velocity)
            .ceil()
            .clamp(0.0, 7.0) as u8;
        let wave = pattern.map_or(tone.wave, |pattern| pattern.wave);

        result.tone.push_str(wave.as_str());
        result.volume.push(char::from(b'0' + volume));
        result.effect.push_str(effect);
    }
    Ok(())
}

fn push_note_name(out: &mut String, note: u8) {
    out.push_str(NOTE_NAMES[usize::from(note % 12)]);
    out.push(char::from(b'0' + note / 12));
}

/// The source preview's one-note length in ticks (`960 * 48`), before the speed-1 loop.
const PREVIEW_NOTE_LEN: f64 = 960.0 * 48.0;

/// Build the one-note audition sound the source's `play_piano_note` sets on channel 0.
///
/// The state is exactly the source preview's: note count 1, volume 7, quantize 0.5,
/// duration 0, tick 0. An instrument (the source's `pattern`) overrides the note and
/// supplies wave, sweep, decay, sustain and velocity; the tone supplies attack, release
/// and vibrato.
pub(crate) fn preview_channel(
    library: &Library,
    tone: ToneId,
    note: u8,
    instrument: Option<&Instrument>,
) -> Result<CompiledChannel, CompileError> {
    let mut state = ChannelState::new(tone);
    state.note_cnt = 1;
    state.volume = 7;
    state.quantize = 0.5;
    state.duration = 0;
    state.note = Some(i32::from(note));
    state.is_rest = false;
    state.pattern = instrument;
    state.pattern_key = instrument.map_or(0, |instrument| instrument.key);
    state.tick = 0.0;

    let mut builder = ChannelBuilder::new();
    put_notes(PREVIEW_NOTE_LEN, &mut state, library, &mut builder)?;
    Ok(builder.finish())
}

pub(super) struct ChannelBuilder {
    notes: String,
    tone: String,
    volume: String,
    effect: String,
}

impl ChannelBuilder {
    pub(super) fn new() -> Self {
        Self {
            notes: String::new(),
            tone: String::new(),
            volume: String::new(),
            effect: String::new(),
        }
    }

    pub(super) fn finish(self) -> CompiledChannel {
        CompiledChannel {
            notes: self.notes,
            tone: shorten(&self.tone),
            volume: shorten(&self.volume),
            effect: shorten(&self.effect),
            speed: 1,
        }
    }
}

/// The source's `shorten`: an all-identical field collapses to its first character.
pub(super) fn shorten(value: &str) -> String {
    let Some(first) = value.chars().next() else {
        return String::new();
    };
    if value.chars().all(|character| character == first) {
        first.to_string()
    } else {
        value.to_string()
    }
}
