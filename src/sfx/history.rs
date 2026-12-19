//! SFX document snapshot history with typing-group coalescing.
//!
//! One history owns every content mutation regardless of UI focus. Plain
//! typing/deletion runs coalesce into one step; explicit boundaries (paste,
//! newline, structural edits, focus changes) close the open typing group.

use std::collections::VecDeque;

use super::document::SfxDocument;
use super::grid::SfxGrid;

/// Maximum number of undo snapshots kept for an SFX document.
pub(crate) const UNDO_CAP: usize = 100;

/// One atomic content snapshot: texts and their derived grid state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SfxSnapshot {
    pub document: SfxDocument,
    pub grid: SfxGrid,
}

/// Snapshot undo/redo stacks for one SFX document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SfxHistory {
    undo: VecDeque<SfxSnapshot>,
    redo: Vec<SfxSnapshot>,
    typing_open: bool,
}

impl SfxHistory {
    /// Record `before` for a mutation. With `coalesce` and an open typing
    /// group the existing snapshot is kept, merging the edit into it;
    /// otherwise a new snapshot is pushed and any redo history is dropped.
    pub(crate) fn record(&mut self, before: &SfxSnapshot, coalesce: bool) {
        if coalesce && self.typing_open {
            self.redo.clear();
            return;
        }
        self.undo.push_back(before.clone());
        if self.undo.len() > UNDO_CAP {
            self.undo.pop_front();
        }
        self.redo.clear();
        self.typing_open = coalesce;
    }

    /// Close the current typing group so the next coalesced edit starts a
    /// fresh undo step.
    pub(crate) fn close_typing_group(&mut self) {
        self.typing_open = false;
    }

    /// Drop all undo/redo snapshots and close any typing group.
    pub(crate) fn reset(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.typing_open = false;
    }

    /// Pop the previous snapshot, pushing `current` onto redo.
    pub(crate) fn undo(&mut self, current: &SfxSnapshot) -> Option<SfxSnapshot> {
        let previous = self.undo.pop_back()?;
        self.redo.push(current.clone());
        self.typing_open = false;
        Some(previous)
    }

    /// Pop the next redo snapshot, pushing `current` onto undo.
    pub(crate) fn redo(&mut self, current: &SfxSnapshot) -> Option<SfxSnapshot> {
        let next = self.redo.pop()?;
        self.undo.push_back(current.clone());
        if self.undo.len() > UNDO_CAP {
            self.undo.pop_front();
        }
        self.typing_open = false;
        Some(next)
    }
}
