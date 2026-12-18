//! Chord-span editor focus, delete, scrolling and undo-session branches.
//! Shared fixtures live in `tracker_spans`.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::tracker_spans::{
    A, B, C, FOOTER, ctrl_k, cursor, editor, focus, locs, mask, open_editor, rendered, repeat,
    set_pattern_spans, set_spans, spans, status_is, to_field, two_progressions,
};
use super::{app, open_song_target, open_tracker, press, press_with};
use crate::model::chord::ChordSpan;
use crate::ui::test_support::{draw, row_text};
use crate::ui::tracker::SpanFocus;

#[test]
fn focus_wraps_span_row_arrows_do_nothing_and_fields_leave_the_highlight() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (8, B, None)]);
    open_editor(&mut app);
    assert_eq!(focus(&app), SpanFocus::Span(0));
    press(&mut app, KeyCode::Up);
    assert_eq!(focus(&app), SpanFocus::Step, "wraps first row back to step");
    press(&mut app, KeyCode::Down);
    assert_eq!(
        focus(&app),
        SpanFocus::Span(0),
        "wraps last field to first span"
    );
    let before = editor(&app);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Right);
    let after = editor(&app);
    assert_eq!(
        (after.chord_index, after.entry, after.step, after.focus),
        (before.chord_index, before.entry, before.step, before.focus)
    );
    press(&mut app, KeyCode::Down);
    assert_eq!(focus(&app), SpanFocus::Span(1));
    assert_eq!(
        editor(&app).highlight,
        1,
        "focusing a span row sets the highlight"
    );
    press(&mut app, KeyCode::Down);
    assert_eq!(focus(&app), SpanFocus::Chord);
    assert_eq!(
        editor(&app).highlight,
        1,
        "focusing a field leaves the highlight"
    );
}

#[test]
fn deletes_clamp_refuse_step_0_allow_the_sole_span_and_ignore_empty() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (8, B, None), (12, C, None)]);
    open_editor(&mut app);
    repeat(&mut app, KeyCode::Down, 2);
    assert_eq!(focus(&app), SpanFocus::Span(2));
    press(&mut app, KeyCode::Delete);
    assert_eq!(locs(&app, id), vec![0, 8]);
    assert_eq!(
        focus(&app),
        SpanFocus::Span(1),
        "focus clamps to the new row"
    );
    assert_eq!(editor(&app).highlight, 1);
    status_is(&app, "span 12 deleted · pattern used 1x");

    press(&mut app, KeyCode::Up);
    assert_eq!(focus(&app), SpanFocus::Span(0));
    let (dirty, undo_len, before) = (app.is_dirty(), app.undo.len(), spans(&app, id));
    press(&mut app, KeyCode::Delete);
    status_is(&app, "cannot delete the step-0 span");
    assert_eq!(spans(&app, id), before);
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    assert_eq!(focus(&app), SpanFocus::Span(0));
    assert_eq!(editor(&app).highlight, 0);

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Delete);
    assert_eq!(locs(&app, id), vec![0]);
    assert_eq!(focus(&app), SpanFocus::Span(0));
    status_is(&app, "span 8 deleted · pattern used 1x");

    press(&mut app, KeyCode::Delete);
    assert!(spans(&app, id).is_empty(), "the sole span may be deleted");
    assert_eq!(focus(&app), SpanFocus::Chord);
    assert!(rendered(&mut app).contains("no spans"));
    app.set_status("keep me");
    let (dirty, undo_len) = (app.is_dirty(), app.undo.len());
    press(&mut app, KeyCode::Delete);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_some(),
        "editor stays open"
    );
    status_is(&app, "keep me");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
}

#[test]
fn delete_from_a_field_focus_deletes_the_highlight_left_by_a_write() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (12, A, None)]);
    cursor(&mut app, 8);
    open_editor(&mut app);
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12]);
    assert_eq!(
        focus(&app),
        SpanFocus::Step,
        "focus does not move on a write"
    );
    assert_eq!(
        editor(&app).highlight,
        1,
        "highlight sits on the written span"
    );
    press(&mut app, KeyCode::Delete);
    assert_eq!(locs(&app, id), vec![0, 12]);
    assert_eq!(focus(&app), SpanFocus::Step, "field focus is unchanged");
    assert_eq!(editor(&app).highlight, 1, "highlight clamped");
    status_is(&app, "span 8 deleted · pattern used 1x");
}

#[test]
fn a_short_terminal_caps_the_popup_and_scrolls_the_focused_span_into_view() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    let all: Vec<ChordSpan> = (0..16)
        .map(|loc| ChordSpan {
            loc: loc as u8,
            notes: mask(A),
            base: None,
        })
        .collect();
    set_pattern_spans(&mut app, id, all);
    open_editor(&mut app);
    repeat(&mut app, KeyCode::Down, 15);
    assert_eq!(focus(&app), SpanFocus::Span(15));
    let buffer = draw(&mut app, 100, 12);
    let content = (2..10)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(content.contains("step 15"), "{content}");
    assert!(content.contains(FOOTER), "{content}");
    for field in ["chord", "entry", "step"] {
        assert!(content.contains(field), "{field} in:\n{content}");
    }
    let footer_y = (0..12)
        .find(|&y| row_text(&buffer, y).contains(FOOTER))
        .expect("footer");
    assert!(
        (2..10).contains(&footer_y),
        "popup fits the 8-row content area"
    );
    assert_eq!(editor(&app).scroll, 12, "viewport is the remaining 4 rows");
}

#[test]
fn undo_sessions_and_external_restores_close_revert_and_reapply() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    let baseline = app.undo.len();
    cursor(&mut app, 8);
    open_editor(&mut app);
    press(&mut app, KeyCode::Char('w'));
    to_field(&mut app, SpanFocus::Step);
    repeat(&mut app, KeyCode::Right, 4);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12]);
    assert_eq!(app.undo.len(), baseline + 1, "one snapshot for the session");
    press(&mut app, KeyCode::Esc);
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(locs(&app, id), vec![0], "Ctrl+Z reverts the whole session");
    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(locs(&app, id), vec![0, 8, 12], "Ctrl+Y reapplies it");

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(locs(&app, id), vec![0]);
    open_editor(&mut app);
    to_field(&mut app, SpanFocus::Step);
    repeat(&mut app, KeyCode::Left, 4);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 4]);
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_none(),
        "Ctrl+Z closes"
    );
    assert_eq!(locs(&app, id), vec![0]);
    status_is(&app, "Undone");
    open_editor(&mut app);
    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_none(),
        "Ctrl+Y closes"
    );
    assert_eq!(locs(&app, id), vec![0, 4], "redo reapplies");
    status_is(&app, "Redone");

    let mut emptied = app.song.as_ref().unwrap().clone();
    emptied.patterns.clear();
    emptied.arrangement.clear();
    app.undo.push_back(emptied);
    open_editor(&mut app);
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert!(
        app.tracker.is_none(),
        "undo to an empty pool closes the tracker, editor included"
    );
    assert!(
        app.song.as_ref().unwrap().patterns.is_empty(),
        "pool emptied"
    );
    assert!(app.song.as_ref().unwrap().pattern(id).is_none());
}

#[test]
fn ctrl_k_is_inert_behind_help_tone_params_and_everywhere_off_the_tracker() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    ctrl_k(&mut app);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_none(),
        "help swallows first"
    );
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    press(&mut app, KeyCode::Tab);
    assert!(app.tracker.as_ref().unwrap().tone.editing);
    ctrl_k(&mut app);
    let tracker = app.tracker.as_ref().unwrap();
    assert!(tracker.spans.is_none(), "tone editor swallows first");
    assert!(tracker.tone.editing);
    press(&mut app, KeyCode::Esc);
    assert!(!app.tracker.as_ref().unwrap().tone.editing);

    press(&mut app, KeyCode::Char(';'));
    assert!(app.tracker.as_ref().unwrap().params.is_some());
    ctrl_k(&mut app);
    let tracker = app.tracker.as_ref().unwrap();
    assert!(tracker.spans.is_none(), "params popup swallows first");
    assert!(tracker.params.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.as_ref().unwrap().params.is_none());

    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none(), "tracker closed");
    ctrl_k(&mut app);
    assert!(app.tracker.is_none(), "Ctrl+K is inert on the Song page");

    open_song_target(&mut app);
    assert!(app.generator.is_some());
    ctrl_k(&mut app);
    assert!(
        app.tracker.is_none(),
        "Ctrl+K is inert behind the generator overlay"
    );
    assert!(app.generator.is_some());
}

#[test]
fn a_write_from_a_span_row_keeps_focus_on_that_span_when_inserting_before_it() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (12, A, None)]);
    cursor(&mut app, 8);
    open_editor(&mut app);
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12]);
    repeat(&mut app, KeyCode::Left, 4);
    assert_eq!(editor(&app).step, 4);
    repeat(&mut app, KeyCode::Up, 3);
    assert_eq!(focus(&app), SpanFocus::Span(2), "the step-12 span row");
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 4, 8, 12]);
    assert_eq!(
        focus(&app),
        SpanFocus::Span(3),
        "focus stays on the step-12 span"
    );
    assert_eq!(
        editor(&app).highlight,
        1,
        "highlight sits on the written span"
    );
    status_is(&app, "span 4 added · pattern used 1x");
}
