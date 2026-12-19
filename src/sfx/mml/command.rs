//! Parsed Pyxel MML command AST.
//!
//! Mirrors the normalized command stream that pinned `pyxel-core` produces
//! (including tie normalization); only integer-domain state is kept so the
//! SFX service never depends on pyxel-core's private AST.

/// Pyxel audio clock rate (NTSC NES APU clock), used for tempo rounding.
pub(crate) const AUDIO_CLOCK_RATE: u32 = 1_789_773;
/// Pyxel ticks per quarter note.
pub(crate) const TICKS_PER_QUARTER_NOTE: u32 = 48;
/// Whole-note ticks (`TICKS_PER_QUARTER_NOTE * 4`).
pub(crate) const WHOLE_NOTE_TICKS: u32 = TICKS_PER_QUARTER_NOTE * 4;

/// Pyxel MML default tempo in BPM.
pub(crate) const DEFAULT_TEMPO: u32 = 120;
/// Pyxel MML default gate percentage.
pub(crate) const DEFAULT_QUANTIZE: u32 = 80;
/// Pyxel MML default volume level.
pub(crate) const DEFAULT_VOLUME: u32 = 100;
/// Pyxel MML default octave.
pub(crate) const DEFAULT_OCTAVE: i32 = 4;
/// Pyxel MML default note/rest length divisor.
pub(crate) const DEFAULT_LENGTH: u32 = 4;

/// Convert BPM to Pyxel's rounded clocks-per-tick (never below 1).
pub(crate) fn bpm_to_clocks_per_tick(bpm: u32) -> u32 {
    let numerator = u64::from(AUDIO_CLOCK_RATE) * 60;
    let denominator = u64::from(bpm) * u64::from(TICKS_PER_QUARTER_NOTE);
    ((numerator + denominator / 2) / denominator).max(1) as u32
}

/// One normalized Pyxel MML command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MmlCommand {
    Tempo {
        bpm: u32,
        clocks_per_tick: u32,
    },
    Quantize {
        gate_percent: u32,
    },
    Tone {
        tone: u32,
    },
    Volume {
        volume: u32,
    },
    Transpose {
        semitones: i32,
    },
    Detune {
        cents: i32,
    },
    Envelope {
        slot: u32,
    },
    EnvelopeSet {
        slot: u32,
        initial_volume: u32,
        segments: Vec<(u32, u32)>,
    },
    Vibrato {
        slot: u32,
    },
    VibratoSet {
        slot: u32,
        delay_ticks: u32,
        period_ticks: u32,
        depth_cents: i32,
    },
    Glide {
        slot: u32,
    },
    GlideSet {
        slot: u32,
        offset_cents: Option<i32>,
        duration_ticks: Option<u32>,
    },
    Note {
        midi_note: u32,
        duration_ticks: u32,
    },
    Rest {
        duration_ticks: u32,
    },
    /// Same-pitch ties merged across repeats or overflowing one note.
    SustainedNote {
        midi_note: u32,
        duration_ticks: Option<u128>,
    },
    /// Shared repeat phrase produced by repeat-boundary tie normalization.
    Sequence {
        commands: Vec<MmlCommand>,
        play_count: u32,
    },
    RepeatStart,
    RepeatEnd {
        play_count: u32,
    },
}
