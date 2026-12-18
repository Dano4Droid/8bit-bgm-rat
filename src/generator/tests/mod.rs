//! Generation acceptance tests over the built-in library and synthetic fixtures.

use std::collections::HashSet;

use crate::model::bass::BassPattern;
use crate::model::chord::{Chord, ChordEntry, ChordMask, Role};
use crate::model::defaults::builtin_library;
use crate::model::ids::{ChordId, PatternId};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::note::LaneNote;
use crate::model::song::{GeneratorParams, PATTERN_STEPS, RowChoice, SongGenerator};
use crate::model::step::{Lane, Meter, Step};

use super::engine::Engine;
use super::spans::song_span_specs;
use super::steps::lane_tones;
use super::{
    GeneratedSong, GeneratorError, Timing, generate_pattern, generate_song, regenerate_pattern,
};

fn library() -> Library {
    builtin_library().expect("built-in defaults convert")
}

fn generator(library: &Library, bars: u16, chord: ChordId) -> SongGenerator {
    let preset = &library.presets[0];
    SongGenerator {
        preset: Some(preset.id),
        seed: 42,
        bars,
        share_identical: false,
        speed: preset.speed,
        meter: Meter::COMMON,
        step: 16,
        chord,
        bass: preset.bass,
        bass_quantize: preset.bass_quantize,
        bass_final_bar: 8,
        drums: preset.drums,
        drums_final_bar: 4,
        melo_tone: preset.melo_tone,
        sub_tone: preset.sub_tone,
        melo_lowest_note: preset.melo_lowest_note,
        melo_density: preset.melo_density,
        melo_use16: preset.melo_use16,
        transpose: 0,
        layout: preset.layout,
    }
}

fn params(library: &Library, layout: Layout) -> GeneratorParams {
    let mut params = GeneratorParams::from(&generator(library, 1, 0));
    params.layout = layout;
    params
}

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("fixture mask parses")
}

fn motif(chord: ChordId, bars: u16, entries: Vec<ChordEntry>) -> Chord {
    Chord {
        id: chord,
        name: "Test".into(),
        bars,
        entries,
    }
}

fn lane_pitches(steps: &[Step], lane: Lane) -> Vec<Option<u8>> {
    steps
        .iter()
        .map(|step| match step.lane(lane).note {
            LaneNote::Pitch(note) => Some(note),
            _ => None,
        })
        .collect()
}

mod final_rows;
mod freeze;
mod freeze_generation;
mod guards;
mod one_bar;
mod regen_rows;
mod regeneration;
mod regeneration_validation;
mod song;

fn song_chord(library: &Library) -> &Chord {
    library.chord(0).unwrap()
}
