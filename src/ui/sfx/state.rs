//! SFX tab view state: focus, selected voice, cursor, picker and placeholders.

use crate::storage::FileEntry;

/// Which SFX surface owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SfxFocus {
    Text,
    Grid,
}

/// The Open picker overlay's state.
#[derive(Debug, Clone)]
pub(crate) struct SfxPicker {
    pub entries: Vec<FileEntry>,
    pub selection: usize,
}

impl SfxPicker {
    pub(crate) fn new(entries: Vec<FileEntry>) -> Self {
        Self {
            entries,
            selection: 0,
        }
    }

    pub(crate) fn selected_name(&self) -> Option<&str> {
        self.entries
            .get(self.selection)
            .map(|entry| entry.name.as_str())
    }
}

/// SFX tab view state (not part of the saved document).
#[derive(Debug, Clone)]
pub(crate) struct SfxUiState {
    pub focus: SfxFocus,
    pub selected_voice: usize,
    /// Char-indexed cursor in the selected voice's text pane.
    pub cursor: usize,
    /// First visible line of the selected voice's text pane.
    pub scroll: usize,
    pub picker: Option<SfxPicker>,
    /// Runtime-only loop placeholder for later playback tickets.
    pub loop_enabled: bool,
    /// SFX-local note entry octave (`O-1..O9`).
    pub entry_octave: i8,
    /// Grid cursor row (0 = first row; `timed_rows` is the editable pad row).
    pub grid_row: usize,
    /// Grid cursor cell column: `voice * 2` note, `voice * 2 + 1` command.
    pub grid_column: usize,
    /// First visible grid row.
    pub grid_scroll: usize,
}

impl SfxUiState {
    pub(crate) fn fresh() -> Self {
        Self {
            focus: SfxFocus::Text,
            selected_voice: 0,
            cursor: 0,
            scroll: 0,
            picker: None,
            loop_enabled: false,
            entry_octave: 4,
            grid_row: 0,
            grid_column: 0,
            grid_scroll: 0,
        }
    }

    /// Reset per-document view state: focus, voice, cursor, loop and octave.
    pub(crate) fn reset_document(&mut self) {
        *self = Self::fresh();
    }
}
