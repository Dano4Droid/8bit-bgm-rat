//! Song and template validation: header, generator fields, patterns, arrangement and
//! transport ranges.

use super::super::chord::ChordSpan;
use super::super::library::Library;
use super::super::song::{
    BARS_MAX, BARS_MIN, GeneratorParams, PATTERN_STEPS, SONG_FORMAT, Song, SongGenerator,
};
use super::super::template::{TEMPLATE_FORMAT, Template};
use super::{
    GeneratorRanges, GeneratorRefs, ValidationError, check_base, check_generator_ranges,
    check_generator_references, check_header, check_layout, check_step, validate_library,
};

/// Validate a template document: header, then the library bundle.
pub fn validate_template(template: &Template) -> Result<(), ValidationError> {
    check_header(&template.format, TEMPLATE_FORMAT, template.version)?;
    validate_library(&template.libraries)
}

/// Validate a whole song document. Pure: nothing is mutated or written.
pub fn validate_song(song: &Song) -> Result<(), ValidationError> {
    check_header(&song.format, SONG_FORMAT, song.version)?;
    validate_library(&song.libraries)?;
    check_generator(song)?;
    check_patterns(song)?;
    check_arrangement(song)?;
    check_playback(song)
}

fn check_generator(song: &Song) -> Result<(), ValidationError> {
    let generator = &song.generator;
    let context = "generator";
    if !(BARS_MIN..=BARS_MAX).contains(&generator.bars) {
        return Err(ValidationError::OutOfRange {
            context: context.into(),
            field: "bars",
            value: i64::from(generator.bars),
            allowed: "1..=256",
        });
    }
    check_generator_ranges(GeneratorRanges {
        context,
        speed: generator.speed,
        meter: generator.meter,
        step: generator.step,
        bass_quantize: generator.bass_quantize,
        melo_lowest_note: generator.melo_lowest_note,
        melo_density: generator.melo_density,
        transpose: generator.transpose,
        layout: generator.layout,
    })?;
    check_references(context, &song.libraries, generator)
}

fn check_params(
    context: &str,
    library: &Library,
    params: &GeneratorParams,
) -> Result<(), ValidationError> {
    check_generator_ranges(GeneratorRanges {
        context,
        speed: params.speed,
        meter: params.meter,
        step: params.step,
        bass_quantize: params.bass_quantize,
        melo_lowest_note: params.melo_lowest_note,
        melo_density: params.melo_density,
        transpose: params.transpose,
        layout: params.layout,
    })?;
    check_generator_references(
        context,
        library,
        GeneratorRefs {
            preset: params.preset,
            chord: params.chord,
            bass: params.bass,
            drums: params.drums,
            melo_tone: params.melo_tone,
            sub_tone: params.sub_tone,
        },
    )
}

fn check_references(
    context: &str,
    library: &Library,
    generator: &SongGenerator,
) -> Result<(), ValidationError> {
    check_generator_references(
        context,
        library,
        GeneratorRefs {
            preset: generator.preset,
            chord: generator.chord,
            bass: generator.bass,
            drums: generator.drums,
            melo_tone: generator.melo_tone,
            sub_tone: generator.sub_tone,
        },
    )
}

fn check_patterns(song: &Song) -> Result<(), ValidationError> {
    let mut ids = std::collections::HashSet::new();
    for pattern in &song.patterns {
        if !ids.insert(pattern.id) {
            return Err(ValidationError::DuplicatePatternId { id: pattern.id });
        }
    }
    for pattern in &song.patterns {
        let context = format!("pattern {}", pattern.id);
        if pattern.steps.len() != PATTERN_STEPS {
            return Err(ValidationError::WrongStepCount {
                context,
                field: "steps",
                expected: PATTERN_STEPS,
                found: pattern.steps.len(),
            });
        }
        if let Some(layout) = pattern.layout {
            check_layout(&context, layout)?;
        }
        check_chord_spans(&context, &pattern.chord_spans)?;
        if let Some(origin) = &pattern.origin {
            check_params(
                &format!("{context} origin.params"),
                &song.libraries,
                &origin.params,
            )?;
        }
        for (index, step) in pattern.steps.iter().enumerate() {
            check_step(&song.libraries, &format!("{context} step {index}"), step)?;
        }
    }
    Ok(())
}

fn check_chord_spans(context: &str, spans: &[ChordSpan]) -> Result<(), ValidationError> {
    let Some(first) = spans.first() else {
        return Ok(());
    };
    if first.loc != 0 {
        return Err(ValidationError::ChordSpansStart {
            context: context.into(),
        });
    }
    let mut previous: Option<u8> = None;
    for span in spans {
        if span.loc >= 16 {
            return Err(ValidationError::ChordSpanLoc {
                context: context.into(),
                loc: span.loc,
            });
        }
        if previous.is_some_and(|previous| span.loc <= previous) {
            return Err(ValidationError::ChordSpansSorted {
                context: context.into(),
            });
        }
        previous = Some(span.loc);
        if !span.notes.has_required_or_tone() {
            return Err(ValidationError::MaskWithoutRequiredTone {
                context: context.into(),
                field: "chord_spans.notes",
            });
        }
        check_base(context, "chord_spans.base", &span.notes, span.base)?;
    }
    Ok(())
}

fn check_arrangement(song: &Song) -> Result<(), ValidationError> {
    for id in &song.arrangement {
        if song.pattern(*id).is_none() {
            return Err(ValidationError::MissingPatternReference {
                context: "arrangement".into(),
                id: *id,
            });
        }
    }
    Ok(())
}

fn check_playback(song: &Song) -> Result<(), ValidationError> {
    let playback = &song.playback;
    let length = song.arrangement.len();
    if length == 0 {
        if playback.play_start != 0 || playback.play_end != 0 {
            return Err(ValidationError::OutOfRange {
                context: "playback".into(),
                field: "play_start",
                value: playback.play_start as i64,
                allowed: "0 and 0 while the arrangement is empty",
            });
        }
        return Ok(());
    }
    if playback.play_start > playback.play_end {
        return Err(ValidationError::OutOfRange {
            context: "playback".into(),
            field: "play_start",
            value: playback.play_start as i64,
            allowed: "0 <= play_start <= play_end < arrangement length",
        });
    }
    if playback.play_end >= length {
        return Err(ValidationError::OutOfRange {
            context: "playback".into(),
            field: "play_end",
            value: playback.play_end as i64,
            allowed: "0 <= play_start <= play_end < arrangement length",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::bass::BassRow;
    use crate::model::chord::ChordMask;
    use crate::model::defaults::builtin_library;
    use crate::model::drum::DrumRow;
    use crate::model::ids::PatternId;
    use crate::model::layout::Layout;
    use crate::model::note::{DrumKey, LaneNote, LaneStep, Meter, Step};
    use crate::model::song::{FORMAT_VERSION, Pattern, PatternOrigin, Playback, SongMetadata};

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
            drums: 4,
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

    #[test]
    fn bass_and_drum_rows_stay_sixteen_cells_by_construction() {
        let _: BassRow = [None; 16];
        let _: DrumRow = [None; 16];
        let _: PatternId = 0;
    }
}
