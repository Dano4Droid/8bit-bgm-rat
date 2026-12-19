//! Ticket 04: the combined Files table over songs and saved SFX.

use ratatui::crossterm::event::KeyCode;

use super::{app, click, press, seed_sfx, seed_song, wheel};
use crate::storage::song_path;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn names(app: &crate::ui::App) -> Vec<(FileKind, &str)> {
    app.files
        .iter()
        .map(|row| (row.kind, row.name.as_str()))
        .collect()
}

fn row_containing(buffer: &ratatui::buffer::Buffer, needle: &str) -> u16 {
    (0..buffer.area.height)
        .find(|y| {
            let text = row_text(buffer, *y);
            text.contains(needle) && !text.contains("kind")
        })
        .unwrap_or_else(|| panic!("no rendered row contains {needle:?}"))
}

fn seed_titled_song(app: &mut crate::ui::App, name: &str, title: &str) {
    super::generated(app);
    app.song.as_mut().expect("song").metadata.title = title.to_owned();
    assert!(app.save_to(name, None));
}

#[test]
fn files_table_lists_songs_then_sfx_sorted_with_kind_and_placeholders() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "beta");
    seed_song(directory.path(), "Alpha");
    seed_titled_song(&mut app, "titled", "Pretty");
    seed_sfx(directory.path(), "Zap");
    seed_sfx(directory.path(), "echo");
    assert!(app.sfx.is_none(), "SFX rows appear with no active SFX");
    assert!(directory.path().join("sfx").is_dir());

    app.set_tab(Tab::Files);
    assert_eq!(
        names(&app),
        vec![
            (FileKind::Song, "Alpha"),
            (FileKind::Song, "beta"),
            (FileKind::Song, "titled"),
            (FileKind::Sfx, "echo"),
            (FileKind::Sfx, "Zap"),
        ],
        "songs first then SFX, each group case-insensitively sorted"
    );
    let titled = &app.files[2];
    assert_eq!(titled.display_name(), "Pretty");
    assert!(titled.bpm.is_some() && titled.bars > 0 && titled.patterns > 0);
    let sfx = &app.files[3];
    assert_eq!((sfx.bpm, sfx.bars, sfx.patterns), (None, 0, 0));

    let buffer = draw(&mut app, 120, 30);
    let lines: Vec<String> = (0..30).map(|y| row_text(&buffer, y)).collect();
    let header = lines
        .iter()
        .find(|line| line.contains("name") && line.contains("kind"))
        .expect("Files header is rendered");
    for column in ["name", "kind", "BPM", "bars", "patterns", "modified"] {
        assert!(header.contains(column), "header has {column}: {header}");
    }
    let pretty = lines
        .iter()
        .find(|line| line.contains("Pretty") && line.contains("song"))
        .expect("titled song row");
    assert!(pretty.contains("song"), "{pretty}");
    assert!(
        !pretty.contains("titled"),
        "display title replaces the song file name: {pretty}"
    );
    let echo = lines
        .iter()
        .find(|line| line.contains("echo"))
        .expect("sfx row");
    assert!(echo.contains("sfx"), "{echo}");
    assert!(
        echo.matches('-').count() >= 3,
        "SFX row renders - for BPM, bars and patterns: {echo}"
    );
}

#[test]
fn empty_workspace_lists_no_rows_and_keeps_creation_controls() {
    let (_directory, mut app, _log) = app();
    app.set_tab(Tab::Files);
    assert!(
        app.files.is_empty(),
        "missing sfx/ and no songs yield zero rows"
    );
    let buffer = draw(&mut app, 120, 30);
    let text: String = (0..30)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("Files in this folder"), "{text}");
    assert!(text.contains("New Song"), "{text}");
    assert!(text.contains("New SFX"), "{text}");
}

#[test]
fn missing_sfx_folder_yields_only_song_rows() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "OnlySong");
    app.set_tab(Tab::Files);
    assert_eq!(names(&app), vec![(FileKind::Song, "OnlySong")]);
}

#[test]
fn selection_moves_across_both_groups_by_keys_mouse_and_wheel() {
    let (directory, mut app, _log) = app();
    for name in ["A", "B", "C", "D"] {
        seed_song(directory.path(), name);
    }
    for name in ["E", "F", "G", "H"] {
        seed_sfx(directory.path(), name);
    }
    app.set_tab(Tab::Files);
    assert_eq!(app.file_selection, 0);

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.file_selection, 3, "last song");
    press(&mut app, KeyCode::Down);
    assert_eq!(app.file_selection, 4, "arrow crosses into SFX");
    assert_eq!(app.files[app.file_selection].name, "E");
    press(&mut app, KeyCode::End);
    assert_eq!(app.file_selection, 7);
    press(&mut app, KeyCode::Home);
    assert_eq!(app.file_selection, 0);
    press(&mut app, KeyCode::PageDown);
    assert_eq!(
        app.file_selection, 7,
        "PageDown clamps across the combined list"
    );
    press(&mut app, KeyCode::PageUp);
    assert_eq!(app.file_selection, 0);

    let buffer = draw(&mut app, 120, 30);
    let sfx_y = row_containing(&buffer, "sfx");
    click(&mut app, 4, sfx_y);
    assert_eq!(app.file_selection, 4, "mouse row click selects an SFX row");
    wheel(&mut app, 10, sfx_y, true);
    assert_eq!(app.file_selection, 7);
    wheel(&mut app, 10, sfx_y, false);
    assert_eq!(app.file_selection, 4);
}

#[test]
fn combined_list_scrolls_and_renders_beyond_a_page() {
    let (directory, mut app, _log) = app();
    for index in 0..14 {
        seed_song(directory.path(), &format!("S{index:02}"));
    }
    for index in 0..8 {
        seed_sfx(directory.path(), &format!("F{index:02}"));
    }
    app.set_tab(Tab::Files);
    assert_eq!(app.files.len(), 22);

    draw(&mut app, 100, 16);
    press(&mut app, KeyCode::End);
    assert_eq!(app.file_selection, 21);
    let buffer = draw(&mut app, 100, 16);
    assert!(
        app.file_scroll > 0,
        "list scrolls to keep the last row visible"
    );
    let lines: Vec<String> = (0..16).map(|y| row_text(&buffer, y)).collect();
    assert!(
        lines.iter().any(|line| line.contains("F07")),
        "last SFX row is rendered after scrolling: {lines:?}"
    );

    let visible_index = app.file_scroll + 1;
    let visible_name = app.files[visible_index].name.clone();
    let y = row_containing(&buffer, &visible_name);
    click(&mut app, 4, y);
    assert_eq!(
        app.file_selection, visible_index,
        "row click maps through the scroll offset"
    );

    press(&mut app, KeyCode::Home);
    let buffer = draw(&mut app, 100, 16);
    assert_eq!(app.file_scroll, 0);
    let lines: Vec<String> = (0..16).map(|y| row_text(&buffer, y)).collect();
    assert!(lines.iter().any(|line| line.contains("S00")), "{lines:?}");
}

#[test]
fn activating_files_refreshes_both_groups_and_selection_follows_or_clamps() {
    let (directory, mut app, _log) = app();
    app.set_tab(Tab::Files);
    assert!(app.files.is_empty(), "empty workspace");
    app.set_tab(Tab::Song);
    seed_song(directory.path(), "Beta");
    seed_song(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Delta");
    seed_sfx(directory.path(), "Gamma");

    app.set_tab(Tab::Files);
    assert_eq!(
        names(&app),
        vec![
            (FileKind::Song, "Alpha"),
            (FileKind::Song, "Beta"),
            (FileKind::Sfx, "Delta"),
            (FileKind::Sfx, "Gamma"),
        ],
        "opening Files refreshes songs and SFX"
    );

    app.file_selection = 1; // Beta
    seed_song(directory.path(), "Aardvark");
    press(&mut app, KeyCode::F(5));
    assert_eq!(
        names(&app)[app.file_selection],
        (FileKind::Song, "Beta"),
        "selection follows the same file across refresh"
    );
    assert_eq!(app.file_selection, 2);

    app.file_selection = 4; // Gamma (last SFX)
    app.file_scroll = 4;
    std::fs::remove_file(crate::sfx::storage::sfx_path(directory.path(), "Gamma")).unwrap();
    press(&mut app, KeyCode::F(5));
    assert_eq!(
        names(&app)[app.file_selection],
        (FileKind::Sfx, "Delta"),
        "removed selection clamps the previous index to the new length"
    );
    assert_eq!(app.file_selection, 3);
    assert_eq!(
        app.file_scroll, 3,
        "scroll clamps to keep selection visible"
    );

    app.set_tab(Tab::Song);
    seed_sfx(directory.path(), "Omega");
    app.set_tab(Tab::Files);
    assert!(
        names(&app).contains(&(FileKind::Sfx, "Omega")),
        "switching back to Files refreshes both groups"
    );
}

#[test]
fn a_failing_sfx_source_empties_only_sfx_and_shows_an_error_status() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    std::fs::write(directory.path().join("sfx"), b"not a folder").unwrap();
    app.set_tab(Tab::Files);
    assert_eq!(names(&app), vec![(FileKind::Song, "Alpha")]);
    let status = app.status_message().expect("SFX failure is shown");
    assert!(status.contains("cannot list SFX"), "{status}");
}

#[test]
fn a_failing_song_source_empties_only_songs_and_shows_an_error_status() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    std::fs::remove_dir_all(directory.path()).unwrap();
    app.set_tab(Tab::Files);
    assert!(app.files.is_empty());
    let status = app.status_message().expect("song failure is shown");
    assert!(status.contains("cannot list songs"), "{status}");
    assert!(!status.contains("cannot list SFX"), "{status}");
}

#[test]
fn rename_and_delete_act_on_selected_sfx_rows_and_enter_opens_them() {
    use crate::ui::dialog::Dialog;

    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Zap");
    app.set_tab(Tab::Files);
    app.file_selection = 1;
    assert_eq!(app.files[app.file_selection].kind, FileKind::Sfx);

    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename SFX prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Rename SFX");
            assert_eq!(field.value(), "Zap");
        }
        other => panic!("expected Rename SFX, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Delete);
    match app.dialog.as_ref().expect("delete SFX confirm") {
        Dialog::Confirm { confirm, .. } => {
            assert!(confirm.prompt.contains("Delete SFX Zap"), "{confirm:?}");
        }
        other => panic!("expected delete confirm, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    assert!(song_path(directory.path(), "Alpha").exists());
    assert_eq!(app.tab(), Tab::Files);

    // Enter opens the selected SFX row and enters SFX mode.
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(
        app.sfx
            .as_ref()
            .and_then(|sfx| sfx.filename().map(str::to_owned)),
        Some("Zap".to_owned())
    );
    assert!(app.song.is_none());
}
