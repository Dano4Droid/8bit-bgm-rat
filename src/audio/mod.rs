//! Audio seam: the `Audio` trait every caller uses, backend selection/init, and the
//! current playhead position.
//!
//! The real backend drives pyxel's four channels with the compiled song's slices; the
//! silent fallback (pyxel unavailable, init error/panic, or a runtime audio error) keeps
//! the playhead moving from a wall clock while playback and audition are no-ops.

mod player;
mod position;
mod pyxel_backend;
mod silent;

use std::any::Any;
use std::panic::UnwindSafe;
use std::sync::OnceLock;

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;

use player::Player;
use pyxel_backend::PyxelSink;
use silent::{Clock, SilentAudio};

/// The four pyxel channels the whole audio module works with.
pub(super) const CHANNELS: usize = 4;

/// Playhead position inside the played slice: the slot being played and the step within
/// that slot (0-based, as the tracker grid numbers rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepPosition {
    pub slot: usize,
    pub step: usize,
}

/// The single seam every audio caller uses (spec: Playback).
pub trait Audio {
    fn preview_note(&mut self, note: u8, tone: ToneId);
    fn preview_instrument(&mut self, note: u8, instrument: InstrumentId, tone: ToneId);
    fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    );
    fn stop(&mut self);
    fn stop_preview(&mut self);
    fn position(&self) -> Option<StepPosition>;
}
