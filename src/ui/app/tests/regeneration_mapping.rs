//! Ticket 04 mapping and semantics at the GUI seam: seed/keep-seed request
//! mapping through the shared operation, override fields sent only when set,
//! and freeze toggle/validation behavior.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, press, select_regen_row};
use crate::model::layout::Layout;
use crate::model::song::{GeneratorParams, RowChoice};
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn open_fresh(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 70);
    (0..70)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn origin_seed(app: &crate::ui::App, id: u64) -> u64 {
    app.song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap()
        .seed
}

fn origin_params(app: &crate::ui::App, id: u64) -> GeneratorParams {
    app.song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap()
        .params
        .clone()
}

fn origin_rows(app: &crate::ui::App, id: u64) -> (RowChoice, RowChoice) {
    let origin = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap();
    (origin.bass_row, origin.drums_row)
}

fn preview_seed(frame: &str) -> u64 {
    let line = frame
        .lines()
        .find(|line| line.contains("Preview — seed "))
        .unwrap_or_else(|| panic!("preview header rendered in:\n{frame}"));
    let tail = line.split("Preview — seed ").nth(1).unwrap();
    tail.split_whitespace().next().unwrap().parse().unwrap()
}

fn commit(app: &mut crate::ui::App) {
    select_regen_row(app, Row::CommitRegeneration);
    press(app, KeyCode::Enter);
}

fn preview(app: &mut crate::ui::App) {
    select_regen_row(app, Row::PreviewCandidate);
    press(app, KeyCode::Enter);
}

#[test]
fn seed_and_keep_seed_map_to_the_request_without_conflict() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let start = origin_seed(&app, id);

    // Blank seed, keep off: next seed (origin seed + 1).
    open_fresh(&mut app, id);
    preview(&mut app);
    assert_eq!(preview_seed(&frame(&mut app)), start.wrapping_add(1));
    commit(&mut app);
    assert_eq!(origin_seed(&app, id), start.wrapping_add(1));
    assert!(app.regeneration.is_some(), "commit keeps the overlay open");
    press(&mut app, KeyCode::Esc);

    // Blank seed, keep on: the current stored seed is reused.
    open_fresh(&mut app, id);
    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    preview(&mut app);
    assert_eq!(preview_seed(&frame(&mut app)), start.wrapping_add(1));
    let before_commit = origin_seed(&app, id);
    commit(&mut app);
    assert_eq!(origin_seed(&app, id), before_commit);
    press(&mut app, KeyCode::Esc);

    // Explicit seed disables keep-seed, sends seed Some(value), keep false,
    // and clearing returns to the blank-seed keep toggle.
    open_fresh(&mut app, id);
    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    assert!(frame(&mut app).contains("keep seed"));
    select_regen_row(&mut app, Row::Seed);
    for ch in "7".chars() {
        press(&mut app, KeyCode::Char(ch));
    }
    let lines = frame(&mut app);
    assert!(
        lines
            .lines()
            .any(|line| line.contains("keep seed") && line.contains("(seed set)")),
        "explicit seed disables keep seed: {lines}"
    );
    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Right);
    preview(&mut app);
    assert_eq!(preview_seed(&frame(&mut app)), 7);
    commit(&mut app);
    assert_eq!(origin_seed(&app, id), 7);
    // Clearing returns to blank-seed behavior: keep on reuses seed 7.
    select_regen_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Delete);
    select_regen_row(&mut app, Row::KeepSeed);
    let lines = frame(&mut app);
    assert!(
        lines
            .lines()
            .any(|line| line.contains("keep seed") && line.contains("on")),
        "blank seed restores the keep toggle: {lines}"
    );
    preview(&mut app);
    assert_eq!(preview_seed(&frame(&mut app)), 7, "keep seed reuses 7");
}

#[test]
fn all_override_rows_start_unchanged_and_only_explicit_fields_are_sent() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let library = app.song.as_ref().unwrap().libraries.clone();
    {
        let origin = app
            .song
            .as_mut()
            .unwrap()
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap()
            .origin
            .as_mut()
            .unwrap();
        origin.params = GeneratorParams {
            preset: None,
            share_identical: false,
            speed: 276,
            meter: crate::model::step::Meter::COMMON,
            step: 16,
            chord: library.chords[0].id,
            bass: library.bass.last().unwrap().id,
            bass_quantize: 15,
            bass_final_bar: 8,
            drums: library.drums.last().unwrap().id,
            drums_final_bar: 4,
            melo_tone: library.tones.last().unwrap().id,
            sub_tone: library.tones.last().unwrap().id,
            melo_lowest_note: 33,
            melo_density: 4,
            melo_use16: false,
            transpose: -4,
            layout: Layout::DRUMS,
        };
        origin.bass_row = RowChoice::Final;
        origin.drums_row = RowChoice::Final;
    }
    let baseline = origin_params(&app, id);

    // All unchanged: nothing is overridden.
    open_fresh(&mut app, id);
    let lines = frame(&mut app);
    for label in [
        "bass",
        "drums",
        "bass quantize",
        "melody tone",
        "sub tone",
        "lowest note",
        "density",
        "use 16ths",
        "transpose",
        "default layout",
        "bass row",
        "drums row",
    ] {
        let padded = format!("{label:<20} ");
        assert!(
            lines
                .lines()
                .any(|line| line.contains(&padded) && line.contains("unchanged")),
            "{label} renders unchanged in:\n{lines}"
        );
    }
    commit(&mut app);
    assert_eq!(
        origin_params(&app, id),
        baseline,
        "unchanged sends no override"
    );
    assert_eq!(origin_rows(&app, id), (RowChoice::Final, RowChoice::Final));
    let after_unchanged = origin_params(&app, id);
    press(&mut app, KeyCode::Esc);

    // Only bass explicitly set: every other baseline stays intact.
    open_fresh(&mut app, id);
    select_regen_row(&mut app, Row::Bass);
    press(&mut app, KeyCode::Right);
    let expected_bass = library.bass[0].id;
    assert_ne!(expected_bass, after_unchanged.bass);
    commit(&mut app);
    let after_bass = origin_params(&app, id);
    assert_eq!(after_bass.bass, expected_bass);
    assert_eq!(
        GeneratorParams {
            bass: after_unchanged.bass,
            ..after_bass.clone()
        },
        after_unchanged,
        "only bass changed"
    );
    assert_eq!(origin_rows(&app, id), (RowChoice::Final, RowChoice::Final));
    press(&mut app, KeyCode::Esc);

    // Only layout explicitly set: the existing layout display cycles and only
    // that field is sent.
    open_fresh(&mut app, id);
    select_regen_row(&mut app, Row::Layout);
    press(&mut app, KeyCode::Right);
    let lines = frame(&mut app);
    assert!(
        lines
            .lines()
            .any(|line| line.contains("default layout") && line.contains("none")),
        "layout uses layout_text: {lines}"
    );
    commit(&mut app);
    let after_layout = origin_params(&app, id);
    assert_eq!(after_layout.layout, Layout::NONE);
    assert_eq!(
        GeneratorParams {
            layout: after_bass.layout,
            ..after_layout.clone()
        },
        after_bass,
        "only layout changed"
    );
    press(&mut app, KeyCode::Esc);

    // Only bass row explicitly set: only that row is sent.
    open_fresh(&mut app, id);
    select_regen_row(&mut app, Row::BassRow);
    press(&mut app, KeyCode::Right);
    commit(&mut app);
    assert_eq!(origin_rows(&app, id), (RowChoice::Basic, RowChoice::Final));
    assert_eq!(origin_params(&app, id), after_layout);
}

#[test]
fn freeze_toggles_send_tokens_and_duplicate_freeze_shows_inline_error_without_changes() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let source_steps = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();
    let source_melody: Vec<_> = source_steps.iter().map(|step| step.melody).collect();
    let before = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();

    open_fresh(&mut app, id);
    // Freeze melody and channel 1 alias to the same lane: the shared
    // resolver rejects the duplicate inline and changes nothing.
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::FreezeChannel1);
    press(&mut app, KeyCode::Enter);
    preview(&mut app);
    let state = app.regeneration.as_ref().unwrap();
    let error = state.error.clone().expect("duplicate freeze rejected");
    assert!(error.contains("freeze"), "{error}");
    assert!(state.result.is_none());
    assert!(frame(&mut app).contains(&error), "inline error rendered");
    assert_eq!(app.song, before, "refusal changes nothing");
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);
    commit(&mut app);
    assert!(app.regeneration.as_ref().unwrap().error.is_some());
    assert_eq!(app.song, before, "commit refusal changes nothing");
    assert_eq!(app.undo.len(), undo);

    // Unselect the duplicate, set an explicit seed and commit: the melody is
    // frozen to the source while the candidate regenerates at the seed.
    select_regen_row(&mut app, Row::FreezeChannel1);
    press(&mut app, KeyCode::Backspace);
    select_regen_row(&mut app, Row::Seed);
    for ch in "12345".chars() {
        press(&mut app, KeyCode::Char(ch));
    }
    preview(&mut app);
    let preview_lines = frame(&mut app);
    assert!(
        preview_lines.contains("Preview — seed 12345"),
        "{preview_lines}"
    );
    commit(&mut app);
    let committed_lines = frame(&mut app);
    assert!(
        committed_lines.contains(&format!(
            "Committed — Regenerated pattern \"{}\"",
            app.song.as_ref().unwrap().pattern(id).unwrap().name
        )),
        "{committed_lines}"
    );
    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    let committed_melody: Vec<_> = pattern.steps.iter().map(|step| step.melody).collect();
    assert_eq!(
        committed_melody, source_melody,
        "frozen melody stays stored"
    );
    assert_eq!(pattern.origin.as_ref().unwrap().seed, 12345);
    assert_eq!(app.undo.len(), undo + 1, "one commit snapshot");
    assert!(app.is_dirty());
    assert_eq!(app.pool_selection, Some(id));
}
