//! Chord-span preservation and regression branches: authored spans across
//! regenerate/rebuild, save/reload and pattern copy; `Ctrl+K` inert off the
//! tracker; existing tracker bindings intact; validation after editor writes.
//! Shared fixtures live in `tracker_spans`.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::tracker_spans::{
    A, B, BASE, ctrl_k, cursor, entry, locs, mask, open_editor, prog, set_spans, spans, to_field,
    two_progressions,
};
use super::{app, lane, open_pattern_target, open_tracker, press, press_with};
use crate::model::chord::{ChordEntry, ChordSpan};
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::model::validation::validate_song;
use crate::ui::App;
use crate::ui::screen::Tab;
use crate::ui::tracker::SpanFocus;

/// Delete the pattern's sole span through the editor, leaving it empty.
fn delete_the_sole_span(app: &mut App, id: u64) {
    set_spans(app, id, &[(0, A, None)]);
    open_editor(app);
    press(app, KeyCode::Delete);
    press(app, KeyCode::Esc);
    assert!(spans(app, id).is_empty(), "the sole span is deleted");
}

fn assert_valid(app: &App) {
    validate_song(app.song.as_ref().unwrap()).expect("the song still validates");
}

#[test]
fn an_authored_mid_bar_span_survives_regenerate_and_rebuild() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    press(&mut app, KeyCode::Char('c')); // a melody note, so rebuild can run
    set_spans(&mut app, id, &[(0, A, None), (8, B, Some(2))]);
    let authored = spans(&app, id);
    let steps_before = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    assert_eq!(
        spans(&app, id),
        authored,
        "Ctrl+R keeps the authored spans, with no single-entry fallback"
    );
    assert_ne!(
        app.song.as_ref().unwrap().pattern(id).unwrap().steps,
        steps_before,
        "regeneration actually ran"
    );

    press_with(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    assert_eq!(spans(&app, id), authored, "Ctrl+B keeps the authored spans");
}

#[test]
fn regenerate_after_deleting_the_sole_span_stores_the_resolved_first_generator_entry() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    {
        // The generator progression's first entry repeats the second, so the
        // stored fallback must carry the second entry's mask and base.
        let song = app.song.as_mut().unwrap();
        song.libraries.chords = vec![prog(
            0,
            "Rep",
            vec![
                ChordEntry::repeat(0, 1),
                entry(16, B, Some(3)),
                entry(24, A, None),
            ],
        )];
        song.generator.chord = 0;
    }
    delete_the_sole_span(&mut app, id);

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    assert_eq!(
        spans(&app, id),
        vec![ChordSpan {
            loc: 0,
            notes: mask(B),
            base: Some(3),
        }],
        "exactly one step-0 span, from the resolved first entry"
    );
}

#[test]
fn rebuild_after_deleting_the_sole_span_keeps_the_spans_empty() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    press(&mut app, KeyCode::Char('c')); // a melody note, so rebuild can run
    delete_the_sole_span(&mut app, id);

    press_with(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    assert!(
        spans(&app, id).is_empty(),
        "rebuild uses the fallback without storing it"
    );
    assert_eq!(
        lane(&app, id, 0, Lane::Melody).note,
        LaneNote::Pitch(24),
        "the melody survives the rebuild"
    );
    assert!(
        app.song
            .as_ref()
            .unwrap()
            .pattern(id)
            .unwrap()
            .origin
            .is_some(),
        "the rebuild ran and stamped its origin"
    );
}

#[test]
fn authored_spans_survive_save_reload_and_pattern_copy() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_spans(&mut app, id, &[(0, BASE, Some(2)), (8, BASE, None)]);
    let authored = spans(&app, id);

    app.copy_pattern(id);
    let copy_id = app.song.as_ref().unwrap().patterns.last().unwrap().id;
    assert_ne!(copy_id, id);
    assert_eq!(spans(&app, copy_id), authored, "the copy keeps the spans");
    assert_valid(&app);

    assert!(app.save_to("SpanSong", None));
    app.open_song_name("SpanSong");
    assert_eq!(spans(&app, id), authored, "the original survives reload");
    assert_eq!(spans(&app, copy_id), authored, "the copy survives reload");
}

#[test]
fn ctrl_k_changes_nothing_on_any_non_tracker_page_or_behind_the_generator() {
    for tab in Tab::ALL {
        let (_directory, mut app, _log) = app();
        app.new_song();
        app.new_empty_pattern();
        app.tab = tab;
        app.set_status("keep me");
        let before = app.song.clone();
        let (dirty, undo, redo) = (app.is_dirty(), app.undo.len(), app.redo.len());

        ctrl_k(&mut app);

        assert_eq!(app.tab, tab, "{tab:?}");
        assert!(app.tracker.is_none(), "no popup on {tab:?}");
        assert_eq!(app.song, before, "song unchanged on {tab:?}");
        assert_eq!(
            (app.is_dirty(), app.undo.len(), app.redo.len()),
            (dirty, undo, redo),
            "no mutation on {tab:?}"
        );
        assert_eq!(
            app.status_message(),
            Some("keep me"),
            "status untouched on {tab:?}"
        );
    }

    // Behind the generator overlay (pattern target; the song target is
    // covered in `tracker_spans_focus`).
    let (_directory, mut app, _log) = app();
    open_tracker(&mut app);
    press(&mut app, KeyCode::Esc);
    open_pattern_target(&mut app);
    let before = app.song.clone();
    ctrl_k(&mut app);
    assert!(app.generator.is_some(), "the generator overlay stays open");
    assert!(app.tracker.is_none(), "no span popup opens");
    assert_eq!(app.song, before, "song unchanged");
}

#[test]
fn existing_tracker_popups_and_bindings_still_work_on_a_spanless_pattern() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    assert!(spans(&app, id).is_empty());

    open_editor(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.as_ref().unwrap().spans.is_none());

    press(&mut app, KeyCode::Tab);
    assert!(
        app.tracker.as_ref().unwrap().tone.editing,
        "the tone editor still opens"
    );
    press(&mut app, KeyCode::Esc);
    assert!(!app.tracker.as_ref().unwrap().tone.editing);

    press(&mut app, KeyCode::Char(';'));
    assert!(
        app.tracker.as_ref().unwrap().params.is_some(),
        "the params popup still opens"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.as_ref().unwrap().params.is_none());

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "help still opens");
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    press(&mut app, KeyCode::Char('c'));
    assert_eq!(lane(&app, id, 0, Lane::Melody).note, LaneNote::Pitch(24));
    press(&mut app, KeyCode::Enter);
    assert!(app.is_playing(), "the transport still starts");
    press(&mut app, KeyCode::Enter);
    assert!(!app.is_playing(), "the transport still stops");
}

#[test]
fn a_span_edit_leaves_steps_and_compiled_output_unchanged() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    let song = app.song.as_ref().unwrap();
    let steps_before = song.pattern(id).unwrap().steps.clone();
    let compiled_before = crate::tracker::compile::compile(song).unwrap();

    cursor(&mut app, 8);
    open_editor(&mut app);
    press(&mut app, KeyCode::Char('w'));
    press(&mut app, KeyCode::Esc);

    assert_eq!(locs(&app, id), vec![0, 8], "the span edit landed");
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.pattern(id).unwrap().steps, steps_before);
    assert_eq!(
        crate::tracker::compile::compile(song).unwrap(),
        compiled_before,
        "the compiled (export) output is unchanged"
    );
}

#[test]
fn the_song_validates_after_bootstrap_replace_and_delete_to_empty() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    assert_valid(&app);

    cursor(&mut app, 8);
    open_editor(&mut app);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0], "bootstrap writes only step 0");
    assert_valid(&app);

    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8], "a second write adds step 8");
    assert_valid(&app);

    to_field(&mut app, SpanFocus::Entry);
    press(&mut app, KeyCode::Right);
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8], "the write replaces step 8");
    assert_valid(&app);

    press(&mut app, KeyCode::Delete);
    assert_eq!(locs(&app, id), vec![0], "the highlighted step 8 is deleted");
    assert_valid(&app);

    press(&mut app, KeyCode::Delete);
    assert!(spans(&app, id).is_empty(), "the sole span is deleted");
    assert_valid(&app);
    press(&mut app, KeyCode::Esc);
}
