//! The Library tab's persistent cursor, focus and shared name-editor state.

use super::super::widgets::TextField;
use super::rows::Page;

/// Which surface owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFocus {
    Subtabs,
    List,
    Editor,
    Actions,
}

/// The Library tab's persistent state.
#[derive(Debug, Clone)]
pub struct LibraryState {
    pub page: Page,
    pub focus: LibraryFocus,
    pub item: usize,
    pub list_scroll: usize,
    pub row: usize,
    pub column: usize,
    pub entry: usize,
    pub action: usize,
    pub error: Option<String>,
    pub name_field: Option<TextField>,
    pub name_original: String,
    pub numstock: u32,
    pub snapshot_taken: bool,
    pub bars_draft: Option<u16>,
    pub loc_draft: Option<u16>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            page: Page::Presets,
            focus: LibraryFocus::Subtabs,
            item: 0,
            list_scroll: 0,
            row: 0,
            column: 0,
            entry: 0,
            action: 0,
            error: None,
            name_field: None,
            name_original: String::new(),
            numstock: 0,
            snapshot_taken: false,
            bars_draft: None,
            loc_draft: None,
        }
    }
}

impl LibraryState {
    /// Select a page, starting at its first item.
    pub(crate) fn switch(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.item = 0;
        self.list_scroll = 0;
        self.row = 0;
        self.column = 0;
        self.entry = 0;
        self.action = 0;
        self.error = None;
        self.name_field = None;
        self.snapshot_taken = false;
        self.numstock = 0;
        self.bars_draft = None;
        self.loc_draft = None;
    }
}
