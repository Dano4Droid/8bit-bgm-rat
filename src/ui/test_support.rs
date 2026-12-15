//! Shared test doubles: a recording audio backend and frame helpers without a TTY.

use std::cell::RefCell;
use std::rc::Rc;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

use super::App;
use crate::audio::{Audio, AudioState, StepPosition};
use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;

/// One request the shell made through the audio seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Note(u8, ToneId),
    Instrument(u8, InstrumentId, ToneId),
    StopPreview,
    Play {
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    },
    SetLooped(bool),
    Stop,
    Library(usize),
}

/// A call log shared with the test that owns the audio handle inside the app.
pub type CallLog = Rc<RefCell<Vec<Call>>>;

/// A playhead position shared between a test and the recording backend owning it.
///
/// Tests grab the handle before boxing the backend into the app, then set the
/// position the fake reports — test support only, never a production seam.
pub type PositionHandle = Rc<RefCell<Option<StepPosition>>>;

/// An audio backend that records requests instead of making sound.
pub struct RecordingAudio {
    calls: CallLog,
    state: AudioState,
    position: PositionHandle,
}

impl RecordingAudio {
    /// A silent ready backend with an empty log.
    pub fn new() -> (Self, CallLog) {
        let calls = CallLog::default();
        (
            Self {
                calls: Rc::clone(&calls),
                state: AudioState::Ready,
                position: Rc::new(RefCell::new(None)),
            },
            calls,
        )
    }

    /// A backend that reports the given status.
    pub fn with_state(state: AudioState) -> (Self, CallLog) {
        let (mut audio, calls) = Self::new();
        audio.state = state;
        (audio, calls)
    }

    /// The shared handle a test sets the reported playhead position through.
    pub fn position_handle(&self) -> PositionHandle {
        Rc::clone(&self.position)
    }

    /// Pretend the transport is running: the playhead reports a position.
    pub fn set_playing(&mut self, playing: bool) {
        let mut position = self.position.borrow_mut();
        if playing {
            if position.is_none() {
                *position = Some(StepPosition { slot: 0, step: 0 });
            }
        } else {
            *position = None;
        }
    }
}

impl Audio for RecordingAudio {
    fn state(&self) -> AudioState {
        self.state.clone()
    }

    fn set_library(&mut self, library: &Library) {
        self.calls
            .borrow_mut()
            .push(Call::Library(library.tones.len()));
    }

    fn preview_note(&mut self, note: u8, tone: ToneId) {
        self.calls.borrow_mut().push(Call::Note(note, tone));
    }

    fn preview_instrument(&mut self, note: u8, instrument: InstrumentId, tone: ToneId) {
        self.calls
            .borrow_mut()
            .push(Call::Instrument(note, instrument, tone));
    }

    fn play(
        &mut self,
        _compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    ) {
        // A test-set playhead wins; otherwise playback starts at the top.
        let mut position = self.position.borrow_mut();
        if position.is_none() {
            *position = Some(StepPosition { slot: 0, step: 0 });
        }
        drop(position);
        self.calls.borrow_mut().push(Call::Play {
            start_slot,
            end_slot,
            slice_start_tick,
            seek_tick,
            looped,
        });
    }

    fn set_looped(&mut self, looped: bool) {
        self.calls.borrow_mut().push(Call::SetLooped(looped));
    }

    fn stop(&mut self) {
        *self.position.borrow_mut() = None;
        self.calls.borrow_mut().push(Call::Stop);
    }

    fn stop_preview(&mut self) {
        self.calls.borrow_mut().push(Call::StopPreview);
    }

    fn position(&self) -> Option<StepPosition> {
        *self.position.borrow()
    }
}

/// Render one frame and return its buffer.
pub fn draw(app: &mut App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    terminal.backend().buffer().clone()
}

/// The text of one frame row.
pub fn row_text(buffer: &Buffer, y: u16) -> String {
    let area = buffer.area;
    (area.x..area.right())
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audition_requests_reach_the_fake_during_playback_without_touching_the_transport() {
        let (mut audio, calls) = RecordingAudio::new();
        audio.set_playing(true);
        audio.preview_note(60, 0);
        audio.preview_instrument(60, 0, 7);
        audio.stop_preview();
        assert_eq!(
            calls.borrow().as_slice(),
            [
                Call::Note(60, 0),
                Call::Instrument(60, 0, 7),
                Call::StopPreview,
            ]
        );
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 0 }));
    }

    #[test]
    fn a_test_set_playhead_position_is_what_position_reports() {
        let (mut audio, _calls) = RecordingAudio::new();
        let position = audio.position_handle();
        assert_eq!(audio.position(), None);

        *position.borrow_mut() = Some(StepPosition { slot: 2, step: 5 });
        assert_eq!(audio.position(), Some(StepPosition { slot: 2, step: 5 }));

        audio.stop();
        assert_eq!(audio.position(), None, "stopping clears the playhead");

        audio.set_playing(true);
        assert_eq!(
            audio.position(),
            Some(StepPosition { slot: 0, step: 0 }),
            "pretended playback starts at the top"
        );
    }

    #[test]
    fn stop_preview_is_recorded_unconditionally() {
        let (mut audio, calls) = RecordingAudio::new();
        audio.set_playing(true);
        audio.stop_preview();
        audio.set_playing(false);
        audio.stop_preview();
        assert_eq!(
            calls.borrow().as_slice(),
            [Call::StopPreview, Call::StopPreview]
        );
        assert_eq!(audio.position(), None);
    }
}
