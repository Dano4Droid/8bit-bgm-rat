//! Song-level generation tests.

use super::*;

#[test]
fn seed_and_repeat_sharing_are_deterministic() {
    let library = library();
    let mut generator = generator(&library, 12, 0);
    generator.seed = 42;

    let first = generate_song(&generator, &library).expect("generation succeeds");
    assert_eq!(first.arrangement.len(), 12);
    // Built-in progression 0 repeats bars 5 and 6 (loc 64/80) from bars 1 and 2 (loc 0/16).
    assert_eq!(first.arrangement[4], first.arrangement[0]);
    assert_eq!(first.arrangement[5], first.arrangement[1]);

    let second = generate_song(&generator, &library).expect("generation succeeds");
    assert_eq!(first.patterns, second.patterns);
    assert_eq!(first.arrangement, second.arrangement);

    generator.seed = 43;
    let changed = generate_song(&generator, &library).expect("generation succeeds");
    assert_ne!(first.patterns, changed.patterns);
    assert_ne!(
        serde_json::to_string(&first.patterns).unwrap(),
        serde_json::to_string(&changed.patterns).unwrap()
    );
}

#[test]
fn every_validated_span_covers_its_required_pitch_classes() {
    let library = library();
    let generator = generator(&library, 12, 0);
    let song = generate_song(&generator, &library).expect("generation succeeds");
    let total_len = 12 * 16;
    let specs = song_span_specs(library.chord(0).unwrap(), total_len).unwrap();

    let mut melody = Vec::new();
    let mut sub = Vec::new();
    for id in &song.arrangement {
        let pattern = song.pattern(*id).expect("arrangement ids resolve");
        melody.extend(lane_pitches(&pattern.steps, Lane::Melody));
        sub.extend(lane_pitches(&pattern.steps, Lane::Sub));
    }
    assert_eq!(melody.len(), total_len);

    let final_start = specs.last().unwrap().loc;
    for (idx, spec) in specs.iter().enumerate() {
        if spec.repeat.is_some() {
            continue;
        }
        let end = specs.get(idx + 1).map_or(total_len, |next| next.loc);
        if spec.loc >= final_start {
            // The final span is never validated.
            continue;
        }
        let required: Vec<u8> = spec
            .notes
            .roles()
            .iter()
            .enumerate()
            .filter(|(_, role)| **role == Role::Required)
            .map(|(index, _)| index as u8)
            .collect();
        for pitch_class in required {
            let found = (spec.loc..end).any(|loc| {
                melody[loc].is_some_and(|note| note % 12 == pitch_class)
                    || sub[loc].is_some_and(|note| note % 12 == pitch_class)
            });
            assert!(
                found,
                "span {idx} at {} misses required pitch class {pitch_class}",
                spec.loc
            );
        }
    }

    for id in &song.arrangement {
        let pattern = song.pattern(*id).unwrap();
        for step in &pattern.steps {
            for lane in Lane::ALL {
                if let LaneNote::Pitch(note) = step.lane(lane).note {
                    assert!(note <= 59, "pitch {note} outside 0..=59");
                }
            }
        }
    }
}

#[test]
fn mid_bar_progression_keeps_two_spans_and_regenerates_deterministically() {
    let library = library();
    let generator = generator(&library, 4, 5);
    let song = generate_song(&generator, &library).expect("generation succeeds");
    let pattern_id = song.arrangement[3];
    let pattern = song.pattern(pattern_id).expect("bar 3 pattern");
    let locs: Vec<u8> = pattern.chord_spans.iter().map(|span| span.loc).collect();
    assert_eq!(locs, vec![0, 8], "bar 3 of progression 5 changes mid-bar");

    let params = pattern.origin.as_ref().unwrap().params.clone();
    let chord = library.chord(5).unwrap();
    let timing = Timing::from(&generator);
    let first = regenerate_pattern(pattern, &params, &library, chord, 9001, timing)
        .expect("one-bar regeneration succeeds");
    let second = regenerate_pattern(pattern, &params, &library, chord, 9001, timing)
        .expect("one-bar regeneration succeeds");
    assert_eq!(first.steps, second.steps);
    assert_eq!(first.id, pattern.id);
    assert_eq!(first.chord_spans, pattern.chord_spans);
}

#[test]
fn share_identical_toggle_controls_accidental_duplicates() {
    let library = library();
    let mut params = params(&library, Layout::NONE);
    params.share_identical = false;
    // Equal row choices for every bar: this fixture tests sharing of identical
    // content, not choice-inclusive sharing.
    params.bass_final_bar = 0;
    params.drums_final_bar = 0;
    let progression = motif(
        91,
        4,
        vec![ChordEntry::notes(0, mask("209019030909"), None)],
    );
    let total_len = 4 * 16;
    let specs = song_span_specs(&progression, total_len).unwrap();
    let tones = lane_tones(&library, params.melo_tone, params.sub_tone).unwrap();

    let mut engine = Engine::new(params.clone(), &library, specs.clone(), total_len, 7).unwrap();
    engine.melody = vec![Some(40); total_len];
    engine.bass = vec![Some(36); total_len];
    engine.sub = vec![None; total_len];
    let (patterns, arrangement) =
        crate::generator::song::split(&mut engine, &params, 7, tones).unwrap();
    assert_eq!(patterns.len(), 4);
    assert_eq!(arrangement, (0..4).collect::<Vec<PatternId>>());

    params.share_identical = true;
    let mut engine = Engine::new(params.clone(), &library, specs, total_len, 7).unwrap();
    engine.melody = vec![Some(40); total_len];
    engine.bass = vec![Some(36); total_len];
    engine.sub = vec![None; total_len];
    let (patterns, arrangement) =
        crate::generator::song::split(&mut engine, &params, 7, tones).unwrap();
    assert_eq!(patterns.len(), 1);
    assert_eq!(arrangement, vec![0, 0, 0, 0]);
}

#[test]
fn meter_and_step_write_beat_and_tick() {
    let library = library();
    let mut generator = generator(&library, 2, 0);
    generator.meter = Meter { num: 3, den: 4 };
    generator.step = 8;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    assert_eq!(song.timing.beat(), 36);
    assert_eq!(song.timing.tick(), 6);
}

#[test]
fn step_zero_controls_follow_the_tone_fallbacks() {
    let library = library();
    let generator = generator(&library, 2, 0);
    let params = GeneratorParams::from(&generator);
    let song = generate_song(&generator, &library).expect("generation succeeds");
    let pattern = &song.patterns[0];
    let step = &pattern.steps[0];
    assert_eq!(step.melody.tone, Some(params.melo_tone));
    assert_eq!(step.melody.volume, Some(6));
    assert_eq!(step.melody.gate, Some(14));
    assert_eq!(step.bass.tone, Some(7));
    assert_eq!(step.bass.volume, Some(7));
    assert_eq!(step.bass.gate, Some(params.bass_quantize));
}

#[test]
fn repeat_span_maps_to_the_source_bar_and_shares_ids() {
    let library = library();
    let mut generator = generator(&library, 6, 0);
    generator.bars = 6;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    // Repeat entries at loc 64 and 80 in the 8-bar progression: bars 5 and 6.
    assert_eq!(song.arrangement[4], song.arrangement[0]);
    assert_eq!(song.arrangement[5], song.arrangement[1]);
    assert_ne!(song.arrangement[3], song.arrangement[4]);
}

#[test]
fn instrumented_tone_fallbacks_use_the_first_tone_when_missing() {
    let mut library = library();
    library.tones.retain(|tone| tone.id != 7 && tone.id != 15);
    library.tones[0].id = 77;
    let mut generator = generator(&library, 1, 0);
    generator.layout = Layout::DRUMS;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    let step = &song.patterns[0].steps[0];
    assert_eq!(step.bass.tone, Some(77));
    assert_eq!(step.drums.tone, Some(77));
}

#[test]
fn generated_patterns_store_resolved_chord_spans_and_origin() {
    let library = library();
    let generator = generator(&library, 3, 0);
    let song = generate_song(&generator, &library).expect("generation succeeds");
    for pattern in &song.patterns {
        assert!(!pattern.chord_spans.is_empty());
        assert_eq!(pattern.chord_spans[0].loc, 0);
        assert_eq!(pattern.layout, None);
        let origin = pattern.origin.as_ref().expect("origin stored");
        assert_eq!(origin.params.layout, generator.layout);
    }
    let mut seen: HashSet<PatternId> = HashSet::new();
    for id in &song.arrangement {
        seen.insert(*id);
    }
    assert_eq!(seen.len(), song.patterns.len());
}

#[test]
fn spans_backfill_the_start_and_extend_across_the_cycle() {
    let progression = motif(
        93,
        2,
        vec![
            ChordEntry::notes(8, mask("209019030909"), None),
            ChordEntry::notes(16, mask("901093090920"), None),
            ChordEntry::repeat(24, 0),
        ],
    );
    let specs = song_span_specs(&progression, 4 * 16).unwrap();
    let locs: Vec<usize> = specs.iter().map(|spec| spec.loc).collect();
    assert_eq!(locs, vec![0, 16, 24, 40, 48, 56]);
    // The first entry back-fills step 0; the cycle's last span reaches the next cycle.
    assert_eq!(specs[2].repeat, Some(0));
    assert_eq!(specs[2].notes, specs[0].notes);
    assert_eq!(specs[5].repeat, Some(3));
}

/// The stored bass/drums rows of the pattern each bar ended up referencing, in bar order.
fn rows_by_bar(song: &GeneratedSong) -> Vec<(RowChoice, RowChoice)> {
    song.arrangement
        .iter()
        .map(|id| {
            let origin = song
                .pattern(*id)
                .expect("arrangement ids resolve")
                .origin
                .as_ref()
                .expect("generated patterns carry provenance");
            (origin.bass_row, origin.drums_row)
        })
        .collect()
}

#[test]
fn default_final_bars_choose_the_same_rows_as_the_old_fixed_rules() {
    let library = library();
    let generator = generator(&library, 12, 0);
    assert_eq!(generator.bass_final_bar, 8);
    assert_eq!(generator.drums_final_bar, 4);
    let song = generate_song(&generator, &library).expect("generation succeeds");

    // The old rules stated directly: bass final from bar 8, drums final on every
    // fourth bar. Repeat bars 5 and 6 carry their source bars' choices, which the
    // old rules compute identically for those bars.
    let expected: Vec<(RowChoice, RowChoice)> = (1..=12)
        .map(|bar| {
            (
                if bar >= 8 {
                    RowChoice::Final
                } else {
                    RowChoice::Basic
                },
                if bar % 4 == 0 {
                    RowChoice::Final
                } else {
                    RowChoice::Basic
                },
            )
        })
        .collect();
    assert_eq!(rows_by_bar(&song), expected);
}

#[test]
fn chosen_final_start_bars_move_the_bass_and_drum_rows() {
    let library = library();
    let mut generator = generator(&library, 4, 0);
    generator.bass_final_bar = 3;
    generator.drums_final_bar = 2;
    let song = generate_song(&generator, &library).expect("generation succeeds");

    assert_eq!(
        rows_by_bar(&song),
        vec![
            (RowChoice::Basic, RowChoice::Basic),
            (RowChoice::Basic, RowChoice::Final),
            (RowChoice::Final, RowChoice::Basic),
            (RowChoice::Final, RowChoice::Basic),
        ]
    );
    for pattern in &song.patterns {
        let params = &pattern.origin.as_ref().unwrap().params;
        assert_eq!(params.bass_final_bar, 3);
        assert_eq!(params.drums_final_bar, 2);
    }
}

#[test]
fn zero_or_beyond_length_final_bars_never_use_final() {
    let library = library();
    let mut generator = generator(&library, 8, 0);
    generator.bass_final_bar = 0;
    generator.drums_final_bar = 0;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    assert_eq!(
        rows_by_bar(&song),
        vec![(RowChoice::Basic, RowChoice::Basic); 8]
    );

    generator.bass_final_bar = 9;
    generator.drums_final_bar = 100;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    assert_eq!(
        rows_by_bar(&song),
        vec![(RowChoice::Basic, RowChoice::Basic); 8]
    );
}

#[test]
fn repeat_bars_carry_the_source_bars_row_choices() {
    let library = library();
    let mut generator = generator(&library, 8, 0);
    // Bar 6 would choose final for both lanes, but it repeats bar 2.
    generator.bass_final_bar = 6;
    generator.drums_final_bar = 6;
    let song = generate_song(&generator, &library).expect("generation succeeds");

    assert_eq!(song.arrangement[5], song.arrangement[1]);
    let repeated = song.pattern(song.arrangement[5]).unwrap();
    let origin = repeated.origin.as_ref().unwrap();
    assert_eq!(origin.bass_row, RowChoice::Basic);
    assert_eq!(origin.drums_row, RowChoice::Basic);
    assert_eq!(origin.params.bass_final_bar, 6);
    assert_eq!(origin.params.drums_final_bar, 6);
    // Bar 6 itself, read through the arrangement, shows the carried choices.
    assert_eq!(rows_by_bar(&song)[5], (RowChoice::Basic, RowChoice::Basic));
}

#[test]
fn identical_content_with_different_row_choices_is_not_shared() {
    let library = library();
    let mut params = params(&library, Layout::NONE);
    params.share_identical = true;
    params.bass_final_bar = 0;
    params.drums_final_bar = 0;
    let progression = motif(
        91,
        4,
        vec![ChordEntry::notes(0, mask("209019030909"), None)],
    );
    let total_len = 4 * 16;
    let specs = song_span_specs(&progression, total_len).unwrap();
    let tones = lane_tones(&library, params.melo_tone, params.sub_tone).unwrap();

    let mut engine = Engine::new(params.clone(), &library, specs, total_len, 7).unwrap();
    engine.melody = vec![Some(40); total_len];
    engine.bass = vec![Some(36); total_len];
    engine.sub = vec![None; total_len];
    engine.row_choices = vec![
        (RowChoice::Basic, RowChoice::Basic),
        (RowChoice::Basic, RowChoice::Basic),
        (RowChoice::Basic, RowChoice::Basic),
        (RowChoice::Final, RowChoice::Final),
    ];
    let (patterns, arrangement) =
        crate::generator::song::split(&mut engine, &params, 7, tones).unwrap();

    assert_eq!(arrangement, vec![0, 0, 0, 1]);
    assert_eq!(patterns.len(), 2);
    // The steps really are identical; only the recorded rows keep them apart.
    assert_eq!(patterns[0].steps, patterns[1].steps);
    assert_eq!(
        patterns[0].origin.as_ref().unwrap().bass_row,
        RowChoice::Basic
    );
    assert_eq!(
        patterns[1].origin.as_ref().unwrap().bass_row,
        RowChoice::Final
    );
    assert_eq!(
        patterns[1].origin.as_ref().unwrap().drums_row,
        RowChoice::Final
    );
}

#[test]
fn a_later_final_bar_cannot_adopt_a_repeat_bars_pattern() {
    let library = library();
    let mut params = params(&library, Layout::NONE);
    params.share_identical = true;
    // Bar 2 repeats bar 1 and bar 6 repeats bar 5. Every manually laid lane is
    // identical, so only the row choices can keep the patterns apart.
    let progression = motif(
        94,
        4,
        vec![
            ChordEntry::notes(0, mask("209019030909"), None),
            ChordEntry::repeat(16, 0),
        ],
    );
    let total_len = 6 * 16;
    let specs = song_span_specs(&progression, total_len).unwrap();
    let tones = lane_tones(&library, params.melo_tone, params.sub_tone).unwrap();

    let mut engine = Engine::new(params.clone(), &library, specs, total_len, 7).unwrap();
    engine.melody = vec![Some(40); total_len];
    engine.bass = vec![Some(36); total_len];
    engine.sub = vec![None; total_len];
    engine.row_choices = vec![
        (RowChoice::Basic, RowChoice::Basic),
        // Bar 2 is a repeat: whatever its own row says, it carries bar 1's.
        (RowChoice::Final, RowChoice::Final),
        (RowChoice::Basic, RowChoice::Basic),
        (RowChoice::Basic, RowChoice::Basic),
        // Bar 5 is content-identical to bars 1-4 but on the final rows.
        (RowChoice::Final, RowChoice::Final),
        // Bar 6 repeats bar 5, so it carries bar 5's final choices.
        (RowChoice::Basic, RowChoice::Basic),
    ];
    let (patterns, arrangement) =
        crate::generator::song::split(&mut engine, &params, 7, tones).unwrap();

    assert_eq!(arrangement, vec![0, 0, 0, 0, 1, 1]);
    assert_eq!(patterns.len(), 2);
    assert_eq!(patterns[0].steps, patterns[1].steps);
    let repeated_origin = patterns[1].origin.as_ref().unwrap();
    assert_eq!(repeated_origin.bass_row, RowChoice::Final);
    assert_eq!(repeated_origin.drums_row, RowChoice::Final);
}
