//! Arrangement-slot mutations: insert, replace, duplicate and remove slots
//! in the open song's arrangement, each under one undo snapshot.
//!
//! The mutations themselves live in the shared operation layer
//! (`super::super::operations::arrangement_ops` via [`execute`]); this
//! module owns only the UI follow-ups — resolving the selected pool pattern
//! and arrangement cursor into operation targets, and advancing or clamping
//! the arrangement selection afterwards.

use super::super::app::App;
use super::super::operations::{OperationOutput, OperationRequest, execute};

impl App {
    /// Insert the selected pool pattern into the arrangement at the cursor slot.
    pub(crate) fn insert_arrangement_reference(&mut self) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        let old_len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
        let index = self.arrangement_selection.min(old_len);
        let _ = execute(
            self,
            OperationRequest::InsertArrangementReference {
                pattern_id: id,
                slot: index,
            },
        );
    }

    /// Replace the reference in the slot at the arrangement cursor with the
    /// selected pool pattern, through the operation layer. Only that one
    /// entry changes: no slot is added, so the play range, the cursor and
    /// every pattern definition stay as they are. A slot that already holds
    /// the selected pattern is a true no-op — no snapshot, no dirty flag.
    /// An empty arrangement falls back to the insert path in the operation.
    pub(crate) fn replace_arrangement_reference(&mut self) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        let Some(song) = self.song.as_ref() else {
            return;
        };
        let slot = if song.arrangement.is_empty() {
            0
        } else {
            self.arrangement_selection.min(song.arrangement.len() - 1)
        };
        let _ = execute(
            self,
            OperationRequest::ReplaceArrangementReference {
                pattern_id: id,
                slot,
            },
        );
    }

    /// Duplicate the focused arrangement slot as a new pool pattern (cloned
    /// and named like the pool copy), under one undo snapshot. No focused
    /// slot or missing pool pattern: no-op. The selections follow the new
    /// slot/pattern here.
    pub(crate) fn duplicate_arrangement_slot_as_pattern(&mut self) {
        let selection = self.arrangement_selection;
        let within = self.song.as_ref().is_some_and(|song| {
            song.arrangement
                .get(selection)
                .is_some_and(|id| song.pattern(*id).is_some())
        });
        if !within {
            return;
        }
        if let Ok(OperationOutput::ArrangementSlotDuplicatedAsPattern {
            pattern_id, slot, ..
        }) = execute(
            self,
            OperationRequest::DuplicateArrangementSlotAsPattern { slot: selection },
        ) {
            self.arrangement_selection = slot;
            self.pool_selection = Some(pattern_id);
        }
    }

    /// Duplicate the focused arrangement slot as another reference; the
    /// arrangement selection advances to the copy here.
    pub(crate) fn duplicate_arrangement_slot(&mut self) {
        let selection = self.arrangement_selection;
        let within = self
            .song
            .as_ref()
            .is_some_and(|song| selection < song.arrangement.len());
        if !within {
            return;
        }
        if let Ok(OperationOutput::ArrangementSlotDuplicated { slot, .. }) = execute(
            self,
            OperationRequest::DuplicateArrangementSlot { slot: selection },
        ) {
            self.arrangement_selection = slot;
        }
    }

    /// Clamp the arrangement cursor into the arrangement (the shared
    /// follow-up after a slot removal, by handler or API drain).
    pub(crate) fn clamp_arrangement_selection(&mut self) {
        let len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
        if self.arrangement_selection >= len {
            self.arrangement_selection = len.saturating_sub(1);
        }
    }

    /// Remove the focused arrangement slot; the selection clamps here.
    pub(crate) fn remove_arrangement_slot(&mut self) {
        let within = self
            .song
            .as_ref()
            .is_some_and(|song| self.arrangement_selection < song.arrangement.len());
        if !within {
            return;
        }
        let selection = self.arrangement_selection;
        if execute(
            self,
            OperationRequest::RemoveArrangementSlot { slot: selection },
        )
        .is_ok()
        {
            self.clamp_arrangement_selection();
        }
    }

    /// Move the focused arrangement slot by `delta`, clamped; the selection
    /// follows the slot here.
    pub(crate) fn move_arrangement_slot(&mut self, delta: i32) {
        let Some(len) = self.song.as_ref().map(|song| song.arrangement.len()) else {
            return;
        };
        if len < 2 {
            return;
        }
        let from = self.arrangement_selection.min(len - 1);
        let to = (from as i32 + delta).clamp(0, len as i32 - 1) as usize;
        if from == to {
            return;
        }
        if let Ok(OperationOutput::ArrangementSlotMoved { to, .. }) = execute(
            self,
            OperationRequest::MoveArrangementSlot { slot: from, to },
        ) {
            self.arrangement_selection = to;
        }
    }
}
