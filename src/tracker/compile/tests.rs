use super::super::range::note_tokens;
use super::super::voice::shorten;
use super::*;
use crate::model::note::DrumKey;
use crate::model::step::LaneStep;
use crate::model::tone::Wave;

const SONG: &str = include_str!("../../../tests/fixtures/compile_song.json");
const EXPECTED: &str = include_str!("../../../tests/fixtures/compile_expected.json");

fn song() -> Song {
    serde_json::from_str(SONG).expect("fixture song parses")
}

#[test]
fn compiled_output_matches_the_python_sources_bytes() {
    let compiled = compile(&song()).expect("fixture compiles");
    let expected: serde_json::Value = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(serde_json::to_value(&compiled).unwrap(), expected);
}

#[test]
fn fixture_accumulates_timing_and_lane_state_across_the_slot_boundary() {
    let compiled = compile(&song()).unwrap();

    // 8 steps at speed 240 / 1/16 = 15 ticks each; speed 216 yields 13/14 ticks.
    assert_eq!(compiled.step_tick_offsets[0], 0);
    assert_eq!(compiled.step_tick_offsets[8], 120);
    assert_eq!(compiled.slot_tick_offsets, vec![0, 228, 444]);
    assert_eq!(compiled.step_tick_offsets[16], 228);
    assert_eq!(compiled.total_ticks(), 444);

    // Slot 1 step 0 omits lane controls, so slot 0's tone 0 / volume 6 persist.
    let slot_one = compiled.slice(1, 1, 0);
    assert_eq!(slot_one[0].tone, "T".repeat(216));
    assert_eq!(slot_one[0].volume.chars().next(), Some('6'));
}

#[test]
fn all_rest_lane_is_a_per_tick_r_run_and_notes_are_never_shortened() {
    let compiled = compile(&song()).unwrap();
    for channel in [2, 3] {
        let notes = &compiled.channels[channel].notes;
        assert_eq!(notes.len(), compiled.total_ticks());
        assert!(notes.chars().all(|note| note == 'r'));
    }
    // The shortened fields still collapse to one character.
    assert_eq!(compiled.channels[2].tone, "T");
    assert_eq!(compiled.channels[2].volume, "0");
}

#[test]
fn zero_tone_library_yields_typed_no_tone() {
    let mut song = song();
    song.libraries.tones.clear();
    assert_eq!(compile(&song), Err(CompileError::NoTone));
}

#[test]
fn missing_tone_id_is_reported_rather_than_panicking() {
    let mut song = song();
    song.patterns[0].steps[0].melody.tone = Some(ToneId::MAX);
    assert_eq!(compile(&song), Err(CompileError::MissingTone(ToneId::MAX)));
}

#[test]
fn range_slice_matches_the_source_range_sound_for_a_shortened_tone() {
    let compiled = compile(&song()).unwrap();
    let channel = &compiled.channels[0];
    // Slot 0 spans ticks 0..228; starting at tick 10 leaves 218 ticks.
    let sliced = compiled.slice(0, 0, 10);

    assert_eq!(sliced[0].tone, "T".repeat(218));
    assert_eq!(sliced[0].effect, "n".repeat(218));
    let volume: String = channel.volume.chars().skip(10).take(218).collect();
    assert_eq!(sliced[0].volume, volume);

    // Notes follow token count, preserving multi-character tokens.
    assert_eq!(note_tokens(&sliced[0].notes).count(), 218);
    let expected_notes: String = note_tokens(&channel.notes).skip(10).take(218).collect();
    assert_eq!(sliced[0].notes, expected_notes);
    assert!(sliced[0].notes.chars().count() > 218);
}

#[test]
fn slicing_the_final_tick_keeps_one_tick_per_field() {
    let compiled = compile(&song()).unwrap();
    let sliced = compiled.slice(0, 0, 227);
    assert_eq!(sliced[0].tone, "T");
    assert_eq!(sliced[0].effect, "n");
    assert_eq!(sliced[0].volume.len(), 1);
    assert_eq!(note_tokens(&sliced[0].notes).count(), 1);
}

fn tone7_as_square(song: &mut Song) {
    song.libraries.tones[1].wave = Wave::Square;
}

#[test]
fn layout_change_resets_channel_state_before_the_new_patterns_step_zero() {
    let mut song = song();
    tone7_as_square(&mut song);
    song.patterns[0].layout = Some(Layout::DRUMS);
    song.patterns[0].steps[0].drums = LaneStep {
        note: LaneNote::DrumKey(DrumKey::new(1).unwrap()),
        tone: Some(7),
        volume: Some(3),
        gate: Some(14),
    };
    song.patterns[1].layout = Some(Layout::SUB);
    song.patterns[1].steps[0].sub = LaneStep::pitch(36);

    let compiled = compile(&song).unwrap();
    let slot_two = compiled.slice(1, 1, 0);
    // A reset returns channel 2 to tone id 0 (triangle) and volume 7, so the sub
    // note cannot inherit the drum lane's square tone or volume 3.
    assert_eq!(slot_two[2].tone, "T".repeat(216));
    assert_eq!(slot_two[2].volume.chars().next(), Some('7'));
}

#[test]
fn drum_cells_resolve_the_instrument_by_key_and_walk_its_sweep() {
    let mut song = song();
    song.patterns[0].layout = Some(Layout::DRUMS);
    song.patterns[0].steps[0].drums = LaneStep {
        note: LaneNote::DrumKey(DrumKey::new(1).unwrap()),
        tone: Some(0),
        volume: None,
        gate: None,
    };
    song.arrangement.truncate(1);

    let compiled = compile(&song).unwrap();
    let drums = &compiled.channels[2];
    assert!(drums.notes.starts_with("c3c2"));
    assert_eq!(drums.tone.chars().next(), Some('N'));
}

#[test]
fn an_unchanged_layout_never_resets_at_the_slot_boundary() {
    let mut song = song();
    tone7_as_square(&mut song);
    song.patterns[0].steps[0].melody = LaneStep {
        note: LaneNote::Pitch(36),
        tone: Some(7),
        volume: Some(2),
        gate: Some(14),
    };

    let compiled = compile(&song).unwrap();
    let slot_two = compiled.slice(1, 1, 0);
    assert_eq!(slot_two[0].tone, "S".repeat(216));
    assert_eq!(slot_two[0].volume.chars().next(), Some('2'));
}

#[test]
fn layout_reset_keeps_the_tick_phase_so_rows_stay_aligned() {
    let mut song = song();
    song.patterns[0].steps[0].speed = Some(360);
    song.patterns[0].steps[1].speed = Some(240);
    song.patterns[0].steps[8].speed = None;
    song.patterns[1].layout = Some(Layout::SUB);
    song.patterns[1].steps[0].speed = Some(216);
    song.patterns[1].steps[7].speed = Some(240);
    song.patterns[1].steps[0].sub = LaneStep::pitch(36);

    let compiled = compile(&song).unwrap();
    // Slot 0 ends mid-tick (247.5); slot 1 begins with that phase, so a reset must
    // not restart its local tick at zero or its fields come up one tick short.
    assert_eq!(compiled.total_ticks(), 477);
    for channel in 0..CHANNELS {
        assert_eq!(
            note_tokens(&compiled.channels[channel].notes).count(),
            compiled.total_ticks(),
            "channel {channel}"
        );
    }
}

#[test]
fn initial_channel_state_uses_the_first_tone_not_tone_id_zero() {
    let mut song = song();
    song.libraries.tones.remove(0);
    song.libraries.tones[0].wave = Wave::Square;
    for pattern in &mut song.patterns {
        for step in &mut pattern.steps {
            for lane in Lane::ALL {
                step.lane_mut(lane).tone = None;
            }
        }
    }

    let compiled = compile(&song).unwrap();
    assert_eq!(compiled.channels[0].tone, "S");
    assert_eq!(compiled.channels[2].tone, "S");
}

#[test]
fn empty_arrangement_serializes_null_channels_like_the_source() {
    let mut song = song();
    song.arrangement.clear();
    let value = serde_json::to_value(compile(&song).unwrap()).unwrap();
    assert_eq!(value, serde_json::json!([null, null, null, null]));
}

#[test]
fn shorten_collapses_only_all_identical_fields() {
    assert_eq!(shorten("TTTT"), "T");
    assert_eq!(shorten("TTNT"), "TTNT");
    assert_eq!(shorten(""), "");
}
