//! Song warnings (ticket 03), the latest-generation lifecycle at the
//! operation/API seams: warning-bearing replacements, unchanged and
//! preview-immune outputs, batch entry-order replay, and every clear hook.
//! The popup rendering lives in [`super::song_warnings_popup`], the
//! in-place row/header/status surfaces in [`super::song_warnings`]; shared
//! fixtures in [`super::song_warnings_support`].

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::press_with;
use crate::ui::operations::{
    ConfirmFlags, OperationOutput, OperationRequest, execute, execute_from_api,
};

use super::song_warnings_support::{press_w, warnings_app};

/// A regeneration that trips the empty-melody candidate warning, over the
/// fixture's one pattern.
fn warn_regenerate(app: &mut crate::ui::App) {
    let id = app.selected_pool().expect("pattern");
    execute(
        app,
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
}

fn undo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

fn redo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL);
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
    // First entry carries warnings, second is clean: the clean one must not
    // erase the first's list (warning-bearing results replace in entry
    // order; warning-less outputs leave the section unchanged).
    warn_regenerate(&mut app);
    let expected = app
        .latest_generation_warnings
        .as_ref()
        .expect("warning-bearing regeneration recorded")
        .clone();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;

    let id = app.selected_pool().expect("pattern");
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
    warn_regenerate(&mut app);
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
    warn_regenerate(&mut app);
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
    warn_regenerate(&mut app);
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
    warn_regenerate(&mut app);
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
    warn_regenerate(&mut app);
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
