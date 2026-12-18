//! Song warnings (ticket 03) at the GUI seam: pool-row `!` markers, the
//! header `loop seam:` line, the `w` popup's sections and empty state, the
//! post-Generate status count, and the latest-generation lifecycle through
//! GUI handlers, API drains and `apply_ops` batch replay. All assertions
//! ride the existing draw/press render seam; no source-text or internal
//! helper checks.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with};
use crate::model::note::LaneNote;
use crate::ui::operations::{
    ConfirmFlags, OperationOutput, OperationRequest, execute, execute_from_api,
};
use crate::ui::test_support::{draw, row_text};

/// The whole content area's text, blank lines included.
fn page_text(app: &mut crate::ui::App, width: u16, height: u16) -> String {
    let buffer = draw(app, width, height);
    (2..buffer.area.bottom())
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn press_w(app: &mut crate::ui::App) {
    press(app, KeyCode::Char('w'));
}

/// A fresh song with one pool pattern in one slot, a genuinely clean melody
/// (six onsets over four pitches spread past step 4, so no analysis rule
/// fires) and clean undo state.
fn warnings_app() -> (tempfile::TempDir, crate::ui::App) {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    let song = app.song.as_mut().expect("open song");
    song.arrangement = vec![id];
    set_melody(&mut app, &[36, 40, 43, 47, 36, 40, 43, 47]);
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app)
}

/// Overwrite the melody lane: `notes` fills steps 0.. from step 0; the rest
/// of the lane reads hold.
fn set_melody(app: &mut crate::ui::App, notes: &[u8]) {
    let song = app.song.as_mut().expect("song");
    let id = song.arrangement[0];
    let pattern = song.patterns.iter_mut().find(|p| p.id == id).expect("p");
    for (step, note) in notes.iter().enumerate() {
        pattern.steps[step].melody.note = LaneNote::Pitch(*note);
    }
}

/// Make the selected pattern's melody degenerate: a single repeated pitch,
/// the single-pitch analysis warning.
fn set_single_pitch_melody(app: &mut crate::ui::App) {
    set_melody(app, &[36; 16]);
}

fn undo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

fn redo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL);
}

#[test]
fn warned_pool_row_shows_a_marker_and_a_clean_row_does_not() {
    let (_directory, mut app) = warnings_app();
    set_single_pitch_melody(&mut app);
    app.mark_edited();
    let page = page_text(&mut app, 120, 30);
    assert!(page.contains("01!"), "marker on the warned row: {page}");
}

#[test]
fn an_edit_that_clears_the_warning_removes_the_marker_live() {
    let (_directory, mut app) = warnings_app();
    set_single_pitch_melody(&mut app);
    app.mark_edited();
    assert!(page_text(&mut app, 120, 30).contains("01!"));

    let song = app.song.as_mut().expect("song");
    let id = song.arrangement[0];
    let pattern = song.patterns.iter_mut().find(|p| p.id == id).expect("p");
    pattern.steps[0].melody.note = LaneNote::Pitch(36);
    pattern.steps[1].melody.note = LaneNote::Pitch(40);
    pattern.steps[2].melody.note = LaneNote::Pitch(44);
    pattern.steps[3].melody.note = LaneNote::Pitch(47);
    app.mark_edited();
    let page = page_text(&mut app, 120, 30);
    assert!(!page.contains("01!"), "marker gone when healthy: {page}");
    assert!(page.contains("\n01 ") || page.contains("01 "), "{page}");
}

#[test]
fn a_looping_seam_adds_a_header_line_and_a_clean_song_omits_it() {
    let (_directory, mut app) = warnings_app();
    let song = app.song.as_mut().expect("song");
    song.playback.looping = true;
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    // Both seam ends decode to Am: the departing pattern's last span and the
    // arriving pattern's first span.
    for pattern in song.patterns.iter_mut() {
        pattern.chord_spans = vec![crate::model::chord::ChordSpan {
            loc: 0,
            notes: crate::model::chord::ChordMask::parse("109039090209").expect("test mask"),
            base: None,
        }];
    }
    app.mark_edited();
    let page = page_text(&mut app, 120, 30);
    assert!(
        page.contains("loop seam: same chord (Am) across loop seam"),
        "header carries the shared seam text: {page}"
    );

    // Looping off removes the line.
    app.song.as_mut().expect("song").playback.looping = false;
    app.mark_edited();
    let page = page_text(&mut app, 120, 30);
    assert!(
        !page.contains("loop seam:"),
        "no seam line unlooped: {page}"
    );
}

#[test]
fn the_w_popup_opens_lists_both_sections_and_closes_with_esc_and_w() {
    let (_directory, mut app) = warnings_app();
    set_single_pitch_melody(&mut app);
    app.mark_edited();

    press_w(&mut app);
    assert!(app.warnings_open, "w opens the popup");
    let text = page_text(&mut app, 120, 30);
    assert!(text.contains("Warnings"), "title: {text}");
    assert!(text.contains("Analysis"), "live section: {text}");
    assert!(
        text.contains(&format!(
            "pattern {} ({}): single-pitch melody",
            app.song.as_ref().expect("song").arrangement[0],
            app.song.as_ref().expect("song").patterns[0].name
        )),
        "analysis entry in shared wording: {text}"
    );
    press(&mut app, KeyCode::Esc);
    assert!(!app.warnings_open, "Esc closes");

    press_w(&mut app);
    assert!(app.warnings_open);
    press_w(&mut app);
    assert!(!app.warnings_open, "w toggles it closed");

    // Editing stays unblocked after dismissal: a rename lands (the popup
    // itself must not be a modal gate).
    let id = app.selected_pool().expect("pattern");
    app.rename_pattern(id, "Renamed");
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("p")
            .name,
        "Renamed",
        "editing stayed unblocked after the popup closed"
    );
}

#[test]
fn the_popup_shows_no_warnings_when_both_sections_are_empty() {
    let (_directory, mut app) = warnings_app();
    press_w(&mut app);
    let text = page_text(&mut app, 120, 30);
    assert!(text.contains("Warnings"), "{text}");
    assert!(text.contains("No warnings"), "{text}");
    assert!(!text.contains("Analysis"), "{text}");
    assert!(!text.contains("Latest generation"), "{text}");
}

#[test]
fn the_generation_section_shows_none_when_a_warning_bearing_result_is_clean() {
    let (_directory, mut app) = warnings_app();
    // A regeneration whose candidate is clean records an empty list.
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("regenerate");
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;

    press_w(&mut app);
    let text = page_text(&mut app, 120, 30);
    assert!(text.contains("Latest generation"), "{text}");
    assert!(text.contains("none"), "empty list renders none: {text}");
    assert!(!text.contains("No warnings"), "a section exists: {text}");
}

#[test]
fn generate_song_status_counts_warnings_and_keeps_the_plain_text_without() {
    let (directory, mut app) = warnings_app();
    // Through the overlay handler the status text is set: open the song
    // target on the Song page and run its Generate song action row.
    super::open_song_target(&mut app);
    super::activate(&mut app, crate::ui::generator::Row::GenerateSong);
    // The fixture's one-pattern pool makes Generate song prompt first: the
    // Generate choice confirms the pool replacement.
    if app.dialog.is_some() {
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Enter);
    }
    assert!(app.generator.is_none(), "the overlay closes on success");
    let warnings = app
        .latest_generation_warnings
        .as_ref()
        .expect("generation result recorded")
        .len();
    let status = app
        .status_message()
        .expect("the handler sets a transient status")
        .to_owned();
    assert_eq!(
        status,
        match warnings {
            0 => "Generated song".to_owned(),
            1 => "Generated song — 1 warning (w)".to_owned(),
            n => format!("Generated song — {n} warnings (w)"),
        },
        "status counts the generation result's warnings"
    );
    press_w(&mut app);
    let text = page_text(&mut app, 120, 30);
    assert!(text.contains("Latest generation"), "{text}");
    drop(directory);
}

#[test]
fn a_dry_run_preview_never_touches_the_generation_section() {
    let (_directory, mut app) = warnings_app();
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: true,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("preview");
    assert!(
        app.latest_generation_warnings.is_none(),
        "a preview records nothing"
    );
}

#[test]
fn api_drained_generation_records_the_same_section() {
    let (_directory, mut app) = warnings_app();
    let song = app.song.as_ref().expect("song");
    let generator = song.generator.clone();
    let output = execute_from_api(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("api generate");
    let OperationOutput::SongGenerated { warnings, .. } = output else {
        panic!("expected generated song");
    };
    let recorded = app
        .latest_generation_warnings
        .as_ref()
        .expect("api result recorded");
    assert_eq!(*recorded, warnings, "verbatim strings");
}

#[test]
fn batch_replay_records_the_last_warning_bearing_inner_result() {
    let (_directory, mut app) = warnings_app();
    let id = app.selected_pool().expect("pattern");
    // First entry carries warnings, second is clean: the clean one must not
    // erase the first's list (warning-bearing results replace in entry
    // order; warning-less outputs leave the section unchanged).
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("seed a warning-bearing regeneration");
    let expected = app
        .latest_generation_warnings
        .as_ref()
        .expect("warning-bearing regeneration recorded")
        .clone();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;

    let output = execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![
                OperationRequest::RegeneratePattern {
                    pattern_id: id,
                    keep_seed: true,
                    seed: None,
                    dry_run: false,
                    overrides: Some(crate::ui::operations::RegenOverrides {
                        melo_density: Some(0),
                        ..crate::ui::operations::RegenOverrides::default()
                    }),
                    freeze: Vec::new(),
                },
                OperationRequest::RegeneratePattern {
                    pattern_id: id,
                    keep_seed: true,
                    seed: None,
                    dry_run: false,
                    overrides: None,
                    freeze: Vec::new(),
                },
            ],
        },
    )
    .expect("apply_ops batch");
    let OperationOutput::OperationsApplied { results } = output else {
        panic!("expected a batch result");
    };
    assert_eq!(results.len(), 2);
    let recorded = app
        .latest_generation_warnings
        .as_ref()
        .expect("batch kept the warning-bearing result");
    assert_eq!(
        *recorded, expected,
        "the clean second entry leaves the first's list in place"
    );
}

#[test]
fn undo_and_redo_clear_the_generation_section() {
    let (_directory, mut app) = warnings_app();
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("warning-bearing regeneration");
    assert!(app.latest_generation_warnings.is_some());

    undo(&mut app);
    assert!(
        app.latest_generation_warnings.is_none(),
        "undo clears the section"
    );

    redo(&mut app);
    assert!(
        app.latest_generation_warnings.is_none(),
        "redo restores the document, not the section"
    );
}

#[test]
fn api_song_replacement_clears_the_section_and_closes_the_popup() {
    let (directory, mut app) = warnings_app();
    app.save_to("WarningsReplaced", None);
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("warning-bearing regeneration");
    press_w(&mut app);
    assert!(app.warnings_open);

    execute_from_api(
        &mut app,
        OperationRequest::OpenSong {
            name: "WarningsReplaced".to_owned(),
            flags: crate::ui::operations::ConfirmFlags {
                discard: true,
                ..crate::ui::operations::ConfirmFlags::none()
            },
        },
    )
    .expect("api open replaces the document");
    assert!(
        app.latest_generation_warnings.is_none(),
        "api replacement clears the section"
    );
    assert!(!app.warnings_open, "api replacement closes the popup");
    drop(directory);
}

#[test]
fn ui_song_replacement_clears_the_section() {
    let (directory, mut app) = warnings_app();
    app.save_to("WarningsUiReplaced", None);
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("warning-bearing regeneration");
    assert!(app.latest_generation_warnings.is_some());

    app.open_song_name("WarningsUiReplaced");
    assert!(
        app.latest_generation_warnings.is_none(),
        "ui open clears the section"
    );
    drop(directory);
}

#[test]
fn the_section_persists_across_ordinary_edits_and_status_expiry() {
    let (_directory, mut app) = warnings_app();
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("warning-bearing regeneration");
    let recorded = app
        .latest_generation_warnings
        .as_ref()
        .expect("recorded")
        .clone();

    // An ordinary edit (regen-row toggle) expires the transient status but
    // must keep the section.
    app.toggle_bass_regen_row();
    app.status.clear();
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(recorded.as_slice()),
        "ordinary edits never clear it"
    );
}

#[test]
fn generate_song_over_a_pool_records_the_new_result() {
    let (directory, mut app) = warnings_app();
    // A warning-bearing regeneration seeds the section for the old pool;
    // a confirmed Generate song replaces pool and arrangement, and the
    // recording point swaps the section to the fresh result in the same
    // stroke (the replacement hook cannot erase what the same call's
    // recording just wrote).
    let id = app.selected_pool().expect("pattern");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                melo_density: Some(0),
                ..crate::ui::operations::RegenOverrides::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect("warning-bearing regeneration");
    assert!(app.latest_generation_warnings.is_some(), "seeded");

    let song = app.song.as_ref().expect("song");
    let generator = song.generator.clone();
    let output = execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("generate song over the pool");
    let OperationOutput::SongGenerated { warnings, .. } = output else {
        panic!("expected a generated song");
    };
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(warnings.as_slice()),
        "the fresh result's own warnings are recorded"
    );
    drop(directory);
}
