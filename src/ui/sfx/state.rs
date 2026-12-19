//! SFX tab view state: focus, selected voice, cursor, picker and placeholders.

use crate::storage::FileEntry;

/// Which SFX surface owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SfxFocus {
    Neutral,
    Text,
    Grid,
}

impl SfxFocus {
    /// Advance along the Neutral → Text → Grid → Neutral ring.
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Neutral => Self::Text,
            Self::Text => Self::Grid,
            Self::Grid => Self::Neutral,
        }
    }

    /// Reverse along the ring: Neutral → Grid → Text → Neutral.
    pub(crate) fn previous(self) -> Self {
        match self {
            Self::Neutral => Self::Grid,
            Self::Text => Self::Neutral,
            Self::Grid => Self::Text,
        }
    }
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

/// The command-cell overlay editor: single-line text with wrapping/scrolling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandEditor {
    pub voice: usize,
    pub row: usize,
    pub is_tail: bool,
    pub text: Vec<char>,
    pub cursor: usize,
    pub scroll: usize,
    pub error: Option<String>,
}

impl CommandEditor {
    pub(crate) fn new(voice: usize, row: usize, is_tail: bool, initial: &str) -> Self {
        let text: Vec<char> = initial.chars().collect();
        let cursor = text.len();
        Self {
            voice,
            row,
            is_tail,
            text,
            cursor,
            scroll: 0,
            error: None,
        }
    }

    pub(crate) fn value(&self) -> String {
        self.text.iter().collect()
    }

    pub(crate) fn insert(&mut self, inserted: &str) {
        let chars: Vec<char> = inserted.chars().collect();
        let count = chars.len();
        let cursor = self.cursor.min(self.text.len());
        self.text.splice(cursor..cursor, chars);
        self.cursor = cursor + count;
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
    /// Open command-cell overlay editor, if any.
    pub command_editor: Option<CommandEditor>,
    /// Runtime-only loop toggle, never persisted.
    pub loop_enabled: bool,
    /// Whether the previous frame drew an active SFX playback, so the loop
    /// performs one final redraw after a one-shot ends.
    pub playback_was_active: bool,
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
            focus: SfxFocus::Neutral,
            selected_voice: 0,
            cursor: 0,
            scroll: 0,
            picker: None,
            command_editor: None,
            loop_enabled: false,
            playback_was_active: false,
            entry_octave: 4,
            grid_row: 0,
            grid_column: 0,
            grid_scroll: 0,
        }
    }

    /// Reset per-document view state: focus (Neutral), voice, cursor, loop
    /// and octave.
    pub(crate) fn reset_document(&mut self) {
        *self = Self::fresh();
    }
}
