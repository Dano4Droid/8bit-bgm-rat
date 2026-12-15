//! Whole-song final-row settings: row rules, provenance and choice-inclusive sharing.

use super::*;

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
