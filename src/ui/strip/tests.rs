//! Seam 4: strip geometry and hit-testing.

use ratatui::layout::Rect;

use super::*;
use crate::model::ids::ToneId;

fn input<'a>(area: Rect, octave: u8) -> StripInput<'a> {
    StripInput {
        area,
        input_octave: octave,
        song_name: "",
        melody_low: None,
        preset_low: None,
        instruments: &[],
        step: None,
        cursor: None,
    }
}

fn instrument(id: u32, key: u8, abbr: &str) -> Instrument {
    Instrument {
        id,
        key,
        abbr: abbr.to_owned(),
        name: String::new(),
        wave: crate::model::tone::Wave::Noise,
        notes: vec![36],
        decay: 8,
        sustain: 0,
        velocity: 100,
    }
}

#[test]
fn the_input_band_is_exactly_twelve_notes_at_every_octave() {
    for octave in 0..=4u8 {
        let mut markers = MarkerCells::default();
        let layout = layout(input(Rect::new(0, 0, 100, 10), octave), &mut markers);
        assert_eq!(layout.band, octave * 12..=octave * 12 + 11);
        assert_eq!(layout.band.clone().count(), 12);
    }
}

#[test]
fn the_band_never_leaves_the_keyboard() {
    let mut markers = MarkerCells::default();
    for octave in [0u8, 4] {
        let layout = layout(input(Rect::new(0, 0, 100, 10), octave), &mut markers);
        assert!(*layout.band.end() < KEYBOARD_NOTES);
    }
}

#[test]
fn arrows_sit_outside_the_key_band_so_keys_are_never_overwritten() {
    let area = Rect::new(3, 0, 100, 10);
    let mut markers = MarkerCells::default();
    let layout = layout(input(area, 2), &mut markers);
    assert_eq!(layout.keys.len(), KEYBOARD_NOTES as usize);
    for key in &layout.keys {
        assert!(key.x >= area.x + ARROW_CELLS, "{key:?}");
        assert!(key.x + key.width <= area.x + ARROW_CELLS + KEY_BAND_WIDTH);
    }
    assert_eq!(STRIP_WIDTH, 74);
}

#[test]
fn a_click_on_the_cell_where_a_sharp_overlaps_resolves_to_the_sharp() {
    // C is cells 0-1 and C# is cell 1; the sharp wins there.
    assert_eq!(key_at(1), Some(1));
    assert_eq!(key_at(0), Some(0));
    assert_eq!(key_at(2), Some(2));
    assert_eq!(key_at(3), Some(3), "D# over the D/E boundary");
    assert_eq!(key_at(69), Some(59), "the top B");
    assert_eq!(key_at(70), None);
}

#[test]
fn strip_hit_testing_maps_keys_and_arrows() {
    let area = Rect::new(2, 0, 100, 10);
    let mut markers = MarkerCells::default();
    let layout = layout(input(area, 2), &mut markers);
    assert_eq!(layout.hit(area.x, true), StripHit::OctaveDown);
    assert_eq!(layout.hit(area.x + 1, false), StripHit::OctaveDown);
    assert_eq!(
        layout.hit(area.x + STRIP_WIDTH - 1, false),
        StripHit::OctaveUp
    );
    let band = area.x + ARROW_CELLS;
    assert_eq!(layout.hit(band, true), StripHit::Note(0));
    assert_eq!(layout.hit(band + 1, true), StripHit::Note(1));
    assert_eq!(
        layout.hit(band, false),
        StripHit::None,
        "bar row has no keys"
    );
    assert_eq!(layout.hit(area.x + STRIP_WIDTH, true), StripHit::None);
}

#[test]
fn range_bars_come_from_the_song_or_the_preset_and_are_clipped() {
    let mut markers = MarkerCells::default();
    let no_song = layout(input(Rect::new(0, 0, 100, 10), 2), &mut markers);
    assert!(no_song.melody_bar.is_none());
    assert_eq!(no_song.bass_bar, 3..=26);

    let preset = StripInput {
        preset_low: Some(28),
        ..input(Rect::new(0, 0, 100, 10), 2)
    };
    let preset_bar = layout(preset, &mut markers);
    assert_eq!(preset_bar.melody_bar, Some(28..=44));

    let song = StripInput {
        melody_low: Some(30),
        preset_low: Some(28),
        ..input(Rect::new(0, 0, 100, 10), 2)
    };
    let song_bar = layout(song, &mut markers);
    assert_eq!(song_bar.melody_bar, Some(30..=46), "melody_low wins");

    let clipped = StripInput {
        melody_low: Some(55),
        ..input(Rect::new(0, 0, 100, 10), 2)
    };
    assert_eq!(layout(clipped, &mut markers).melody_bar, Some(55..=59));
}

#[test]
fn markers_set_on_pitch_hold_on_hold_and_clear_on_rest() {
    let mut markers = MarkerCells::default();
    let pitch = StepView {
        slot: 0,
        step: 0,
        lanes: vec![
            (Lane::Melody, StepNote::Pitch(36)),
            (Lane::Bass, StepNote::Pitch(12)),
        ],
    };
    let built = layout(
        StripInput {
            step: Some(&pitch),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(built.markers, vec![(Lane::Melody, 36), (Lane::Bass, 12)]);
    assert_eq!(markers.note(Lane::Melody), Some(36));

    let hold = StepView {
        slot: 0,
        step: 1,
        lanes: vec![(Lane::Melody, StepNote::Hold)],
    };
    let built = layout(
        StripInput {
            step: Some(&hold),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(built.markers, vec![(Lane::Melody, 36), (Lane::Bass, 12)]);

    let rest = StepView {
        slot: 0,
        step: 2,
        lanes: vec![(Lane::Melody, StepNote::Rest)],
    };
    let built = layout(
        StripInput {
            step: Some(&rest),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(built.markers, vec![(Lane::Bass, 12)]);
    assert_eq!(markers.note(Lane::Melody), None);
}

#[test]
fn no_step_view_draws_no_markers_and_keeps_the_previous_cells() {
    let mut markers = MarkerCells::default();
    markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Sub, StepNote::Pitch(40))],
    }));
    let built = layout(input(Rect::new(0, 0, 100, 10), 2), &mut markers);
    assert!(built.markers.is_empty());
    assert_eq!(markers.note(Lane::Sub), Some(40), "stop keeps the cell");
}

#[test]
fn drums_do_not_get_a_pitch_marker_but_highlight_their_abbreviation() {
    let mut markers = MarkerCells::default();
    let step = StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Drums, StepNote::Drum(2))],
    };
    let library = [instrument(0, 1, "BD"), instrument(1, 2, "SD")];
    let built = layout(
        StripInput {
            instruments: &library,
            step: Some(&step),
            ..input(Rect::new(0, 0, 150, 10), 2)
        },
        &mut markers,
    );
    assert!(built.markers.is_empty());
    assert_eq!(built.drum_labels.len(), 2);
    assert_eq!(built.drum_labels[0].text, "BD1");
    assert!(!built.drum_labels[0].highlighted);
    assert_eq!(built.drum_labels[1].text, "SD2");
    assert!(built.drum_labels[1].highlighted);
}

#[test]
fn drum_labels_are_in_key_order_even_when_the_library_is_not() {
    let library = [instrument(0, 7, "HH"), instrument(1, 1, "BD")];
    let mut markers = MarkerCells::default();
    let built = layout(
        StripInput {
            instruments: &library,
            ..input(Rect::new(0, 0, 150, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(
        built
            .drum_labels
            .iter()
            .map(|label| label.text.as_str())
            .collect::<Vec<_>>(),
        vec!["BD1", "HH7"]
    );
}

#[test]
fn the_song_name_is_right_aligned_truncated_and_hidden_when_narrow() {
    let mut markers = MarkerCells::default();
    let wide = layout(
        StripInput {
            song_name: "My Song",
            ..input(Rect::new(0, 0, 120, 10), 2)
        },
        &mut markers,
    );
    let name = wide.song_name.unwrap();
    assert_eq!(name.text, "My Song");
    assert_eq!(name.x as usize + name.text.chars().count(), 120);

    let clipped = layout(
        StripInput {
            song_name: "A very long song title indeed",
            ..input(Rect::new(0, 0, 90, 10), 2)
        },
        &mut markers,
    );
    let name = clipped.song_name.unwrap();
    assert_eq!(name.text.chars().count(), 16);
    assert!(name.text.ends_with('…'));

    let hidden = layout(
        StripInput {
            song_name: "My Song",
            ..input(Rect::new(0, 0, 80, 10), 2)
        },
        &mut markers,
    );
    assert!(hidden.song_name.is_none());
}

#[test]
fn the_cursor_echo_only_exists_for_a_pitched_lane_and_a_note() {
    let mut markers = MarkerCells::default();
    let echo = layout(
        StripInput {
            cursor: Some((Lane::Melody, Some(33))),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(echo.echo, Some((Lane::Melody, 33)));

    let drums = layout(
        StripInput {
            cursor: Some((Lane::Drums, None)),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(drums.echo, None);

    let empty = layout(
        StripInput {
            cursor: Some((Lane::Melody, None)),
            ..input(Rect::new(0, 0, 100, 10), 2)
        },
        &mut markers,
    );
    assert_eq!(empty.echo, None);
}

#[test]
fn shifting_is_clamped_at_the_ends() {
    let mut markers = MarkerCells::default();
    let low = layout(input(Rect::new(0, 0, 100, 10), 0), &mut markers);
    assert!(!low.can_shift(-1));
    assert!(low.can_shift(1));
    let high = layout(input(Rect::new(0, 0, 100, 10), 4), &mut markers);
    assert!(high.can_shift(-1));
    assert!(!high.can_shift(1));
}

#[test]
fn the_keyboard_has_thirty_five_white_keys_with_two_cells_each() {
    let whites = (0..KEYBOARD_NOTES)
        .filter_map(|note| key_rect(note, 0))
        .filter(|key| !key.sharp)
        .count();
    assert_eq!(whites, WHITE_KEYS as usize);
    assert_eq!(KEY_BAND_WIDTH, 70);
}

#[test]
fn tone_ids_are_addressable_for_marker_colours() {
    // The colour table covers exactly the pitched lanes; this pins that drums are absent.
    assert_eq!(LANE_COLORS.len(), 4);
    assert!(LANE_COLORS.iter().all(|(lane, _)| *lane != Lane::Drums));
    let _: ToneId = 0;
}
