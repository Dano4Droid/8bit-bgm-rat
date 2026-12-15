//! Effective lane and timing state at a tracker cursor position.
//!
//! Lane controls replay the arrangement from slot 0 up to the anchor slot, then the
//! target pattern's steps up to the cursor, so musical channel state carries across
//! slots. Timing does not: it resets to the song defaults at the anchor slot and then
//! resolves through the target pattern's own steps up to the cursor, so an earlier
//! slot's timing overrides never leak in. A pool pattern with no anchor resolves the
//! same way from the song defaults alone, like the compiler's per-slot reset.

use crate::model::ids::ToneId;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::{PATTERN_STEPS, Pattern, Song};
use crate::model::step::{Lane, LaneStep, Meter, Step};

/// A lane's resolved control state and the step's own note cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedLane {
    pub tone: ToneId,
    pub volume: u8,
    pub gate: u8,
    pub note: LaneNote,
    pub explicit_tone: bool,
    pub explicit_volume: bool,
    pub explicit_gate: bool,
}

/// The state the tracker shows at one cursor position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub speed: u16,
    pub meter: Meter,
    pub step: u8,
    pub speed_explicit: bool,
    pub meter_explicit: bool,
    pub step_explicit: bool,
    pub lanes: Vec<(Lane, ResolvedLane)>,
}

/// The four display lanes: melody and bass, active optionals, then inactive ones.
pub fn display_lanes(layout: Layout) -> Vec<Lane> {
    let mut lanes = vec![Lane::Melody, Lane::Bass];
    for lane in [Lane::Sub, Lane::Drums, Lane::Reverb] {
        if layout.is_active(lane) {
            lanes.push(lane);
        }
    }
    for lane in [Lane::Sub, Lane::Drums, Lane::Reverb] {
        if !layout.is_active(lane) && lanes.len() < 4 {
            lanes.push(lane);
        }
    }
    lanes.truncate(4);
    lanes
}

/// The pattern's effective layout.
pub fn effective_layout(song: &Song, pattern: &Pattern) -> Layout {
    pattern.layout.unwrap_or(song.generator.layout)
}

/// The effective timing `(speed, meter, step)` at `step` of `pattern`.
///
/// Timing resets to the song defaults at the pattern's start in every context
/// (song slot, tracker pool or anchor, preview), so this is the one timing
/// resolution every display and playback path shares; `step` clamps like
/// [`resolve`], so the pad row resolves step 15.
pub fn effective_timing(song: &Song, pattern: &Pattern, step: usize) -> (u16, Meter, u8) {
    let resolved = resolve(song, pattern, None, step);
    (resolved.speed, resolved.meter, resolved.step)
}

/// Whole BPM for a raw speed: `28800 / speed`, and `0` for a zero speed.
pub fn bpm(speed: u16) -> u16 {
    28800u16.checked_div(speed).unwrap_or(0)
}

fn default_tone(song: &Song) -> ToneId {
    song.libraries.tones.first().map_or(0, |tone| tone.id)
}

/// Resolve the state at `step` for `pattern`, optionally anchored at an arrangement slot.
pub fn resolve(song: &Song, pattern: &Pattern, anchor: Option<usize>, step: usize) -> Resolved {
    let mut speed = song.generator.speed;
    let mut meter = song.generator.meter;
    let mut step_den = song.generator.step;
    let tone = default_tone(song);
    let mut lane_states: [LaneStep; 5] = std::array::from_fn(|_| LaneStep::hold());
    for state in &mut lane_states {
        state.tone = Some(tone);
        state.volume = Some(7);
        state.gate = Some(16);
    }

    let target_slot = anchor.unwrap_or(0);
    let slot_count = anchor.map_or(1, |slot| {
        slot.min(song.arrangement.len().saturating_sub(1)) + 1
    });
    for slot in 0..slot_count {
        let is_target = anchor.is_none() || slot == target_slot;
        if is_target {
            // Timing resets to the song defaults at the target slot boundary
            // (before the pattern lookup, so a missing slot falls back to the
            // defaults); only the target pattern's own steps may move it from
            // there, up to the cursor. Earlier slots replay lanes only.
            speed = song.generator.speed;
            meter = song.generator.meter;
            step_den = song.generator.step;
        }
        let slot_pattern = if anchor.is_none() {
            pattern
        } else {
            match song.arrangement.get(slot).and_then(|id| song.pattern(*id)) {
                Some(slot_pattern) => slot_pattern,
                None => continue,
            }
        };
        let last_step = if is_target {
            step.min(PATTERN_STEPS - 1)
        } else {
            PATTERN_STEPS - 1
        };
        for row in 0..=last_step {
            let Some(source) = slot_pattern.steps.get(row) else {
                continue;
            };
            if is_target {
                apply_timing(source, &mut speed, &mut meter, &mut step_den);
            }
            apply_lane_controls(source, &mut lane_states);
        }
        if anchor.is_none() {
            break;
        }
    }

    let layout = effective_layout(song, pattern);
    let explicit = pattern.steps.get(step).copied().unwrap_or_default();
    let lanes = display_lanes(layout)
        .into_iter()
        .map(|lane| {
            let state = &lane_states[lane_index(lane)];
            let own = explicit.lane(lane);
            (
                lane,
                ResolvedLane {
                    tone: state.tone.unwrap_or(tone),
                    volume: state.volume.unwrap_or(7),
                    gate: state.gate.unwrap_or(16),
                    note: own.note,
                    explicit_tone: own.tone.is_some(),
                    explicit_volume: own.volume.is_some(),
                    explicit_gate: own.gate.is_some(),
                },
            )
        })
        .collect();

    Resolved {
        speed,
        meter,
        step: step_den,
        speed_explicit: explicit.speed.is_some(),
        meter_explicit: explicit.meter.is_some(),
        step_explicit: explicit.step.is_some(),
        lanes,
    }
}

fn lane_index(lane: Lane) -> usize {
    Lane::ALL
        .iter()
        .position(|candidate| *candidate == lane)
        .unwrap_or(0)
}

fn apply_timing(source: &Step, speed: &mut u16, meter: &mut Meter, step_den: &mut u8) {
    if let Some(value) = source.speed {
        *speed = value;
    }
    if let Some(value) = source.meter {
        *meter = value;
    }
    if let Some(value) = source.step {
        *step_den = value;
    }
}

fn apply_lane_controls(source: &Step, lanes: &mut [LaneStep; 5]) {
    for lane in Lane::ALL {
        let index = lane_index(lane);
        let input = source.lane(lane);
        if let Some(tone) = input.tone {
            lanes[index].tone = Some(tone);
        }
        if let Some(volume) = input.volume {
            lanes[index].volume = Some(volume);
        }
        if let Some(gate) = input.gate {
            lanes[index].gate = Some(gate);
        }
    }
}
