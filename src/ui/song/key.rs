//! Song-page keymap and action-button dispatch: keys and buttons route to the
//! pool, arrangement, transport and generator operations.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use super::super::dialog::{ConfirmAction, Dialog};
use super::super::generator;
use super::super::mouse::SongPatternCommand;
use super::super::regeneration;
use super::super::screen::Tab;
use super::SongPane;
use super::info;
use super::warnings;

/// Handle a Song-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: KeyEvent) -> bool {
    if app.song.is_none() {
        return false;
    }
    // The read-only Warnings popup owns input while it is open.
    if app.warnings_open {
        return warnings::key(app, key);
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Left => app.set_play_start(app.arrangement_selection),
            KeyCode::Right => app.set_play_end(app.arrangement_selection),
            KeyCode::Up => app.move_song_item(-1),
            KeyCode::Down => app.move_song_item(1),
            KeyCode::Backspace if key.modifiers.contains(KeyModifiers::SHIFT) => {
                app.reset_play_range();
            }
            _ => return false,
        }
        return true;
    }

    // `Shift+P` inserts and plain `p` replaces, whichever pane has focus; the
    // uppercase arm accepts SHIFT with or without it, but never CONTROL/ALT.
    // `Shift+G` opens the pattern generator and plain `g` the song generator.
    // `t`/`Shift+T` cycle the song-default BPM from either pane, accepting
    // the same Shift event forms as `Shift+G`.
    // `b`/`d` toggle regen rows only from pool focus, while from arrangement
    // focus plain `d` duplicates the slot as a reference and `Shift+D`
    // duplicates it as a new pool pattern.
    let no_ctrl_alt = !key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    match key.code {
        KeyCode::Tab => {
            if app.song_focus == SongPane::Pool {
                app.stop_playback_if_song();
            }
            app.song_focus = match app.song_focus {
                SongPane::Pool => SongPane::Arrangement,
                SongPane::Arrangement => SongPane::Pool,
            };
        }
        KeyCode::Up => app.move_song_selection(-1),
        KeyCode::Down => app.move_song_selection(1),
        KeyCode::PageUp => app.move_song_selection(-10),
        KeyCode::PageDown => app.move_song_selection(10),
        KeyCode::Home => app.move_song_selection(-1000),
        KeyCode::End => app.move_song_selection(1000),
        KeyCode::Enter => app.open_tracker_for_selection(),
        KeyCode::Char('P') if no_ctrl_alt => app.insert_arrangement_reference(),
        KeyCode::Char('p') if no_ctrl_alt => app.replace_arrangement_reference(),
        KeyCode::Char('b') | KeyCode::Char('B')
            if no_ctrl_alt && app.song_focus == SongPane::Pool =>
        {
            app.toggle_bass_regen_row()
        }
        KeyCode::Char('d') | KeyCode::Char('D')
            if no_ctrl_alt && app.song_focus == SongPane::Pool =>
        {
            app.toggle_drums_regen_row()
        }
        KeyCode::Char('D') if no_ctrl_alt && app.song_focus == SongPane::Arrangement => {
            app.duplicate_arrangement_slot_as_pattern()
        }
        KeyCode::Char('d')
            if no_ctrl_alt
                && app.song_focus == SongPane::Arrangement
                && key.modifiers.contains(KeyModifiers::SHIFT) =>
        {
            app.duplicate_arrangement_slot_as_pattern()
        }
        KeyCode::Char('d') if no_ctrl_alt && app.song_focus == SongPane::Arrangement => {
            app.duplicate_arrangement_slot()
        }
        KeyCode::Delete => match app.song_focus {
            SongPane::Pool => request_delete_pattern(app),
            SongPane::Arrangement => app.remove_arrangement_slot(),
        },
        KeyCode::Char(' ') => app.toggle_song_transport(),
        KeyCode::Char('l') | KeyCode::Char('L') => app.toggle_song_looping(),
        KeyCode::Char('c') | KeyCode::Char('C') => {
            if let Some(id) = app.selected_pool() {
                app.copy_pattern(id);
            }
        }
        KeyCode::F(2) => app.prompt_rename_pattern(),
        KeyCode::Char('i') | KeyCode::Char('I') if app.song_focus == SongPane::Pool => {
            info::open(app);
        }
        KeyCode::Char('w') | KeyCode::Char('W') => warnings::open(app),
        KeyCode::Char('n') | KeyCode::Char('N') => app.new_empty_pattern(),
        KeyCode::Char('T') if no_ctrl_alt => app.cycle_song_bpm(-1),
        KeyCode::Char('t') if no_ctrl_alt && key.modifiers.contains(KeyModifiers::SHIFT) => {
            app.cycle_song_bpm(-1)
        }
        KeyCode::Char('t') if no_ctrl_alt => app.cycle_song_bpm(1),
        KeyCode::Char('r') | KeyCode::Char('R') if no_ctrl_alt => {
            command(app, SongPatternCommand::Regenerate);
        }
        KeyCode::Char('G') if no_ctrl_alt => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        KeyCode::Char('g') if no_ctrl_alt && key.modifiers.contains(KeyModifiers::SHIFT) => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        KeyCode::Char('g') if no_ctrl_alt => {
            generator::open(app, generator::GeneratorTarget::Song);
        }
        KeyCode::Char('e') | KeyCode::Char('E') => app.set_tab(Tab::Export),
        _ => return false,
    }
    true
}

/// Handle a key while the pattern info popup is open; returns whether it consumed it.
pub(crate) fn info_key(app: &mut App, key: KeyEvent) -> bool {
    info::key(app, key)
}

fn request_delete_pattern(app: &mut App) {
    let Some(id) = app.selected_pool() else {
        return;
    };
    let (uses, name) = {
        let Some(song) = app.song.as_ref() else {
            return;
        };
        let rows = app.cached_song_rows(song);
        let uses = rows.uses(id);
        let name = rows
            .pattern_index(id)
            .and_then(|index| song.patterns.get(index))
            .map_or_else(|| "pattern".to_owned(), |pattern| pattern.name.clone());
        (uses, name)
    };
    if uses == 0 {
        app.delete_pattern(id);
        return;
    }
    app.dialog = Some(Dialog::confirm(
        format!("Delete {name}? It is used by {uses} slot(s)."),
        &["Delete", "Cancel"],
        ConfirmAction::DeletePattern(id),
    ));
}

/// Run a Song action button.
pub(crate) fn command(app: &mut App, command: SongPatternCommand) {
    match command {
        SongPatternCommand::New => app.new_empty_pattern(),
        SongPatternCommand::Copy => {
            if let Some(id) = app.selected_pool() {
                app.copy_pattern(id);
            }
        }
        SongPatternCommand::Generate => {
            generator::open(app, generator::GeneratorTarget::Pattern);
        }
        SongPatternCommand::Regenerate => match app.song_focus {
            SongPane::Pool => regeneration::open_selected_pool(app),
            SongPane::Arrangement => regeneration::open_selected_slot(app),
        },
        SongPatternCommand::Delete => match app.song_focus {
            SongPane::Pool => request_delete_pattern(app),
            SongPane::Arrangement => app.remove_arrangement_slot(),
        },
        SongPatternCommand::Info => info::open(app),
        SongPatternCommand::Insert => app.insert_arrangement_reference(),
        SongPatternCommand::Replace => app.replace_arrangement_reference(),
        SongPatternCommand::Duplicate => app.duplicate_arrangement_slot(),
        SongPatternCommand::Remove => app.remove_arrangement_slot(),
        SongPatternCommand::Open => app.open_tracker_for_selection(),
    }
}
