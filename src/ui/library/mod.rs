//! The Library tab: seven sub-pages over the open song's embedded library.
//!
//! One split layout serves every page: sub-tabs, the item list, the editor and the
//! action bar. The shared form-row rule lives in [`edit`]: a click focuses a row, name
//! rows use the one [`widgets::TextField`] name editor and numeric rows are
//! keyboard-edited without a caret. Page modules own their field schemes.

mod bass;
mod chords;
mod drums;
mod edit;
mod grid;
mod instruments;
mod keys;
mod mouse;
mod presets;
mod preview;
pub(crate) mod references;
mod reset;
mod rhythms;
mod rows;
mod state;
mod tones;
mod view;

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;

pub(crate) use self::preview::PreviewState;
pub(crate) use self::rows::Page;
pub(crate) use self::state::LibraryFocus;
pub(crate) use self::state::LibraryState;
use super::app::App;

#[allow(unused_imports)]
pub(crate) use self::chords::change_bars;
#[allow(unused_imports)]
pub(crate) use self::mouse::{
    action_click, cell_click, cell_right_click, field_click, item_click, subtab_click,
};

/// Draw the Library page into the content area.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    view::draw(app, frame, area);
}

/// Handle one Library key; returns whether it was consumed.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    keys::key(app, key)
}

/// Stop any running library preview; screen and tab changes call this.
pub(crate) fn stop_preview(app: &mut App) {
    preview::stop(app);
}

/// Mouse: select one chord entry row.
pub(crate) fn entry_click(app: &mut App, index: usize) {
    chords::entry_click(app, index);
}

/// The current page, for tests.
#[allow(dead_code)]
pub(crate) fn page(app: &App) -> Page {
    app.library.page
}

/// Move the Library cursor to a page, for tests and the status line.
#[allow(dead_code)]
pub(crate) fn show_page(app: &mut App, page: Page) {
    let mut state = std::mem::take(&mut app.library);
    keys::switch_page(app, &mut state, page);
    app.library = state;
}

/// The number of action buttons on the current page, for tests.
#[allow(dead_code)]
pub(crate) fn action_count(app: &App) -> usize {
    rows::actions(app.library.page).len()
}

/// Select the item with `id`, if present.
#[allow(dead_code)]
pub(crate) fn select_id(app: &mut App, state: &mut LibraryState, id: u32) {
    if let Some(index) = state
        .page
        .ids(app.library())
        .iter()
        .position(|candidate| *candidate == id)
    {
        state.item = index;
    }
}
