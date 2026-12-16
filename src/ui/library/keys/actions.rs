//! Library list actions: add, copy, delete and reorder, delegated to
//! the shared operation layer. Selection, row and preview follow-ups
//! stay here as view state.

use super::super::super::app::App;
use super::super::super::operations::{LibraryKind, OperationOutput, OperationRequest, execute};
use super::super::chords;
use super::super::edit;
use super::super::preview;
use super::super::rows::Page;
use super::super::state::LibraryState;

pub(super) fn add_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    match execute(
        app,
        OperationRequest::AddLibraryItem {
            kind: LibraryKind::from_page(state.page),
        },
    ) {
        Ok(OperationOutput::LibraryItemAdded { index, .. }) => {
            select_created(state, index, true);
        }
        Ok(_) => {}
        Err(error) => state.error = Some(error.message()),
    }
}

pub(super) fn copy_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    let Some(id) = selected_id(app, state) else {
        return;
    };
    match execute(
        app,
        OperationRequest::CopyLibraryItem {
            kind: LibraryKind::from_page(state.page),
            id,
        },
    ) {
        Ok(OperationOutput::LibraryItemCopied { index, .. }) => {
            select_created(state, index, false);
        }
        Ok(_) => {}
        Err(error) => state.error = Some(error.message()),
    }
}

/// View follow-ups after a created item joins the list. Add resets
/// the grid column; copy keeps it, exactly as the page handlers did.
fn select_created(state: &mut LibraryState, index: usize, reset_column: bool) {
    state.item = index;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
    match state.page {
        Page::Bass | Page::Drums | Page::Rhythms => {
            state.row = 1;
            if reset_column {
                state.column = 0;
            }
        }
        Page::Chords => {
            state.entry = 0;
            state.row = 0;
        }
        Page::Instruments => {
            state.row = 0;
            state.column = 0;
        }
        _ => state.row = 0,
    }
}

pub(super) fn delete_item(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    if chords::refuse_page_edit(app, state) {
        return;
    }
    let Some(id) = selected_id(app, state) else {
        return;
    };
    match execute(
        app,
        OperationRequest::DeleteLibraryItem {
            kind: LibraryKind::from_page(state.page),
            id,
        },
    ) {
        Ok(_) => {
            state.snapshot_taken = false;
            edit::leave_name_row(state);
            state.row = 0;
            let len = state.page.len(app.library());
            state.item = state.item.min(len.saturating_sub(1));
            state.error = None;
        }
        Err(error) => state.error = Some(error.message()),
    }
}

fn selected_id(app: &App, state: &LibraryState) -> Option<u32> {
    state.page.ids(app.library()).get(state.item).copied()
}

pub(super) fn reorder(app: &mut App, state: &mut LibraryState, delta: i32) {
    preview::stop(app);
    if chords::refuse_page_edit(app, state) {
        return;
    }
    let len = state.page.len(app.library());
    if len < 2 {
        return;
    }
    let index = state.item.min(len - 1);
    let target = (index as i32 + delta).clamp(0, len as i32 - 1) as usize;
    if target == index {
        return;
    }
    let Some(id) = selected_id(app, state) else {
        return;
    };
    match execute(
        app,
        OperationRequest::MoveLibraryItem {
            kind: LibraryKind::from_page(state.page),
            id,
            to_index: target,
        },
    ) {
        Ok(OperationOutput::LibraryItemMoved { changed, .. }) => {
            if changed {
                state.item = target;
                state.snapshot_taken = false;
            }
        }
        Ok(_) => {}
        Err(error) => state.error = Some(error.message()),
    }
}
