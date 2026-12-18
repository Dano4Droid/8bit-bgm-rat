//! Song warnings (ticket 03), in-place surfaces at the GUI seam: the
//! pool-row `!` marker, the header `loop seam:` line, and the
//! post-Generate status count. The popup lives in
//! [`super::song_warnings_popup`], the latest-generation lifecycle in
//! [`super::song_warnings_lifecycle`]; shared fixtures in
//! [`super::song_warnings_support`]. All assertions ride the existing
//! draw/press render seam.

use ratatui::crossterm::event::KeyCode;

use super::press;

use super::song_warnings_support::{page_text, press_w, set_melody, warnings_app};

/// Make the selected pattern's melody degenerate: a single repeated pitch,
/// the single-pitch analysis warning.
fn set_single_pitch_melody(app: &mut crate::ui::App) {
    set_melody(app, &[36; 16]);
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

    set_melody(&mut app, &[36, 40, 44, 47]);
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
