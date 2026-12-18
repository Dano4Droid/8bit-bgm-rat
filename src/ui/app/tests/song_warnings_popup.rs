//! The Warnings popup (ticket 03) at the GUI seam: both sections, the
//! `none` state, the empty state, and the close keys. The latest-generation
//! lifecycle lives in [`super::song_warnings_lifecycle`]; the row/header/
//! status surfaces in [`super::song_warnings`]. All assertions ride the
//! existing draw/press render seam.

use ratatui::crossterm::event::KeyCode;

use super::press;
use crate::model::note::LaneNote;

use super::song_warnings_support::{page_text, press_w, warnings_app};

#[test]
fn the_w_popup_opens_lists_both_sections_and_closes_with_esc_and_w() {
    let (_directory, mut app) = warnings_app();
    // The fixture melody is clean; a single repeated pitch trips the
    // single-pitch analysis rule the Analysis section must list.
    let song = app.song.as_mut().expect("song");
    let id = song.arrangement[0];
    let pattern = song.patterns.iter_mut().find(|p| p.id == id).expect("p");
    for step in pattern.steps.iter_mut() {
        step.melody.note = LaneNote::Pitch(36);
    }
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
    // A regeneration whose candidate is clean records an empty list: the
    // section exists (renders `none`) even though the live analysis is
    // clean too, so a clean generation stays distinguishable from never
    // having generated.
    let id = app.selected_pool().expect("pattern");
    crate::ui::operations::execute(
        &mut app,
        crate::ui::operations::OperationRequest::RegeneratePattern {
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
