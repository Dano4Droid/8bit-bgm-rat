//! Library mouse actions: sub-tabs, list rows, form rows, grid cells and buttons.

use super::super::app::App;
use super::edit;
use super::keys;
use super::preview;
use super::rows::{self, Page};
use super::state::LibraryFocus;
use super::{bass, chords, drums, rhythms};

/// Mouse: a sub-tab label.
pub(crate) fn subtab_click(app: &mut App, index: usize) {
    let mut state = std::mem::take(&mut app.library);
    if let Some(page) = Page::ALL.get(index).copied() {
        keys::switch_page(app, &mut state, page);
        state.focus = LibraryFocus::Subtabs;
    }
    app.library = state;
}

/// Mouse: a list row.
pub(crate) fn item_click(app: &mut App, index: usize) {
    let mut state = std::mem::take(&mut app.library);
    preview::stop(app);
    let len = state.page.len(app.library());
    state.item = index.min(len.saturating_sub(1));
    state.focus = LibraryFocus::List;
    state.snapshot_taken = false;
    edit::leave_name_row(&mut state);
    app.library = state;
}

/// Mouse: a form row.
pub(crate) fn field_click(app: &mut App, row: usize) {
    let mut state = std::mem::take(&mut app.library);
    if app.song.is_none() {
        app.library = state;
        return;
    }
    if row != state.row {
        preview::stop(app);
        state.numstock = 0;
        edit::leave_name_row(&mut state);
    }
    state.row = row.min(state.page.rows().len().saturating_sub(1));
    state.focus = LibraryFocus::Editor;
    edit::sync_name_field(app, &mut state);
    app.library = state;
}

/// Mouse: a grid or mask cell.
pub(crate) fn cell_click(app: &mut App, row: usize, column: usize) {
    let mut state = std::mem::take(&mut app.library);
    if app.song.is_none() {
        app.library = state;
        return;
    }
    preview::stop(app);
    state.row = row;
    state.column = column;
    state.focus = LibraryFocus::Editor;
    state.snapshot_taken = false;
    match state.page {
        Page::Chords => chords::cycle_mask(app, &mut state),
        Page::Bass => bass::cycle_cell(app, &mut state),
        Page::Drums => drums::cycle_cell(app, &mut state),
        Page::Rhythms => rhythms::cycle_cell(app, &mut state),
        _ => {}
    }
    app.library = state;
}

/// Mouse: right-click clears a grid cell to a hold.
pub(crate) fn cell_right_click(app: &mut App, row: usize, column: usize) {
    let mut state = std::mem::take(&mut app.library);
    if app.song.is_none() {
        app.library = state;
        return;
    }
    preview::stop(app);
    state.row = row;
    state.column = column;
    state.focus = LibraryFocus::Editor;
    match state.page {
        Page::Bass => bass::clear_cell(app, &mut state),
        Page::Drums => drums::clear_cell(app, &mut state),
        Page::Rhythms => rhythms::clear_cell(app, &mut state),
        _ => {}
    }
    app.library = state;
}

/// Mouse: an action-bar button.
pub(crate) fn action_click(app: &mut App, index: usize) {
    let mut state = std::mem::take(&mut app.library);
    if let Some(action) = rows::actions(state.page).get(index).copied() {
        state.action = index;
        keys::run_action(app, &mut state, action);
    }
    app.library = state;
}
