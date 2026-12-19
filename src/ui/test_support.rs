//! Shared test doubles: a recording audio backend and frame helpers without a TTY.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

use super::App;
use super::chat::runner::{ChatEvent, ChatRequest, ChatRunner};
use crate::audio::{Audio, AudioState, StepPosition};
use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;

/// One request the shell made through the audio seam.
#[derive(Debug, Clone, PartialEq)]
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
    MmlSynced {
        voices: Vec<String>,
        start_secs: f64,
        total_secs: f64,
        looped: bool,
    },
    MmlRaw {
        voices: Vec<String>,
        total_secs: Option<f64>,
        looped: bool,
    },
    SfxAudition {
        pitch: u8,
        tone: u32,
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

/// An MML elapsed-seconds handle shared with the recording backend.
pub type MmlHandle = Rc<RefCell<Option<f64>>>;

/// An audio backend that records requests instead of making sound.
pub struct RecordingAudio {
    calls: CallLog,
    state: AudioState,
    position: PositionHandle,
    mml_position: MmlHandle,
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
                mml_position: Rc::new(RefCell::new(None)),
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

    /// The shared handle a test sets the MML elapsed seconds through.
    pub fn mml_handle(&self) -> MmlHandle {
        Rc::clone(&self.mml_position)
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

    fn play_mml_synced(
        &mut self,
        voices: &[String],
        start_secs: f64,
        total_secs: f64,
        looped: bool,
    ) {
        *self.mml_position.borrow_mut() = if total_secs > 0.0 {
            if looped {
                Some(start_secs % total_secs)
            } else {
                (start_secs < total_secs).then_some(start_secs)
            }
        } else {
            looped.then_some(0.0)
        };
        self.calls.borrow_mut().push(Call::MmlSynced {
            voices: voices.to_vec(),
            start_secs,
            total_secs,
            looped,
        });
    }

    fn play_mml_raw(&mut self, voices: &[String], total_secs: Option<f64>, looped: bool) {
        *self.mml_position.borrow_mut() = Some(0.0);
        self.calls.borrow_mut().push(Call::MmlRaw {
            voices: voices.to_vec(),
            total_secs,
            looped,
        });
    }

    fn mml_active(&self) -> bool {
        self.mml_position.borrow().is_some()
    }

    fn mml_elapsed(&self) -> Option<f64> {
        *self.mml_position.borrow()
    }

    fn audition_sfx_note(&mut self, pitch: u8, tone: u32) {
        self.calls
            .borrow_mut()
            .push(Call::SfxAudition { pitch, tone });
    }

    fn set_looped(&mut self, looped: bool) {
        self.calls.borrow_mut().push(Call::SetLooped(looped));
    }

    fn stop(&mut self) {
        *self.position.borrow_mut() = None;
        *self.mml_position.borrow_mut() = None;
        self.calls.borrow_mut().push(Call::Stop);
    }

    fn stop_preview(&mut self) {
        self.calls.borrow_mut().push(Call::StopPreview);
    }

    fn position(&self) -> Option<StepPosition> {
        *self.position.borrow()
    }
}

/// What the scripted fake runner recorded, shared with the owning test.
#[derive(Debug, Default)]
pub struct FakeChatState {
    /// Every prompt passed to `start`, in order.
    pub prompts: Vec<String>,
    /// Every argv passed to `start`, in order.
    pub argvs: Vec<Vec<String>>,
    /// How often `stop` was called.
    pub stops: usize,
    /// When set, `start` fails with this message instead of running.
    pub fail_start: Option<String>,
    /// What `poll_availability` reports; tests set this to drive the
    /// tab's availability display.
    pub availability: crate::ui::chat::RunnerAvailability,
    sender: Option<Sender<ChatEvent>>,
}

impl FakeChatState {
    /// Queue one mapped event for the UI loop to drain. A no-op before a
    /// run starts or after `stop` (the channel is gone, as with a killed
    /// child), so tests emit only while their run is live.
    pub fn emit(&self, event: ChatEvent) {
        if let Some(sender) = &self.sender {
            sender
                .send(event)
                .expect("fake chat receiver dropped while its sender lives");
        }
    }
}

/// A handle a test keeps to drive and inspect its [`FakeChatRunner`].
pub type FakeChatHandle = Rc<RefCell<FakeChatState>>;

/// A scripted chat runner: records prompts/argv, fails on demand, and
/// streams whatever events the test emits through a real channel.
pub struct FakeChatRunner {
    state: FakeChatHandle,
    receiver: Option<Receiver<ChatEvent>>,
}

impl FakeChatRunner {
    /// A fake with its shared handle, boxed into the app by the test.
    pub fn new() -> (Self, FakeChatHandle) {
        let state = FakeChatHandle::default();
        (
            Self {
                state: Rc::clone(&state),
                receiver: None,
            },
            state,
        )
    }
}

impl ChatRunner for FakeChatRunner {
    fn start(&mut self, request: &ChatRequest) -> Result<(), String> {
        let mut state = self.state.borrow_mut();
        if let Some(message) = &state.fail_start {
            return Err(message.clone());
        }
        state.prompts.push(request.prompt.clone());
        state.argvs.push(request.argv.clone());
        let (tx, rx) = channel();
        state.sender = Some(tx);
        drop(state);
        self.receiver = Some(rx);
        Ok(())
    }

    fn stop(&mut self) {
        self.state.borrow_mut().stops += 1;
        self.state.borrow_mut().sender = None;
        // A killed child's undrained events die with it.
        self.receiver = None;
    }

    fn poll_events(&mut self) -> Vec<ChatEvent> {
        let Some(receiver) = &mut self.receiver else {
            return Vec::new();
        };
        let mut events = Vec::new();
        loop {
            match receiver.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        events
    }

    fn poll_availability(&mut self) -> crate::ui::chat::RunnerAvailability {
        self.state.borrow().availability.clone()
    }
}

/// Reset the test-only full-song compile counter.
pub fn reset_full_song_compiles() {
    crate::tracker::compile::reset_full_song_compiles();
}

/// Read the test-only full-song compile counter.
pub fn full_song_compiles() -> usize {
    crate::tracker::compile::full_song_compiles()
}

/// Send one bracketed-paste payload into the app.
pub fn paste(app: &mut App, text: &str) {
    app.handle_paste(text);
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
