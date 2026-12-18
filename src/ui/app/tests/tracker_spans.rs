//! The tracker chord-span editor (`Ctrl+K`): opening gates, the focus model,
//! write/delete semantics, one-undo sessions and short-terminal scrolling.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, open_tracker, press, press_with};
use crate::model::chord::{Chord, ChordEntry, ChordMask, ChordSpan};
use crate::model::ids::ChordId;
use crate::ui::App;
use crate::ui::test_support::{draw, row_text};
use crate::ui::tracker::{SpanEditor, SpanFocus};

pub(super) const A: &str = "200000000000"; // root c
pub(super) const B: &str = "002000000000"; // root d
pub(super) const C: &str = "000020000000"; // root e
pub(super) const BASE: &str = "203000000000"; // derived root c, explicit base 2 -> root d
pub(super) const FOOTER: &str =
    "w write  Del delete  Esc close · spans affect Regenerate/Rebuild only";

pub(super) fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).unwrap()
}

pub(super) fn set_spans(app: &mut App, id: u64, spans: &[(u8, &str, Option<u8>)]) {
    let built: Vec<ChordSpan> = spans
        .iter()
        .map(|&(loc, notes, base)| ChordSpan {
            loc,
            notes: mask(notes),
            base,
        })
        .collect();
    set_pattern_spans(app, id, built);
}

pub(super) fn set_pattern_spans(app: &mut App, id: u64, spans: Vec<ChordSpan>) {
    let song = app.song.as_mut().unwrap();
    let pattern = song.patterns.iter_mut().find(|p| p.id == id).unwrap();
    pattern.chord_spans = spans;
}

pub(super) fn spans(app: &App, id: u64) -> Vec<ChordSpan> {
    app.song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .chord_spans
        .clone()
}

pub(super) fn locs(app: &App, id: u64) -> Vec<u8> {
    spans(app, id).iter().map(|span| span.loc).collect()
}

pub(super) fn editor(app: &App) -> SpanEditor {
    app.tracker
        .as_ref()
        .unwrap()
        .spans
        .clone()
        .expect("span editor open")
}

pub(super) fn focus(app: &App) -> SpanFocus {
    editor(app).focus
}

pub(super) fn status_is(app: &App, expected: &str) {
    assert_eq!(app.status_message(), Some(expected));
}

pub(super) fn ctrl_k(app: &mut App) {
    press_with(app, KeyCode::Char('k'), KeyModifiers::CONTROL);
}

pub(super) fn open_editor(app: &mut App) {
    ctrl_k(app);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_some(),
        "editor opens"
    );
}

pub(super) fn cursor(app: &mut App, step: usize) {
    app.tracker.as_mut().unwrap().cursor_step = step;
}

pub(super) fn repeat(app: &mut App, code: KeyCode, count: usize) {
    for _ in 0..count {
        press(app, code);
    }
}

/// Press `Down` until the wanted field row is focused.
pub(super) fn to_field(app: &mut App, want: SpanFocus) {
    for _ in 0..40 {
        if focus(app) == want {
            return;
        }
        press(app, KeyCode::Down);
    }
    panic!("field {want:?} never focused");
}

pub(super) fn rendered(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn entry(loc: u16, notes: &str, base: Option<u8>) -> ChordEntry {
    ChordEntry::notes(loc, mask(notes), base)
}

pub(super) fn root_mask(position: usize) -> String {
    let mut cells = ['0'; 12];
    cells[position] = '2';
    cells.iter().collect()
}

pub(super) fn rooted(count: usize) -> Vec<ChordEntry> {
    (0..count)
        .map(|i| ChordEntry::notes(i as u16 * 16, mask(&root_mask(i)), None))
        .collect()
}

pub(super) fn prog(id: ChordId, name: &str, entries: Vec<ChordEntry>) -> Chord {
    Chord {
        id,
        name: name.to_owned(),
        bars: 2,
        entries,
    }
}

/// Alpha (id 0): a based entry, a plain entry at loc 16, a repeat of the
/// first, and a third plain entry. Beta (id 1): two plain entries.
pub(super) fn two_progressions(app: &mut App) {
    let alpha = vec![
        entry(0, BASE, Some(2)),
        entry(16, B, None),
        ChordEntry::repeat(24, 0),
        entry(32, C, None),
    ];
    let beta = vec![entry(0, A, None), entry(8, C, Some(4))];
    let song = app.song.as_mut().unwrap();
    song.libraries.chords = vec![prog(0, "Alpha", alpha), prog(1, "Beta", beta)];
    song.generator.chord = 0;
}

pub(super) fn set_origin(app: &mut App, id: u64, chord: Option<ChordId>) {
    let song = app.song.as_mut().unwrap();
    let origin = chord.map(|chord| {
        let mut params = crate::model::song::GeneratorParams::from(&song.generator);
        params.chord = chord;
        crate::model::song::PatternOrigin {
            seed: 7,
            params,
            bass_row: crate::model::song::RowChoice::Basic,
            drums_row: crate::model::song::RowChoice::Basic,
            entries: Vec::new(),
        }
    });
    song.patterns
        .iter_mut()
        .find(|p| p.id == id)
        .unwrap()
        .origin = origin;
}

#[test]
fn opening_lists_spans_without_masks_and_an_empty_pattern_shows_no_spans() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (8, B, None)]);
    open_editor(&mut app);
    let state = editor(&app);
    assert_eq!(state.focus, SpanFocus::Span(0));
    assert_eq!(state.highlight, 0);
    let text = rendered(&mut app);
    assert!(text.contains("step 0 C"), "{text}");
    assert!(text.contains("step 8 D"), "{text}");
    for raw in [A, B, C, BASE] {
        assert!(!text.contains(raw), "raw mask {raw} in popup:\n{text}");
    }
    press(&mut app, KeyCode::Esc);
    set_spans(&mut app, id, &[]);
    open_editor(&mut app);
    assert_eq!(focus(&app), SpanFocus::Chord);
    let text = rendered(&mut app);
    assert!(text.contains("no spans"), "{text}");
    assert!(text.contains(FOOTER), "{text}");
    let footer_row = text
        .lines()
        .find(|row| row.contains(FOOTER))
        .expect("footer row");
    assert!(
        footer_row.trim_end().ends_with(FOOTER),
        "the footer row ends with exactly the hint line: {footer_row:?}"
    );
}

#[test]
fn esc_and_tab_close_without_mutating_and_opening_is_refused_while_playing() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    let (dirty, undo_len, before) = (app.is_dirty(), app.undo.len(), spans(&app, id));
    open_editor(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.as_ref().unwrap().spans.is_none());
    open_editor(&mut app);
    press(&mut app, KeyCode::Tab);
    assert!(app.tracker.as_ref().unwrap().spans.is_none());
    assert_eq!(spans(&app, id), before);
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);

    press(&mut app, KeyCode::Enter);
    assert!(app.is_playing(), "tracker playback started");
    let (dirty, undo_len, before) = (app.is_dirty(), app.undo.len(), spans(&app, id));
    ctrl_k(&mut app);
    assert!(app.tracker.as_ref().unwrap().spans.is_none(), "no popup");
    assert!(app.is_playing(), "transport keeps running");
    status_is(&app, "cannot open spans while playing");
    assert_eq!(spans(&app, id), before);
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    press(&mut app, KeyCode::Enter);
}

#[test]
fn the_source_defaults_to_the_origin_else_the_generator_and_resets_on_reopen() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    set_origin(&mut app, id, Some(1));
    cursor(&mut app, 5);
    open_editor(&mut app);
    let state = editor(&app);
    assert_eq!(state.chord_index, 1, "origin progression Beta");
    assert_eq!(state.entry, 0);
    assert_eq!(state.step, 5, "step starts at the tracker cursor");
    assert!(rendered(&mut app).contains("chord 1 Beta"));
    to_field(&mut app, SpanFocus::Chord);
    press(&mut app, KeyCode::Right);
    assert_eq!(editor(&app).chord_index, 0, "cycled away from the default");
    press(&mut app, KeyCode::Esc);

    set_origin(&mut app, id, None);
    cursor(&mut app, 6);
    open_editor(&mut app);
    let state = editor(&app);
    assert_eq!(
        state.chord_index, 0,
        "generator progression without an origin"
    );
    assert_eq!(state.step, 6);
    to_field(&mut app, SpanFocus::Chord);
    press(&mut app, KeyCode::Right);
    assert_eq!(editor(&app).chord_index, 1);
    press(&mut app, KeyCode::Esc);
    open_editor(&mut app);
    let state = editor(&app);
    assert_eq!(state.chord_index, 0, "no source choice is remembered");
    assert_eq!(state.entry, 0);
    assert_eq!(state.step, 6, "step resets to the cursor on reopen");
}

#[test]
fn a_pad_row_cursor_starts_the_step_at_15_it_wraps_and_w_writes_there() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    cursor(&mut app, 16);
    open_editor(&mut app);
    assert_eq!(editor(&app).step, 15, "pad row starts at step 15");
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Right);
    assert_eq!(editor(&app).step, 0, "15 wraps to 0");
    press(&mut app, KeyCode::Left);
    assert_eq!(editor(&app).step, 15, "0 wraps to 15");
    assert!(rendered(&mut app).contains("step 15"));
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 15]);
}

#[test]
fn cycling_chord_to_a_shorter_progression_clamps_the_entry_to_its_last() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    {
        let song = app.song.as_mut().unwrap();
        song.libraries.chords = vec![prog(0, "Alpha", rooted(11)), prog(1, "Beta", rooted(4))];
        song.generator.chord = 0;
    }
    open_editor(&mut app);
    to_field(&mut app, SpanFocus::Entry);
    repeat(&mut app, KeyCode::Right, 10);
    assert_eq!(editor(&app).entry, 10, "stored 0-based, displayed 11");
    let text = rendered(&mut app);
    assert!(text.contains("chord 0 Alpha"), "{text}");
    assert!(text.contains("entry 11 11.0 A#"), "{text}");
    to_field(&mut app, SpanFocus::Chord);
    press(&mut app, KeyCode::Right);
    let state = editor(&app);
    assert_eq!(state.chord_index, 1);
    assert_eq!(state.entry, 3, "clamped to the last entry, displayed 4");
    let text = rendered(&mut app);
    assert!(text.contains("chord 1 Beta"), "{text}");
    assert!(text.contains("entry 4 4.0 D#"), "{text}");
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Left);
    assert_eq!(editor(&app).step, 15);
    press(&mut app, KeyCode::Char('w'));
    let written = spans(&app, id);
    assert_eq!(written.len(), 2);
    assert_eq!(written[1].loc, 15);
    assert_eq!(written[1].notes, mask(&root_mask(3)), "Beta's last entry");
    assert_eq!(written[1].base, None);
}

#[test]
fn a_repeat_entry_writes_its_targets_mask_and_base_and_a_plain_entry_its_own() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    open_editor(&mut app);
    to_field(&mut app, SpanFocus::Entry);
    repeat(&mut app, KeyCode::Right, 2);
    assert_eq!(editor(&app).entry, 2, "the repeat entry");
    let text = rendered(&mut app);
    assert!(text.contains("entry 3 2.8 D"), "{text}");
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Char('w'));
    let written = spans(&app, id);
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].notes, mask(BASE), "target entry 0's mask");
    assert_eq!(written[0].base, Some(2), "target entry 0's base");

    to_field(&mut app, SpanFocus::Entry);
    press(&mut app, KeyCode::Left);
    assert_eq!(editor(&app).entry, 1);
    let text = rendered(&mut app);
    assert!(text.contains("entry 2 2.0 D"), "{text}");
    to_field(&mut app, SpanFocus::Step);
    repeat(&mut app, KeyCode::Right, 8);
    press(&mut app, KeyCode::Char('w'));
    let written = spans(&app, id);
    assert_eq!(locs(&app, id), vec![0, 8]);
    assert_eq!(written[1].notes, mask(B));
    assert_eq!(written[1].base, None, "no explicit base stays none");
}

#[test]
fn w_statuses_noop_and_steps_and_export_unchanged() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    press(&mut app, KeyCode::Char('c'));
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None), (12, A, None)]);
    app.song.as_mut().unwrap().arrangement.push(id);
    let steps_before = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();
    let compiled_before = crate::tracker::compile::compile(app.song.as_ref().unwrap()).unwrap();
    cursor(&mut app, 8);
    open_editor(&mut app);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12]);
    assert_eq!(spans(&app, id)[1].notes, mask(BASE));
    status_is(&app, "span 8 added · pattern used 2x");
    assert!(app.is_dirty());

    to_field(&mut app, SpanFocus::Entry);
    press(&mut app, KeyCode::Right);
    to_field(&mut app, SpanFocus::Step);
    assert_eq!(editor(&app).step, 8);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12], "w replaces in place");
    assert_eq!(spans(&app, id)[1].notes, mask(B));
    assert_eq!(spans(&app, id)[1].base, None);
    status_is(&app, "span 8 updated · pattern used 2x");

    to_field(&mut app, SpanFocus::Entry);
    press(&mut app, KeyCode::Right);
    to_field(&mut app, SpanFocus::Step);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8, 12], "w replaces in place again");
    assert_eq!(
        spans(&app, id)[1].notes,
        mask(BASE),
        "the repeat entry resolves to entry 0"
    );
    assert_eq!(spans(&app, id)[1].base, Some(2));
    status_is(&app, "span 8 updated · pattern used 2x");
    assert_eq!(
        app.song.as_ref().unwrap().pattern(id).unwrap().steps,
        steps_before
    );
    let compiled_after = crate::tracker::compile::compile(app.song.as_ref().unwrap()).unwrap();
    assert_eq!(compiled_after, compiled_before);

    app.set_status("keep me");
    let state_before = editor(&app);
    let (dirty, undo_len, before) = (app.is_dirty(), app.undo.len(), spans(&app, id));
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(spans(&app, id), before, "same-value write is a no-op");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    status_is(&app, "keep me");
    assert_eq!(focus(&app), state_before.focus);
    assert_eq!(editor(&app).highlight, state_before.highlight);
}

#[test]
fn a_bootstrap_write_above_step_0_creates_only_step_0_then_the_chosen_step() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    cursor(&mut app, 8);
    open_editor(&mut app);
    assert_eq!(focus(&app), SpanFocus::Chord);
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0]);
    assert_eq!(spans(&app, id)[0].notes, mask(BASE));
    status_is(&app, "span 0 added · pattern used 1x");
    assert_eq!(
        editor(&app).highlight,
        0,
        "highlight on the bootstrapped span"
    );
    assert_eq!(focus(&app), SpanFocus::Chord, "focus does not move");
    press(&mut app, KeyCode::Char('w'));
    assert_eq!(
        locs(&app, id),
        vec![0, 8],
        "a second write adds the mid-bar span"
    );
    assert_eq!(editor(&app).highlight, 1);
    status_is(&app, "span 8 added · pattern used 1x");

    let (_directory2, mut app2, _log2) = super::app();
    let id2 = open_tracker(&mut app2);
    two_progressions(&mut app2);
    open_editor(&mut app2);
    assert_eq!(editor(&app2).step, 0);
    press(&mut app2, KeyCode::Char('w'));
    assert_eq!(
        locs(&app2, id2),
        vec![0],
        "a step-0 write creates the first span"
    );
    status_is(&app2, "span 0 added · pattern used 1x");
}

#[test]
fn insert_and_enter_are_noops_in_the_span_popup_but_w_still_writes() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    two_progressions(&mut app);
    set_spans(&mut app, id, &[(0, A, None)]);
    cursor(&mut app, 8);
    open_editor(&mut app);
    app.set_status("keep me");
    let state_before = editor(&app);
    let (dirty, undo_len, before) = (app.is_dirty(), app.undo.len(), spans(&app, id));

    press(&mut app, KeyCode::Insert);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_some(),
        "popup stays open"
    );
    assert_eq!(spans(&app, id), before, "Insert writes nothing");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    status_is(&app, "keep me");
    assert_eq!(focus(&app), state_before.focus);
    assert_eq!(editor(&app).highlight, state_before.highlight);

    press(&mut app, KeyCode::Enter);
    assert!(
        app.tracker.as_ref().unwrap().spans.is_some(),
        "popup stays open"
    );
    assert_eq!(spans(&app, id), before, "Enter writes nothing");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    status_is(&app, "keep me");
    assert_eq!(focus(&app), state_before.focus);
    assert_eq!(editor(&app).highlight, state_before.highlight);

    press(&mut app, KeyCode::Char('W'));
    assert!(
        app.tracker.as_ref().unwrap().spans.is_some(),
        "popup stays open"
    );
    assert_eq!(spans(&app, id), before, "uppercase W writes nothing");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo_len);
    status_is(&app, "keep me");
    assert_eq!(focus(&app), state_before.focus);
    assert_eq!(editor(&app).highlight, state_before.highlight);

    press(&mut app, KeyCode::Char('w'));
    assert_eq!(locs(&app, id), vec![0, 8], "w still writes the span");
}

#[test]
fn the_span_editor_shows_the_shared_symbol_on_entries_and_spans() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    // Alpha's entries: a based Dm7-style mixed entry (root 2 = D with base 2),
    // D at 16, a repeat of the first, and E at 32.
    let dm7_mixed = "102001000309";
    let alpha = vec![
        entry(0, dm7_mixed, Some(2)),
        entry(16, B, None),
        ChordEntry::repeat(24, 0),
        entry(32, C, None),
    ];
    {
        let song = app.song.as_mut().unwrap();
        song.libraries.chords = vec![prog(0, "Alpha", alpha)];
        song.generator.chord = 0;
    }
    open_editor(&mut app);
    let text = rendered(&mut app);
    assert!(text.contains("entry 1 1.0 Dm7"), "{text}");
    to_field(&mut app, SpanFocus::Entry);
    press(&mut app, KeyCode::Right);
    assert!(rendered(&mut app).contains("entry 2 2.0 D"));
    press(&mut app, KeyCode::Right);
    assert!(rendered(&mut app).contains("entry 3 2.8 Dm7"));
    press(&mut app, KeyCode::Right);
    assert!(rendered(&mut app).contains("entry 4 3.0 E"));

    // The span rows use the same decoder.
    set_spans(&mut app, id, &[(0, dm7_mixed, Some(2))]);
    open_editor(&mut app);
    let text = rendered(&mut app);
    assert!(text.contains("step 0 Dm7"), "{text}");
}
