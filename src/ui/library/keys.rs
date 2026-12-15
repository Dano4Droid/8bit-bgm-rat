//! Library key dispatch: focus cycling, list actions and every page editor.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use super::super::format::move_selection;
use super::edit;
use super::rows::{self, Action, Page};
use super::state::{LibraryFocus, LibraryState};
use super::{
    bass, chords, drums, instruments, presets, preview, references, reset, rhythms, tones,
};

pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    let mut state = std::mem::take(&mut app.library);
    let handled = key_inner(app, &mut state, key);
    app.library = state;
    handled
}

/// Direction of a Shift+[ / Shift+] sub-tab switch: -1 previous, +1 next.
/// Terminals report it either as `{`/`}` (with or without SHIFT) or as
/// `[`/`]` with SHIFT; both are accepted. Ctrl/Alt combos are left to their
/// earlier handlers in the shell input layer.
fn shift_bracket(key: KeyEvent) -> Option<i32> {
    if key.modifiers.contains(KeyModifiers::CONTROL) || key.modifiers.contains(KeyModifiers::ALT) {
        return None;
    }
    match key.code {
        KeyCode::Char('{') => Some(-1),
        KeyCode::Char('}') => Some(1),
        KeyCode::Char('[') if key.modifiers.contains(KeyModifiers::SHIFT) => Some(-1),
        KeyCode::Char(']') if key.modifiers.contains(KeyModifiers::SHIFT) => Some(1),
        _ => None,
    }
}

fn key_inner(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    // Shift+[ / Shift+] switch sub-tabs from any focus (and in read-only
    // mode), preserving focus and resetting the new page via switch_page.
    if let Some(delta) = shift_bracket(key) {
        let page = if delta < 0 {
            previous_page(state.page)
        } else {
            next_page(state.page)
        };
        switch_page(app, state, page);
        return true;
    }
    if app.song.is_none() {
        return read_only_key(state, key);
    }
    if key.code == KeyCode::Esc {
        preview::stop(app);
        if state.focus == LibraryFocus::Editor {
            if state.page.is_name_row(state.row) {
                return edit::name_row_key(app, state, key);
            }
            if state.page == Page::Chords && state.row == 1 && state.bars_draft.is_some() {
                state.bars_draft = None;
                return true;
            }
            if state.page == Page::Chords && state.row == 2 && state.loc_draft.is_some() {
                state.loc_draft = None;
                return true;
            }
        }
        state.name_field = None;
        return true;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return control_key(app, state, key);
    }
    match key.code {
        KeyCode::Tab => {
            cycle_focus(state, 1);
            return true;
        }
        KeyCode::BackTab => {
            cycle_focus(state, -1);
            return true;
        }
        _ => {}
    }
    match state.focus {
        LibraryFocus::Subtabs => subtab_key(state, key),
        LibraryFocus::List => list_key(app, state, key),
        LibraryFocus::Editor => editor_key(app, state, key),
        LibraryFocus::Actions => action_key(app, state, key),
    }
}

fn read_only_key(state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Tab => {
            cycle_focus(state, 1);
            true
        }
        KeyCode::BackTab => {
            cycle_focus(state, -1);
            true
        }
        _ => false,
    }
}

fn previous_page(page: Page) -> Page {
    let index = Page::ALL
        .iter()
        .position(|candidate| *candidate == page)
        .unwrap_or(0);
    Page::ALL[(index + Page::ALL.len() - 1) % Page::ALL.len()]
}

fn next_page(page: Page) -> Page {
    let index = Page::ALL
        .iter()
        .position(|candidate| *candidate == page)
        .unwrap_or(0);
    Page::ALL[(index + 1) % Page::ALL.len()]
}

fn cycle_focus(state: &mut LibraryState, delta: i32) {
    let order = [
        LibraryFocus::Subtabs,
        LibraryFocus::List,
        LibraryFocus::Editor,
        LibraryFocus::Actions,
    ];
    let index = order
        .iter()
        .position(|focus| *focus == state.focus)
        .unwrap_or(0) as i32;
    let next = (index + delta).rem_euclid(order.len() as i32) as usize;
    state.focus = order[next];
    if state.focus != LibraryFocus::Editor {
        edit::leave_name_row(state);
        state.numstock = 0;
    }
}

fn subtab_key(state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Down | KeyCode::Enter => state.focus = LibraryFocus::List,
        KeyCode::Up => state.focus = LibraryFocus::Actions,
        _ => return false,
    }
    true
}

fn list_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    let library = app.library();
    let len = state.page.len(library);
    match key.code {
        KeyCode::Up => select_item(app, state, -1),
        KeyCode::Down => select_item(app, state, 1),
        KeyCode::PageUp => select_item(app, state, -10),
        KeyCode::PageDown => select_item(app, state, 10),
        KeyCode::Home => {
            select_item(app, state, -(len as i32));
        }
        KeyCode::End => select_item(app, state, len as i32),
        KeyCode::Enter => {
            state.focus = LibraryFocus::Editor;
            edit::leave_name_row(state);
        }
        KeyCode::Char('a') | KeyCode::Char('A') => add_item(app, state),
        KeyCode::F(2) => {
            state.focus = LibraryFocus::Editor;
            state.row = state.page.name_row();
            state.column = 0;
            edit::leave_name_row(state);
            edit::sync_name_field(app, state);
        }
        KeyCode::Delete => delete_item(app, state),
        KeyCode::Left => state.focus = LibraryFocus::Subtabs,
        KeyCode::Right => state.focus = LibraryFocus::Editor,
        _ => return false,
    }
    true
}

fn editor_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if state.page.is_name_row(state.row) && edit::name_row_key(app, state, key) {
        return true;
    }
    if (key.code == KeyCode::Char('p') || key.code == KeyCode::Char('P'))
        && state.page.has_preview()
    {
        ensure_grid_row(state);
        preview::toggle(app, state);
        return true;
    }
    match state.page {
        Page::Presets => presets::key(app, state, key),
        Page::Chords => chords::key(app, state, key),
        Page::Bass => bass::key(app, state, key),
        Page::Drums => drums::key(app, state, key),
        Page::Rhythms => rhythms::key(app, state, key),
        Page::Tones => tones::key(app, state, key),
        Page::Instruments => instruments::key(app, state, key),
    }
}

fn ensure_grid_row(state: &mut LibraryState) {
    if state.page.is_grid_row(state.row) {
        return;
    }
    state.row = 1;
    state.column = 0;
}

fn action_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    let actions = rows::actions(state.page);
    match key.code {
        KeyCode::Left => {
            state.action = state.action.saturating_sub(1);
        }
        KeyCode::Right => {
            state.action = (state.action + 1).min(actions.len().saturating_sub(1));
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            if let Some(action) = actions.get(state.action).copied() {
                run_action(app, state, action);
            }
        }
        KeyCode::Up => state.focus = LibraryFocus::List,
        KeyCode::Down => state.focus = LibraryFocus::Subtabs,
        _ => return false,
    }
    true
}

fn control_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up if state.focus == LibraryFocus::List => {
            reorder(app, state, -1);
            true
        }
        KeyCode::Down if state.focus == LibraryFocus::List => {
            reorder(app, state, 1);
            true
        }
        _ => match state.page {
            Page::Presets => presets::control_key(app, state, key),
            Page::Chords => chords::control_key(app, state, key),
            Page::Bass => bass::control_key(app, state, key),
            Page::Drums => drums::control_key(app, state, key),
            Page::Rhythms => rhythms::control_key(app, state, key),
            Page::Tones => tones::control_key(app, state, key),
            Page::Instruments => instruments::control_key(app, state, key),
        },
    }
}

pub(super) fn switch_page(app: &mut App, state: &mut LibraryState, page: Page) {
    preview::stop(app);
    app.selected_tone = None;
    app.selected_instrument = None;
    state.switch(page);
}

fn select_item(app: &mut App, state: &mut LibraryState, delta: i32) {
    preview::stop(app);
    let len = state.page.len(app.library());
    move_selection(&mut state.item, len, delta);
    state.snapshot_taken = false;
    state.numstock = 0;
    edit::leave_name_row(state);
    state.error = None;
}

fn toggle_preview(app: &mut App, state: &mut LibraryState) {
    preview::toggle(app, state);
}

fn add_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    match state.page {
        Page::Presets => presets::add(app, state),
        Page::Chords => chords::add(app, state),
        Page::Bass => bass::add(app, state),
        Page::Drums => drums::add(app, state),
        Page::Rhythms => rhythms::add(app, state),
        Page::Tones => tones::add(app, state),
        Page::Instruments => instruments::add(app, state),
    }
}

fn copy_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    match state.page {
        Page::Presets => presets::copy(app, state),
        Page::Chords => chords::copy(app, state),
        Page::Bass => bass::copy(app, state),
        Page::Drums => drums::copy(app, state),
        Page::Rhythms => rhythms::copy(app, state),
        Page::Tones => tones::copy(app, state),
        Page::Instruments => instruments::copy(app, state),
    }
}

fn delete_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    if chords::refuse_page_edit(app, state) {
        return;
    }
    let Some(id) = selected_id(app, state) else {
        return;
    };
    let blockers = references::blockers(app.song.as_ref(), state.page, id);
    if !blockers.is_empty() {
        state.error = Some(format!(
            "cannot delete {} {id}: used by {}",
            state.page.label().to_lowercase(),
            blockers.join(", ")
        ));
        return;
    }
    reset::delete(app, state);
}

fn selected_id(app: &App, state: &LibraryState) -> Option<u32> {
    state.page.ids(app.library()).get(state.item).copied()
}

fn reorder(app: &mut App, state: &mut LibraryState, delta: i32) {
    preview::stop(app);
    if chords::refuse_page_edit(app, state) {
        return;
    }
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    let len = state.page.len(library);
    if len < 2 {
        return;
    }
    let index = state.item.min(len - 1);
    let target = (index as i32 + delta).clamp(0, len as i32 - 1) as usize;
    if target == index {
        return;
    }
    swap(library, state.page, index, target);
    app.mark_edited();
    state.item = target;
    state.snapshot_taken = false;
}

fn swap(library: &mut crate::model::library::Library, page: Page, a: usize, b: usize) {
    match page {
        Page::Presets => library.presets.swap(a, b),
        Page::Chords => library.chords.swap(a, b),
        Page::Bass => library.bass.swap(a, b),
        Page::Drums => library.drums.swap(a, b),
        Page::Rhythms => library.rhythms.swap(a, b),
        Page::Tones => library.tones.swap(a, b),
        Page::Instruments => library.instruments.swap(a, b),
    }
}

pub(super) fn run_action(app: &mut App, state: &mut LibraryState, action: Action) {
    match action {
        Action::Add => add_item(app, state),
        Action::Copy => copy_item(app, state),
        Action::Delete => delete_item(app, state),
        Action::Preview => toggle_preview(app, state),
        Action::Apply => {
            if state.page == Page::Presets {
                presets::apply(app, state);
            }
        }
        Action::Reset => reset::reset(app, state),
    }
}
