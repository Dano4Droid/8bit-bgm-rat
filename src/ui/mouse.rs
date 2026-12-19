//! Per-render mouse-target registry: every clickable element records its rectangle and
//! action, and a click resolves the topmost rectangle containing the cell.

use ratatui::layout::Rect;

use super::screen::Tab;

/// A command a Files-page button runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCommand {
    New,
    NewSfx,
    Open,
    Save,
    SaveAs,
    Rename,
    Delete,
    Refresh,
}

/// A Song-page pool or arrangement action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongPatternCommand {
    New,
    Copy,
    Generate,
    Regenerate,
    Delete,
    Info,
    Insert,
    Replace,
    Duplicate,
    Remove,
    Open,
}

/// A command a Configs-page button runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigCommand {
    New,
    SaveFromSong,
    ApplyToSong,
    Rename,
    Delete,
    Refresh,
}

/// A scrollable area a wheel event may target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListId {
    Files,
    Templates,
    Help,
    Chat,
}

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Tab(Tab),
    FileRow(usize),
    TemplateRow(usize),
    FileCommand(FileCommand),
    ConfigCommand(ConfigCommand),
    Export,
    SongPatternRow(usize),
    SongSlotRow(usize),
    SongPattern(SongPatternCommand),
    PlayRangeTie,
    PlayRangeStart,
    PlayRangeEnd,
    StripKey(u8),
    OctaveDown,
    OctaveUp,
    Scroll(ListId),
    LibrarySubtab(usize),
    LibraryItem(usize),
    LibraryField(usize),
    LibraryEntry(usize),
    LibraryCell {
        row: usize,
        column: usize,
    },
    LibraryAction(usize),
    /// Clicking the chat transcript area focuses it for scrolling.
    ChatFocusTranscript,
    /// Clicking the chat session id line focuses the box for editing.
    ChatFocusSessionId,
    /// Clicking the chat input row focuses it for typing.
    ChatFocusInput,
    /// Clicking the SFX header opens the shared-tempo editor.
    SfxTempo,
}

/// One registered rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseTarget {
    pub rect: Rect,
    pub action: MouseAction,
}

/// Every target recorded during the latest render pass, in draw order.
#[derive(Debug, Clone, Default)]
pub struct MouseRegistry {
    targets: Vec<MouseTarget>,
}

impl MouseRegistry {
    /// Forget last frame's targets; the shell calls this before rendering.
    pub fn clear(&mut self) {
        self.targets.clear();
    }

    /// Record a target before the elements drawn later can cover it.
    pub fn push(&mut self, rect: Rect, action: MouseAction) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }
        self.targets.push(MouseTarget { rect, action });
    }

    /// The topmost action at a cell.
    pub fn action_at(&self, x: u16, y: u16) -> Option<MouseAction> {
        self.targets
            .iter()
            .rev()
            .find(|target| contains(target.rect, x, y))
            .map(|target| target.action)
    }

    /// The topmost scroll target at a cell, ignoring ordinary click targets drawn above it.
    pub fn wheel_at(&self, x: u16, y: u16) -> Option<MouseAction> {
        self.targets
            .iter()
            .rev()
            .find(|target| {
                matches!(target.action, MouseAction::Scroll(_)) && contains(target.rect, x, y)
            })
            .map(|target| target.action)
    }
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_topmost_rect_wins() {
        let mut registry = MouseRegistry::default();
        registry.push(Rect::new(0, 0, 10, 10), MouseAction::Tab(Tab::Files));
        registry.push(Rect::new(2, 2, 4, 4), MouseAction::Export);
        assert_eq!(registry.action_at(4, 4), Some(MouseAction::Export));
        assert_eq!(registry.action_at(9, 9), Some(MouseAction::Tab(Tab::Files)));
        assert_eq!(registry.action_at(20, 20), None);
        registry.clear();
        assert_eq!(registry.action_at(4, 4), None);
    }
}
