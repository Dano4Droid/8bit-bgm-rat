//! Compiled song data in the pyxel 4×5 format, plus tick-based range slicing.

use serde::ser::{Serialize, Serializer};

use super::range::{slice_chars, slice_note_tokens};

pub(super) const CHANNELS: usize = 4;

/// One compiled channel: `[notes, tone, volume, effect, speed]`.
///
/// `notes` is a token stream (`r` or `<name><octave>`); `tone`, `volume` and `effect`
/// hold one character per tick. `tone`, `volume` and `effect` are shortened exactly as
/// the source's `shorten`; `notes` never is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledChannel {
    pub notes: String,
    pub tone: String,
    pub volume: String,
    pub effect: String,
    pub speed: u8,
}

impl CompiledChannel {
    fn empty() -> Self {
        Self {
            notes: String::new(),
            tone: String::new(),
            volume: String::new(),
            effect: String::new(),
            speed: 1,
        }
    }
}

impl Serialize for CompiledChannel {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (
            &self.notes,
            &self.tone,
            &self.volume,
            &self.effect,
            self.speed,
        )
            .serialize(serializer)
    }
}

/// The compiled song handed to the audio seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSong {
    /// Four channels in the compiled format; a non-empty arrangement always yields four.
    pub channels: [CompiledChannel; CHANNELS],
    /// Tick at which each flattened step begins, in compiled ticks (120 ticks/second).
    pub step_tick_offsets: Vec<usize>,
    /// Slot boundaries: `[slot]` is a slot's first tick, the final entry is the song's
    /// exclusive end tick.
    pub slot_tick_offsets: Vec<usize>,
}

impl CompiledSong {
    /// Total compiled length in ticks.
    pub fn total_ticks(&self) -> usize {
        self.slot_tick_offsets.last().copied().unwrap_or(0)
    }

    /// Slice channels to `start_slot..=end_slot`, beginning `slice_start_tick` ticks into
    /// the range.
    ///
    /// `seek_tick` is playback-only and is not applied here; the caller passes it to the
    /// audio backend. Notes are sliced by token, tone/volume/effect by character, and a
    /// channel shorter than the requested span repeats by modulo, as `range_sound` does.
    pub fn slice(
        &self,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
    ) -> [CompiledChannel; CHANNELS] {
        let start = self
            .slot_tick_offsets
            .get(start_slot)
            .copied()
            .unwrap_or(0)
            .saturating_add(slice_start_tick);
        let end = self
            .slot_tick_offsets
            .get(end_slot.saturating_add(1))
            .copied()
            .unwrap_or(start);
        if end <= start {
            return std::array::from_fn(|_| CompiledChannel::empty());
        }
        let length = end - start;
        std::array::from_fn(|index| {
            let channel = &self.channels[index];
            CompiledChannel {
                notes: slice_note_tokens(&channel.notes, start, length),
                tone: slice_chars(&channel.tone, start, length),
                volume: slice_chars(&channel.volume, start, length),
                effect: slice_chars(&channel.effect, start, length),
                speed: channel.speed,
            }
        })
    }
}

impl Serialize for CompiledSong {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // An empty arrangement has no rows, and the source emits `null` per channel.
        let channels: [Option<&CompiledChannel>; CHANNELS] = self
            .channels
            .each_ref()
            .map(|channel| (!channel.notes.is_empty()).then_some(channel));
        channels.serialize(serializer)
    }
}
