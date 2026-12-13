//! Shared audio test doubles: a controllable clock and a minimal compiled song.

use std::sync::{Arc, Mutex};

use super::silent::Clock;
use crate::tracker::CompiledSong;
use crate::tracker::compiled::CompiledChannel;

#[derive(Clone, Default)]
pub(super) struct FakeClock(Arc<Mutex<f64>>);

impl FakeClock {
    pub(super) fn advance(&self, seconds: f64) {
        let mut now = self.0.lock().unwrap();
        *now += seconds;
    }
}

impl Clock for FakeClock {
    fn seconds(&self) -> f64 {
        *self.0.lock().unwrap()
    }
}

/// Four steps of 15 ticks in one 60-tick slot.
pub(super) fn compiled() -> CompiledSong {
    CompiledSong {
        channels: std::array::from_fn(|_| CompiledChannel {
            notes: String::new(),
            tone: String::new(),
            volume: String::new(),
            effect: String::new(),
            speed: 1,
        }),
        step_tick_offsets: vec![0, 15, 30, 45],
        slot_tick_offsets: vec![0, 60],
    }
}
