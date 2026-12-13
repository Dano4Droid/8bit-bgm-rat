//! Stable identifiers used across the model.
//!
//! Library items are addressed by stable `u32` ids assigned `0..n-1` in source order
//! for the built-ins; new items take `max(id) + 1`. Pattern ids are `u64` because the
//! arrangement, not the library, owns that namespace. References always use these ids,
//! except drum-note cells, which address an instrument by its `key`.

/// Id of a library preset.
pub type PresetId = u32;

/// Id of a library chord progression.
pub type ChordId = u32;

/// Id of a library bass pattern.
pub type BassId = u32;

/// Id of a library drum pattern.
pub type DrumId = u32;

/// Id of a library rhythm.
pub type RhythmId = u32;

/// Id of a library tone.
pub type ToneId = u32;

/// Id of a library instrument.
pub type InstrumentId = u32;

/// Id of a pattern in the song's pattern pool.
pub type PatternId = u64;
