//! Audio seam. Declarations only; the pyxel and silent implementations arrive in ticket 06.

use crate::model::ids::{InstrumentId, ToneId};

/// Compiled song handed to the audio seam. Opaque here: the tracker compiler owns its
/// contents from ticket 04, so this declaration must not invent a shape to undo.
pub struct CompiledSong;

/// Playhead position inside the played slice. Playback (ticket 06) owns the final shape.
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
