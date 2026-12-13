//! `rows_to_steps`: turn generated lane values into 16-step patterns.

use crate::model::ids::ToneId;
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::PATTERN_STEPS;
use crate::model::step::{LaneStep, Meter, Step};

use super::{GeneratorError, Timing};

/// Resolved step-0 tone ids for the active lanes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LaneTones {
    pub melody: ToneId,
    pub bass: ToneId,
    pub sub: ToneId,
    pub drums: ToneId,
}

/// Tone ids with the source's fallbacks: bass id 7 else the first tone, drums id 15 else
/// the first tone. Melody and sub keep the configured ids.
pub(crate) fn lane_tones(
    library: &Library,
    melody: ToneId,
    sub: ToneId,
) -> Result<LaneTones, GeneratorError> {
    let first = library.tones.first().ok_or(GeneratorError::NoTone)?.id;
    Ok(LaneTones {
        melody,
        bass: if library.tone(7).is_some() { 7 } else { first },
        sub,
        drums: if library.tone(15).is_some() {
            15
        } else {
            first
        },
    })
}

/// Timing overrides written on step 0 of a one-bar pattern.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TimingOverrides {
    pub speed: Option<u16>,
    pub meter: Option<Meter>,
    pub step: Option<u8>,
}

impl TimingOverrides {
    /// Only fields that differ from the song defaults are written.
    pub(crate) fn between(form: Timing, defaults: Timing) -> Self {
        Self {
            speed: (form.speed != defaults.speed).then_some(form.speed),
            meter: (form.meter != defaults.meter).then_some(form.meter),
            step: (form.step != defaults.step).then_some(form.step),
        }
    }
}

/// The generated values for one bar, sliced from the whole-timeline buffers.
#[derive(Clone, Copy)]
pub(crate) struct LaneRows<'a> {
    pub melody: &'a [Option<i16>],
    pub sub: &'a [Option<i16>],
    pub bass: &'a [Option<i16>],
    pub drums: &'a [Option<u8>],
    pub reverb: &'a [Option<i16>],
    pub offset: usize,
}

/// Step-0 volumes and gates the source writes for each lane.
const MELODY_VOLUME: u8 = 6;
const MELODY_GATE: u8 = 14;
const BASS_VOLUME: u8 = 7;
const SUB_VOLUME: u8 = 4;
const SUB_GATE: u8 = 15;
const DRUM_VOLUME: u8 = 5;
const DRUM_GATE: u8 = 15;
const REVERB_VOLUME: u8 = 2;
const REVERB_GATE: u8 = 14;

/// Build one bar of steps: notes on every step, lane controls on step 0 for active lanes,
/// and the given timing overrides on step 0.
pub(crate) fn build_steps(
    rows: LaneRows<'_>,
    layout: Layout,
    tones: LaneTones,
    bass_quantize: u8,
    overrides: TimingOverrides,
) -> Result<Vec<Step>, GeneratorError> {
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    for (index, step) in steps.iter_mut().enumerate() {
        let at = rows.offset + index;
        step.melody.note = pitch_note(rows.melody[at]);
        step.bass.note = pitch_note(rows.bass[at]);
        if layout.sub {
            step.sub.note = pitch_note(rows.sub[at]);
        }
        if layout.drums {
            step.drums.note = drum_note(rows.drums[at])?;
        }
        if layout.reverb {
            step.reverb.note = pitch_note(rows.reverb[at]);
        }
    }

    // Step 0 always carries tone/volume/gate for every active lane, so a generated
    // pattern is self-contained.
    let first = &mut steps[0];
    first.speed = overrides.speed;
    first.meter = overrides.meter;
    first.step = overrides.step;
    set_controls(&mut first.melody, tones.melody, MELODY_VOLUME, MELODY_GATE);
    set_controls(&mut first.bass, tones.bass, BASS_VOLUME, bass_quantize);
    if layout.sub {
        set_controls(&mut first.sub, tones.sub, SUB_VOLUME, SUB_GATE);
    }
    if layout.drums {
        set_controls(&mut first.drums, tones.drums, DRUM_VOLUME, DRUM_GATE);
    }
    if layout.reverb {
        set_controls(&mut first.reverb, tones.melody, REVERB_VOLUME, REVERB_GATE);
    }
    Ok(steps)
}

pub(crate) fn pitch_note(value: Option<i16>) -> LaneNote {
    match value {
        Some(-1) => LaneNote::Rest,
        Some(note) if note >= 0 => LaneNote::Pitch(note as u8),
        _ => LaneNote::Hold,
    }
}

pub(crate) fn drum_note(value: Option<u8>) -> Result<LaneNote, GeneratorError> {
    match value {
        None => Ok(LaneNote::Hold),
        Some(key) => DrumKey::new(key)
            .map(LaneNote::DrumKey)
            .ok_or(GeneratorError::NoDrumKey(key)),
    }
}

fn set_controls(lane: &mut LaneStep, tone: ToneId, volume: u8, gate: u8) {
    lane.tone = Some(tone);
    lane.volume = Some(volume);
    lane.gate = Some(gate);
}

/// Convert stored melody steps back into the generator's raw melody values (rebuild).
pub(crate) fn melody_values(steps: &[Step]) -> Vec<Option<i16>> {
    steps
        .iter()
        .map(|step| match step.melody.note {
            LaneNote::Rest => Some(-1),
            LaneNote::Pitch(note) => Some(i16::from(note)),
            _ => None,
        })
        .collect()
}
