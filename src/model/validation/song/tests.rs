use super::*;
use crate::model::chord::ChordMask;
use crate::model::defaults::builtin_library;
use crate::model::layout::Layout;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::{
    FORMAT_VERSION, GeneratorParams, Pattern, PatternOrigin, Playback, SongGenerator, SongMetadata,
};
use crate::model::step::{LaneStep, Meter, Step};

fn generator() -> SongGenerator {
    SongGenerator {
        preset: Some(0),
        seed: 123456789,
        bars: 8,
        share_identical: true,
        speed: 216,
        meter: Meter::COMMON,
        step: 16,
        chord: 0,
        bass: 4,
        bass_quantize: 14,
        bass_final_bar: 8,
        drums: 4,
        drums_final_bar: 4,
        melo_tone: 11,
        sub_tone: 11,
        melo_lowest_note: 28,
        melo_density: 2,
        melo_use16: true,
        transpose: 0,
        layout: Layout::SUB_DRUMS,
    }
}

fn fixture() -> Song {
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    steps[0].melody = LaneStep {
        note: LaneNote::Pitch(36),
        tone: Some(11),
        volume: Some(6),
        gate: Some(14),
    };
    steps[0].bass = LaneStep {
        note: LaneNote::Hold,
        tone: Some(14),
        volume: Some(7),
        gate: Some(14),
    };
    steps[0].drums = LaneStep::drum(DrumKey::new(1).unwrap());

    Song {
        format: SONG_FORMAT.into(),
        version: FORMAT_VERSION,
        libraries: builtin_library().unwrap(),
        metadata: SongMetadata::default(),
        generator: generator(),
        patterns: vec![Pattern {
            id: 0,
            name: "Verse".into(),
            chord_spans: vec![ChordSpan::new(0, ChordMask::parse("209019030909").unwrap())],
            layout: None,
            origin: None,
            steps,
        }],
        arrangement: vec![0],
        playback: Playback::default(),
    }
}

#[test]
fn a_well_formed_song_passes() {
    validate_song(&fixture()).unwrap();
}

#[test]
fn wrong_format_and_version_are_rejected() {
    let mut song = fixture();
    song.format = "something-else".into();
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::Format {
            found: "something-else".into(),
            expected: SONG_FORMAT
        })
    );

    let mut song = fixture();
    song.version = 2;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::Version { found: 2 })
    );
}

#[test]
fn template_header_and_library_are_validated() {
    let template = Template::new(builtin_library().unwrap());
    validate_template(&template).unwrap();

    let mut broken = template.clone();
    broken.format = SONG_FORMAT.into();
    assert!(matches!(
        validate_template(&broken),
        Err(ValidationError::Format { .. })
    ));

    let mut broken = template;
    broken.version = 99;
    assert_eq!(
        validate_template(&broken),
        Err(ValidationError::Version { found: 99 })
    );
}

#[test]
fn invalid_song_layout_is_rejected() {
    let mut song = fixture();
    song.generator.layout = Layout {
        sub: true,
        drums: false,
        reverb: true,
    };
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::LayoutSubWithReverb {
            context: "generator".into()
        })
    );
}

#[test]
fn invalid_pattern_layout_is_rejected() {
    let mut song = fixture();
    song.patterns[0].layout = Some(Layout {
        sub: true,
        drums: false,
        reverb: true,
    });
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::LayoutSubWithReverb {
            context: "pattern 0".into()
        })
    );
}

#[test]
fn bars_must_be_in_range() {
    let mut song = fixture();
    song.generator.bars = 0;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            context: "generator".into(),
            field: "bars",
            value: 0,
            allowed: "1..=256"
        })
    );
}

#[test]
fn final_bars_must_be_in_range_for_the_generator_and_origin_snapshots() {
    let mut song = fixture();
    song.generator.bass_final_bar = 257;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            context: "generator".into(),
            field: "bass_final_bar",
            value: 257,
            allowed: "0..=256"
        })
    );

    let mut song = fixture();
    song.generator.drums_final_bar = 257;
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            field: "drums_final_bar",
            value: 257,
            ..
        })
    ));

    let mut song = fixture();
    song.patterns[0].origin = Some(PatternOrigin {
        seed: 1,
        params: GeneratorParams::from(&song.generator),
        bass_row: crate::model::song::RowChoice::Basic,
        drums_row: crate::model::song::RowChoice::Basic,
        entries: Vec::new(),
    });
    song.patterns[0]
        .origin
        .as_mut()
        .unwrap()
        .params
        .drums_final_bar = 257;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            context: "pattern 0 origin.params".into(),
            field: "drums_final_bar",
            value: 257,
            allowed: "0..=256"
        })
    );
}

#[test]
fn song_default_speed_must_come_from_the_source_list() {
    let mut song = fixture();
    song.generator.speed = 100;
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange { field: "speed", .. })
    ));
}

#[test]
fn step_speed_override_accepts_120_to_432() {
    let mut song = fixture();
    song.patterns[0].steps[0].speed = Some(432);
    validate_song(&song).unwrap();
    song.patterns[0].steps[0].speed = Some(433);
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange { field: "speed", .. })
    ));
}

#[test]
fn generator_references_must_resolve() {
    let mut song = fixture();
    song.generator.chord = 999;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MissingReference {
            context: "generator".into(),
            kind: "chord",
            id: 999
        })
    );
}

#[test]
fn origin_params_references_must_resolve() {
    let mut song = fixture();
    song.patterns[0].origin = Some(PatternOrigin {
        seed: 1,
        params: GeneratorParams::from(&song.generator),
        bass_row: crate::model::song::RowChoice::Basic,
        drums_row: crate::model::song::RowChoice::Basic,
        entries: Vec::new(),
    });
    song.patterns[0].origin.as_mut().unwrap().params.melo_tone = 99;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MissingReference {
            context: "pattern 0 origin.params".into(),
            kind: "melo_tone",
            id: 99
        })
    );
}

#[test]
fn lane_tone_ids_must_resolve() {
    let mut song = fixture();
    song.patterns[0].steps[3].reverb.tone = Some(99);
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MissingReference {
            context: "pattern 0 step 3.reverb".into(),
            kind: "tone",
            id: 99
        })
    );
}

#[test]
fn drum_keys_must_match_an_instrument() {
    let mut song = fixture();
    song.patterns[0].steps[2].drums = LaneStep::drum(DrumKey::new(15).unwrap());
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MissingDrumKey {
            context: "pattern 0 step 2.drums".into(),
            key: 15
        })
    );
}

#[test]
fn lane_volume_and_gate_ranges_are_checked() {
    let mut song = fixture();
    song.patterns[0].steps[0].melody.volume = Some(8);
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            field: "volume",
            ..
        })
    ));

    let mut song = fixture();
    song.patterns[0].steps[0].melody.gate = Some(0);
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange { field: "gate", .. })
    ));
}

#[test]
fn patterns_must_have_exactly_sixteen_steps() {
    let mut song = fixture();
    song.patterns[0].steps.pop();
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::WrongStepCount {
            context: "pattern 0".into(),
            field: "steps",
            expected: 16,
            found: 15
        })
    );
}

#[test]
fn duplicate_pattern_ids_are_rejected() {
    let mut song = fixture();
    let mut duplicate = song.patterns[0].clone();
    duplicate.name = "Verse 2".into();
    song.patterns.push(duplicate);
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::DuplicatePatternId { id: 0 })
    );
}

#[test]
fn chord_spans_must_start_at_zero_ascend_and_stay_inside_the_bar() {
    let mut song = fixture();
    song.patterns[0].chord_spans[0].loc = 8;
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::ChordSpansStart {
            context: "pattern 0".into()
        })
    );

    let mut song = self::fixture();
    let mask = ChordMask::parse("209019030909").unwrap();
    song.patterns[0].chord_spans = vec![ChordSpan::new(0, mask), ChordSpan::new(0, mask)];
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::ChordSpansSorted {
            context: "pattern 0".into()
        })
    );

    let mut song = self::fixture();
    song.patterns[0].chord_spans = vec![ChordSpan::new(0, mask), ChordSpan::new(16, mask)];
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::ChordSpanLoc {
            context: "pattern 0".into(),
            loc: 16
        })
    );
}

#[test]
fn chord_span_masks_and_bases_are_checked() {
    let mut song = fixture();
    song.patterns[0].chord_spans[0].notes = ChordMask::parse("900000000009").unwrap();
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MaskWithoutRequiredTone {
            context: "pattern 0".into(),
            field: "chord_spans.notes"
        })
    );

    let mut song = fixture();
    song.patterns[0].chord_spans[0].base = Some(1);
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::InvalidChordBase {
            context: "pattern 0".into(),
            field: "chord_spans.base",
            base: 1
        })
    );
}

#[test]
fn arrangement_must_reference_existing_patterns() {
    let mut song = fixture();
    song.arrangement = vec![0, 7];
    assert_eq!(
        validate_song(&song),
        Err(ValidationError::MissingPatternReference {
            context: "arrangement".into(),
            id: 7
        })
    );
}

#[test]
fn playback_range_must_fit_the_arrangement() {
    let mut song = fixture();
    song.playback.play_end = 1;
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            field: "play_end",
            ..
        })
    ));

    let mut song = fixture();
    song.arrangement.clear();
    song.playback.play_end = 0;
    validate_song(&song).unwrap();
    song.playback.play_end = 1;
    assert!(matches!(
        validate_song(&song),
        Err(ValidationError::OutOfRange {
            field: "play_start",
            ..
        })
    ));
}

#[test]
fn empty_pattern_and_manual_origin_are_legal() {
    let mut song = fixture();
    song.patterns[0].chord_spans.clear();
    song.patterns[0].steps = vec![Step::empty(); PATTERN_STEPS];
    validate_song(&song).unwrap();
}
