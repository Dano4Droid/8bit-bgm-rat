//! The Library Chords list prefixes each progression with its stable id, the
//! number the Generator's chord fields show for that progression.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, form, open_song_target, press_with};
use crate::model::song::Song;
use crate::ui::generator::Row;
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn on_chords(app: &mut crate::ui::App, item: usize) {
    app.set_tab(Tab::Library);
    library::show_page(app, Page::Chords);
    app.library.item = item;
    app.library.focus = LibraryFocus::List;
    app.library.error = None;
}

fn song(app: &crate::ui::App) -> &Song {
    app.song.as_ref().expect("song")
}

/// The list label for one progression: the id aligned to two columns, a space,
/// then the name (`0  Name`, `10 Name`).
fn label(id: u32, name: &str) -> String {
    format!("{:<2} {}", id, name)
}

fn screen_text(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 180, 45);
    (0..45)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn pairs(app: &crate::ui::App) -> Vec<(u32, String)> {
    song(app)
        .libraries
        .chords
        .iter()
        .map(|chord| (chord.id, chord.name.clone()))
        .collect()
}

#[test]
fn chords_list_shows_stable_ids_that_survive_reorder_and_match_the_generator() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_chords(&mut app, 0);

    let before = pairs(&app);
    assert!(before.len() > 10, "built-ins include a multi-digit id");
    let multi = before
        .iter()
        .find(|(id, _name)| *id >= 10)
        .expect("a multi-digit id")
        .clone();

    // The rendered list carries each row's own id, aligned across widths.
    let screen = screen_text(&mut app);
    for (id, name) in &before[..2] {
        assert!(
            screen.contains(&label(*id, name)),
            "list shows id {id} for {name:?}"
        );
    }
    assert!(
        screen.contains(&label(multi.0, &multi.1)),
        "multi-digit id aligns in the list: {} {}",
        multi.0,
        multi.1
    );
    let first_at = screen
        .find(&label(before[0].0, &before[0].1))
        .expect("first row rendered");
    let second_at = screen
        .find(&label(before[1].0, &before[1].1))
        .expect("second row rendered");
    assert!(first_at < second_at, "list order before reorder");

    // Moving the second progression to the top keeps its id attached to its
    // name: reordering renumbers nothing.
    app.library.item = 1;
    app.library.focus = LibraryFocus::List;
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    let after = pairs(&app);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
    let mut sorted_before = before.clone();
    sorted_before.sort();
    let mut sorted_after = after.clone();
    sorted_after.sort();
    assert_eq!(sorted_before, sorted_after);

    // The moved row now leads the rendered list under its own id.
    let screen = screen_text(&mut app);
    let now_first = screen
        .find(&label(after[0].0, &after[0].1))
        .expect("reordered first row rendered");
    let now_second = screen
        .find(&label(after[1].0, &after[1].1))
        .expect("reordered second row rendered");
    assert!(
        now_first < now_second,
        "moved progression leads the list with its own id"
    );

    // The Generator's chord field shows that same stable id.
    let (id, name) = after[0].clone();
    open_song_target(&mut app);
    form(&mut app).chord = id;
    let state = app.generator.as_ref().expect("overlay open");
    let chord_at = state
        .rows()
        .iter()
        .position(|row| *row == Row::Chord)
        .expect("chord field row visible on the song form");
    let values = state.values();
    assert_eq!(values[chord_at], id.to_string());
    assert!(
        screen.contains(&label(id, &name)),
        "generator id {id} is the list prefix for {name:?}"
    );
}
