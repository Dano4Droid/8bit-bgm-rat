//! Ticket 04 feedback clearing: editing any field clears the inline error
//! and prior preview/commit result block, while navigation keeps it.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, press, select_regen_row};
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 70);
    (0..70)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn open_overlay(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

/// The rendered value text for a padded field label in a frame string.
fn shown_in_frame(frame: &str, label: &str) -> String {
    let padded = format!("{label:<20} ");
    let line = frame
        .lines()
        .find(|line| line.contains(&padded))
        .unwrap_or_else(|| panic!("{label} is rendered in:\n{frame}"));
    let tail = line.split(&padded).nth(1).unwrap_or("");
    tail.trim_end_matches(['│', ' ']).to_owned()
}

#[test]
fn editing_clears_the_inline_error_and_prior_result_block_but_navigation_does_not() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    open_overlay(&mut app, id);
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().result.is_some());
    let after_preview = frame(&mut app);
    assert!(after_preview.contains("Preview — seed"), "{after_preview}");

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Up);
    assert!(
        app.regeneration.as_ref().unwrap().result.is_some(),
        "navigation keeps the result block"
    );

    select_regen_row(&mut app, Row::Bass);
    press(&mut app, KeyCode::Right);
    assert!(
        app.regeneration.as_ref().unwrap().result.is_none(),
        "editing clears the result block"
    );
    assert!(!frame(&mut app).contains("Preview — seed"));

    // Overflowing the u64 seed shows an inline error and keeps the prior value.
    select_regen_row(&mut app, Row::Seed);
    let digits = "18446744073709551615"; // u64::MAX
    for ch in digits.chars() {
        press(&mut app, KeyCode::Char(ch));
    }
    assert_eq!(shown_in_frame(&frame(&mut app), "seed"), digits);
    press(&mut app, KeyCode::Char('6'));
    let error = app
        .regeneration
        .as_ref()
        .unwrap()
        .error
        .clone()
        .expect("overflow error");
    assert!(error.contains("overflow"), "{error}");
    assert_eq!(
        shown_in_frame(&frame(&mut app), "seed"),
        digits,
        "overflow leaves the previous value"
    );
    assert!(frame(&mut app).contains("overflow"));
    assert!(app.regeneration.as_ref().unwrap().result.is_none());

    // Editing the seed clears the error.
    press(&mut app, KeyCode::Backspace);
    assert!(app.regeneration.as_ref().unwrap().error.is_none());

    // A field edit also clears an error raised by an action.
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::FreezeChannel1);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.regeneration.as_ref().unwrap().error.is_some(),
        "duplicate freeze shows an error"
    );
    select_regen_row(&mut app, Row::Bass);
    press(&mut app, KeyCode::Right);
    assert!(app.regeneration.as_ref().unwrap().error.is_none());
}
