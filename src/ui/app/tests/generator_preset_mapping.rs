//! Ticket 05: the canonical generator form and the shared preset mapping.

use ratatui::crossterm::event::KeyCode;

use super::{app, form, open_pattern_target, open_song_target, press, select_row};
use crate::model::note::SONG_SPEEDS;
use crate::model::step::Meter;
use crate::ui::generator::{GeneratorForm, GeneratorTarget, PresetCarriedFields, Row};
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;

fn song(app: &crate::ui::App) -> &crate::model::song::Song {
    app.song.as_ref().expect("song")
}

fn on_presets(app: &mut crate::ui::App, item: usize) {
    app.set_tab(Tab::Library);
    library::show_page(app, Page::Presets);
    app.library.item = item;
    app.library.focus = LibraryFocus::Editor;
    app.library.error = None;
}

fn carried_fields(generator: &crate::model::song::SongGenerator) -> PresetCarriedFields {
    PresetCarriedFields::from_generator(generator)
}

#[test]
fn form_conversions_copy_the_block_and_derive_params_and_timing() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let generator = song(&app).generator.clone();
    let mut form = GeneratorForm::from_generator(&generator);
    assert_eq!(form.generator, generator);
    assert_eq!(form.pattern_chord, generator.chord);
    assert_eq!(form.pattern_entry, 0);
    assert!(form.keep_notes);

    form.generator.speed = 276;
    form.generator.meter = Meter { num: 3, den: 4 };
    form.generator.step = 8;
    let other_chord = song(&app).libraries.chords[1].id;
    form.pattern_chord = other_chord;

    assert_eq!(form.to_generator(), form.generator);
    let params = form.params();
    assert_eq!(
        params.chord, other_chord,
        "the pattern chord is substituted"
    );
    assert_eq!(params.speed, 276);
    assert_eq!(params.meter, Meter { num: 3, den: 4 });
    assert_eq!(params.step, 8);
    let timing = form.timing();
    assert_eq!(timing.speed, 276);
    assert_eq!(timing.meter, Meter { num: 3, den: 4 });
    assert_eq!(timing.step, 8);
}

#[test]
fn opening_the_form_sets_keep_notes_true_and_toggling_it_keeps_the_preset_shortcut() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);

    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    let preset = form(&mut app).generator.preset;
    assert!(preset.is_some(), "a preset is applied");
    assert!(form(&mut app).keep_notes, "opening sets keep-notes true");

    select_row(&mut app, Row::KeepNotes);
    press(&mut app, KeyCode::Enter);
    assert!(!form(&mut app).keep_notes);
    assert_eq!(
        form(&mut app).generator.preset,
        preset,
        "toggling keep-notes does not clear the preset shortcut"
    );

    press(&mut app, KeyCode::Esc);
    open_song_target(&mut app);
    assert!(form(&mut app).keep_notes, "reopening restores the default");
}

#[test]
fn every_manual_generator_or_pattern_edit_except_keep_notes_clears_the_preset() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let preset_id = song(&app).libraries.presets[0].id;

    // (target, row, edit). Keep-notes and the Preset row are deliberately absent.
    let edits: &[(GeneratorTarget, Row, KeyCode)] = &[
        (GeneratorTarget::Song, Row::Seed, KeyCode::Char('1')),
        (GeneratorTarget::Song, Row::Bars, KeyCode::Char('1')),
        (GeneratorTarget::Song, Row::ShareIdentical, KeyCode::Right),
        (GeneratorTarget::Song, Row::Transpose, KeyCode::Right),
        (GeneratorTarget::Song, Row::Chord, KeyCode::Right),
        (GeneratorTarget::Song, Row::Tempo, KeyCode::Right),
        (GeneratorTarget::Song, Row::Meter, KeyCode::Right),
        (GeneratorTarget::Song, Row::StepNote, KeyCode::Right),
        (GeneratorTarget::Song, Row::Bass, KeyCode::Right),
        (GeneratorTarget::Song, Row::BassQuantize, KeyCode::Right),
        (GeneratorTarget::Song, Row::BassFinalBar, KeyCode::Char('1')),
        (GeneratorTarget::Song, Row::Drums, KeyCode::Right),
        (
            GeneratorTarget::Song,
            Row::DrumsFinalBar,
            KeyCode::Char('1'),
        ),
        (GeneratorTarget::Song, Row::MeloTone, KeyCode::Right),
        (GeneratorTarget::Song, Row::SubTone, KeyCode::Right),
        (GeneratorTarget::Song, Row::LowestNote, KeyCode::Right),
        (GeneratorTarget::Song, Row::Density, KeyCode::Right),
        (GeneratorTarget::Song, Row::Use16, KeyCode::Right),
        (GeneratorTarget::Song, Row::Layout, KeyCode::Right),
        (GeneratorTarget::Pattern, Row::PatternChord, KeyCode::Right),
        (GeneratorTarget::Pattern, Row::PatternEntry, KeyCode::Right),
    ];

    for &(target, row, key) in edits {
        crate::ui::generator::open(&mut app, target);
        form(&mut app).generator.preset = Some(preset_id);
        select_row(&mut app, row);
        press(&mut app, key);
        assert_eq!(
            form(&mut app).generator.preset,
            None,
            "{row:?} on {target:?} must clear the preset shortcut"
        );
    }
}

#[test]
fn applying_a_preset_updates_carried_fields_and_preserves_non_preset_fields() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);

    let expected = song(&app).libraries.presets[1].clone();
    let first_id = song(&app).libraries.presets[0].id;
    {
        let form = form(&mut app);
        form.generator.preset = Some(first_id);
        form.generator.seed = 12345;
        form.generator.bars = 5;
        form.generator.share_identical = false;
        form.generator.meter = Meter { num: 3, den: 4 };
        form.generator.step = 8;
        form.generator.bass_final_bar = 3;
        form.generator.drums_final_bar = 2;
        form.generator.transpose = -4;
        form.keep_notes = false;
        form.pattern_entry = 2;
        // Carried fields start away from the preset so the mapping is visible.
        form.generator.speed = if expected.speed == 156 { 168 } else { 156 };
        form.generator.bass_quantize = if expected.bass_quantize == 12 { 13 } else { 12 };
    }

    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    let form = form(&mut app);
    assert_eq!(form.generator.preset, Some(expected.id));
    assert_eq!(
        form.generator.chord, expected.chord,
        "the song chord is preset chord"
    );
    assert_eq!(form.pattern_chord, expected.chord);
    assert_eq!(
        form.pattern_entry, 0,
        "preset application resets the entry index"
    );
    assert_eq!(
        carried_fields(&form.generator),
        carried_fields_of(&expected)
    );
    assert_eq!(form.keep_notes, false, "keep-notes is preserved");
    assert_eq!(form.generator.seed, 12345);
    assert_eq!(form.generator.bars, 5);
    assert!(!form.generator.share_identical);
    assert_eq!(form.generator.meter, Meter { num: 3, den: 4 });
    assert_eq!(form.generator.step, 8);
    assert_eq!(form.generator.bass_final_bar, 3);
    assert_eq!(form.generator.drums_final_bar, 2);
    assert_eq!(form.generator.transpose, -4);
}

fn carried_fields_of(preset: &crate::model::preset::Preset) -> PresetCarriedFields {
    PresetCarriedFields::from_preset(preset)
}

#[test]
fn pattern_entry_clamps_on_pattern_chord_and_stays_on_song_chord_and_wraps() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    // Give chord id 1 exactly two entries so the clamps and wraps are known.
    {
        let library = &mut app.song.as_mut().unwrap().libraries;
        let entry = library.chords[1].entries[0].clone();
        library.chords[1].entries = vec![entry.clone(), entry];
    }

    open_pattern_target(&mut app);
    {
        let form = form(&mut app);
        form.pattern_chord = 0;
        form.pattern_entry = 8;
    }
    select_row(&mut app, Row::PatternChord);
    press(&mut app, KeyCode::Right);
    assert_eq!(form(&mut app).pattern_chord, 1);
    assert_eq!(
        form(&mut app).pattern_entry,
        1,
        "the entry clamps to the new chord's last entry without resetting"
    );

    // Entry cycling wraps across the two-entry chord.
    select_row(&mut app, Row::PatternEntry);
    press(&mut app, KeyCode::Left);
    assert_eq!(form(&mut app).pattern_entry, 0);
    press(&mut app, KeyCode::Left);
    assert_eq!(form(&mut app).pattern_entry, 1, "wraps to the last entry");
    press(&mut app, KeyCode::Right);
    assert_eq!(form(&mut app).pattern_entry, 0, "wraps to the first entry");

    // Song chord cycling leaves the pattern-entry index unchanged.
    press(&mut app, KeyCode::Esc);
    open_song_target(&mut app);
    form(&mut app).pattern_entry = 2;
    select_row(&mut app, Row::Chord);
    press(&mut app, KeyCode::Right);
    assert_eq!(form(&mut app).pattern_entry, 2);
}

#[test]
fn library_presets_cycles_only_carried_fields_and_matches_the_overlay_mapping() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    // Sentinel non-preset and carried values on the song generator: the
    // preset editor must construct its form from it without leaking any of
    // these fields into the preset update.
    {
        let generator = &mut app.song.as_mut().unwrap().generator;
        generator.seed = 777;
        generator.bars = 12;
        generator.share_identical = false;
        generator.meter = Meter { num: 3, den: 4 };
        generator.step = 8;
        generator.bass_final_bar = 3;
        generator.drums_final_bar = 2;
        generator.transpose = -4;
        generator.speed = 156;
        generator.bass_quantize = 12;
    }
    let before = song(&app).libraries.presets[0].clone();
    on_presets(&mut app, 0);

    // Row 1 is speed.
    app.library.row = 1;
    press(&mut app, KeyCode::Right);

    let after = song(&app).libraries.presets[0].clone();
    let expected_speed = crate::ui::format::cycle_value(before.speed, &SONG_SPEEDS, 1);
    let mut expected = before.clone();
    expected.speed = expected_speed;
    assert_eq!(after, expected, "only the cycled carried field changed");
    assert_eq!(
        song(&app).generator.seed,
        777,
        "editing a preset leaves the song generator alone"
    );

    // The overlay applies the same preset-carried mapping while preserving
    // its non-preset fields.
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.generator.seed = 99;
        form.generator.bars = 4;
        form.keep_notes = false;
        form.pattern_entry = 3;
    }
    library::action_click(&mut app, 3); // Apply
    let form = form(&mut app);
    assert_eq!(carried_fields(&form.generator), carried_fields_of(&after));
    assert_eq!(form.generator.seed, 99);
    assert_eq!(form.generator.bars, 4);
    assert!(!form.keep_notes);
    assert_eq!(form.pattern_entry, 0);
    assert_eq!(form.pattern_chord, after.chord);
}
