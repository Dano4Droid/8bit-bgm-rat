//! The Library tab: seven sub-pages over the open song's embedded library.
//!
//! One split layout serves every page: sub-tabs, the item list, the editor and the
//! action bar. The shared form-row rule lives in [`edit`]: a click focuses a row, name
//! rows use the one [`widgets::TextField`] name editor and numeric rows are
//! keyboard-edited without a caret. Page modules own their field schemes.

mod bass;
// The chord page's pure model helpers are crate-visible: the shared
// operation layer reuses their validation instead of restating it.
pub(crate) mod chords;
mod drums;
mod edit;
mod grid;
mod instruments;
mod keys;
mod mouse;
mod paste;
mod presets;
mod preview;
pub(crate) mod references;
pub(crate) mod reset;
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

pub(crate) use self::chords::{LOCKED_MESSAGE, replacement_edits_progressions};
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

/// Route bracketed-paste text into the focused Library text or numeric editor.
pub(crate) fn paste(app: &mut App, text: &str) {
    self::paste::paste(app, text);
}

/// Stop any running library preview; screen and tab changes call this.
pub(crate) fn stop_preview(app: &mut App) {
    preview::stop(app);
}

/// Mouse: select one chord entry row.
pub(crate) fn entry_click(app: &mut App, index: usize) {
    chords::entry_click(app, index);
}

/// Move the Library cursor to a page, for tests and the status line.
#[allow(dead_code)]
pub(crate) fn show_page(app: &mut App, page: Page) {
    let mut state = std::mem::take(&mut app.library);
    keys::switch_page(app, &mut state, page);
    app.library = state;
}
