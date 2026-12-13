//! The playback engine behind the real backend, generic over a channel sink.
//!
//! `Sink` is the seam that owns pyxel's `RcSound`/`RcChannel` pair in production and a
//! recording fake in tests. Playback slices the compiled song once, sets one fresh sound
//! per channel, and only then starts all four channels, so a failure creates no
//! playback. Any `set`/`play` error disables playback and audition without panicking.

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;
use crate::tracker::compiled::CompiledChannel;
use crate::tracker::preview_channel;

use super::CHANNELS;
use super::StepPosition;
use super::position::{Playhead, TICKS_PER_SECOND};

/// The four channels' sound and transport operations.
pub(super) trait Sink {
    type Sound;

    fn sound(&mut self) -> Self::Sound;
    fn set(&mut self, sound: &mut Self::Sound, channel: &CompiledChannel) -> Result<(), String>;
    fn play(
        &mut self,
        channel: usize,
        sound: Self::Sound,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String>;
    fn stop(&mut self, channel: usize);
    /// Elapsed seconds of channel 0's current sound, including any start seek.
    fn position(&self) -> Option<f32>;
}

/// Playback and audition over a `Sink`.
pub(super) struct Player<S: Sink> {
    sink: S,
    playhead: Option<Playhead>,
    failure: Option<String>,
}

impl<S: Sink> Player<S> {
    pub(super) fn new(sink: S) -> Self {
        Self {
            sink,
            playhead: None,
            failure: None,
        }
    }

    pub(super) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Play a slot range: the seam passes no slice offset and no seek.
    pub(super) fn play_slots(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        looped: bool,
    ) {
        self.play(compiled, start_slot, end_slot, 0, 0, looped);
    }

    /// Play `start_slot..=end_slot` from `slice_start_tick`, seeking `seek_tick` into it.
    pub(super) fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    ) {
        if self.failure.is_some() {
            return;
        }
        let channels = compiled.slice(start_slot, end_slot, slice_start_tick);
        let mut sounds = Vec::with_capacity(CHANNELS);
        for channel in &channels {
            let mut sound = self.sink.sound();
            if let Err(message) = self.sink.set(&mut sound, channel) {
                self.fail(message);
                return;
            }
            sounds.push(sound);
        }
        let start_secs = (seek_tick as f64 / TICKS_PER_SECOND) as f32;
        for (channel, sound) in sounds.into_iter().enumerate() {
            if let Err(message) = self.sink.play(channel, sound, start_secs, looped) {
                self.fail(message);
                return;
            }
        }
        self.playhead = Some(Playhead::new(
            compiled,
            start_slot,
            end_slot,
            slice_start_tick,
            looped,
        ));
    }

    pub(super) fn stop(&mut self) {
        self.playhead = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
    }

    pub(super) fn stop_preview(&mut self) {
        self.sink.stop(0);
    }

    pub(super) fn position(&self) -> Option<StepPosition> {
        let playhead = self.playhead.as_ref()?;
        playhead.locate(f64::from(self.sink.position()?))
    }

    pub(super) fn preview_note(&mut self, note: u8, tone: ToneId, library: &Library) {
        self.preview(note, tone, None, library);
    }

    pub(super) fn preview_instrument(
        &mut self,
        note: u8,
        instrument: InstrumentId,
        tone: ToneId,
        library: &Library,
    ) {
        self.preview(note, tone, Some(instrument), library);
    }

    fn preview(
        &mut self,
        note: u8,
        tone: ToneId,
        instrument: Option<InstrumentId>,
        library: &Library,
    ) {
        if self.failure.is_some() {
            return;
        }
        let instrument = match instrument {
            Some(id) => match library.instrument(id) {
                Some(instrument) => Some(instrument),
                None => return,
            },
            None => None,
        };
        let Ok(channel) = preview_channel(library, tone, note, instrument) else {
            return;
        };
        let mut sound = self.sink.sound();
        if let Err(message) = self.sink.set(&mut sound, &channel) {
            self.fail(message);
            return;
        }
        if let Err(message) = self.sink.play(0, sound, 0.0, false) {
            self.fail(message);
        }
    }

    /// Enter the error state: show the message, stop every channel, allow no new audio.
    fn fail(&mut self, message: String) {
        self.failure = Some(message);
        self.playhead = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::layout::Layout;
    use crate::model::note::{DrumKey, LaneNote};
    use crate::model::song::Song;
    use crate::model::step::LaneStep;
    use crate::tracker::compile::compile;

    const SONG: &str = include_str!("../../tests/fixtures/compile_song.json");

    fn song() -> Song {
        serde_json::from_str(SONG).expect("fixture song parses")
    }

    fn library() -> Library {
        song().libraries
    }

    #[derive(Default)]
    struct RecordingSink {
        sets: Vec<(usize, CompiledChannel)>,
        plays: Vec<(usize, f32, bool)>,
        stops: Vec<usize>,
        position: Option<f32>,
        next_sound: usize,
        fail_set: bool,
        fail_play: bool,
    }

    impl Sink for RecordingSink {
        type Sound = usize;

        fn sound(&mut self) -> usize {
            let sound = self.next_sound;
            self.next_sound += 1;
            sound
        }

        fn set(&mut self, sound: &mut usize, channel: &CompiledChannel) -> Result<(), String> {
            if self.fail_set {
                return Err("set failed".into());
            }
            self.sets.push((*sound, channel.clone()));
            Ok(())
        }

        fn play(
            &mut self,
            channel: usize,
            _sound: usize,
            start_secs: f32,
            looped: bool,
        ) -> Result<(), String> {
            if self.fail_play {
                return Err("play failed".into());
            }
            self.plays.push((channel, start_secs, looped));
            Ok(())
        }

        fn stop(&mut self, channel: usize) {
            self.stops.push(channel);
        }

        fn position(&self) -> Option<f32> {
            self.position
        }
    }

    fn player() -> Player<RecordingSink> {
        Player::new(RecordingSink::default())
    }

    #[test]
    fn slot_range_play_starts_at_the_slot_and_passes_no_seek() {
        let compiled = compile(&song()).expect("fixture compiles");
        let mut player = player();
        player.play_slots(&compiled, 0, 1, true);

        assert_eq!(player.sink.sets.len(), CHANNELS);
        let expected = compiled.slice(0, 1, 0);
        for (index, (sound, channel)) in player.sink.sets.iter().enumerate() {
            assert_eq!(*sound, index);
            assert_eq!(channel, &expected[index]);
        }
        assert_eq!(player.sink.plays.len(), CHANNELS);
        assert!(
            player
                .sink
                .plays
                .iter()
                .all(|(_, start, looped)| *start == 0.0 && *looped)
        );
    }

    #[test]
    fn tracker_play_slices_from_the_looped_row_and_seeks_to_the_cursor() {
        let compiled = compile(&song()).expect("fixture compiles");
        let start_tick = compiled.step_tick_offsets[5];
        let cursor_tick = compiled.step_tick_offsets[10];
        let seek_tick = cursor_tick - start_tick;

        let mut player = player();
        player.play(&compiled, 0, 0, start_tick, seek_tick, true);

        let expected = compiled.slice(0, 0, start_tick);
        for (index, (_, channel)) in player.sink.sets.iter().enumerate() {
            assert_eq!(channel, &expected[index]);
        }
        let seek_secs = seek_tick as f32 / TICKS_PER_SECOND as f32;
        assert!(
            player
                .sink
                .plays
                .iter()
                .all(|(_, start, looped)| *start == seek_secs && *looped)
        );

        // The backend's elapsed time already includes the seek; adding it again would
        // report step 15 instead of step 10.
        player.sink.position = Some(seek_secs);
        assert_eq!(player.position(), Some(StepPosition { slot: 0, step: 10 }));
    }

    #[test]
    fn the_loop_restarts_the_playhead_at_the_slice_start() {
        let compiled = compile(&song()).expect("fixture compiles");
        let start_tick = compiled.step_tick_offsets[5];
        let end_tick = compiled.slot_tick_offsets[1];
        let mut player = player();
        player.play(&compiled, 0, 0, start_tick, 0, true);

        player.sink.position = Some(0.0);
        assert_eq!(player.position(), Some(StepPosition { slot: 0, step: 5 }));

        // One full pass plus part of the next: pyxel resets elapsed at the boundary, so
        // the playhead wraps back to the slice start and then advances from there.
        let length_ticks = (end_tick - start_tick) as f32;
        player.sink.position = Some(mid_tick(length_ticks));
        assert_eq!(player.position(), Some(StepPosition { slot: 0, step: 5 }));

        let into_second_pass = (compiled.step_tick_offsets[8] - start_tick) as f32;
        player.sink.position = Some(mid_tick(length_ticks + into_second_pass));
        assert_eq!(player.position(), Some(StepPosition { slot: 0, step: 8 }));
    }

    /// Seconds for a point half a tick past `ticks`, so f32->f64 conversion cannot land
    /// just below a tick boundary.
    fn mid_tick(ticks: f32) -> f32 {
        (ticks + 0.5) / TICKS_PER_SECOND as f32
    }

    fn remapped_layout_song() -> Song {
        let mut song = song();
        song.patterns[0].layout = Some(Layout::DRUMS);
        song.patterns[0].steps[0].drums = LaneStep {
            note: LaneNote::DrumKey(DrumKey::new(1).unwrap()),
            tone: Some(7),
            volume: Some(3),
            gate: Some(14),
        };
        song.patterns[1].layout = Some(Layout::SUB);
        song.patterns[1].steps[0].sub = LaneStep::pitch(36);
        song
    }

    #[test]
    fn a_disabled_lane_is_silent_and_a_remap_does_not_inherit_lane_state() {
        let compiled = compile(&remapped_layout_song()).expect("fixture compiles");
        let mut player = player();
        player.play_slots(&compiled, 1, 1, false);

        // Slot 1 activates sub instead of drums, so channel 2 carries the reset sub
        // state (tone 0 triangle, volume 7) and none of the drum lane's noise sweep.
        let remapped = &player.sink.sets[2].1;
        assert_eq!(remapped.tone.chars().next(), Some('T'));
        assert_eq!(remapped.volume.chars().next(), Some('7'));
        assert!(
            !remapped.notes.starts_with("c3c2"),
            "the disabled drum lane leaked into channel 2: {}",
            remapped.notes
        );

        // Slot 0 still plays the drum lane on channel 2 with its own tone and volume.
        let mut drums = Player::new(RecordingSink::default());
        drums.play_slots(&compiled, 0, 0, false);
        let active = &drums.sink.sets[2].1;
        assert_eq!(active.tone.chars().next(), Some('N'));
        assert_eq!(active.volume.chars().next(), Some('3'));
        assert!(active.notes.starts_with("c3c2"));
    }

    #[test]
    fn note_preview_sets_the_source_one_note_state_on_channel_zero() {
        let mut player = player();
        player.preview_note(36, 0, &library());

        assert_eq!(player.sink.sets.len(), 1);
        let (channel, preview) = &player.sink.sets[0];
        assert_eq!(*channel, 0);
        assert_eq!(preview.notes.matches("c3").count(), 480);
        assert_eq!(preview.notes.matches('r').count(), 480);
        assert_eq!(preview.notes.len(), 480 * 2 + 480);
        assert_eq!(preview.tone, "T");
        assert_eq!(preview.volume.chars().next(), Some('7'));
        assert_eq!(preview.volume.chars().nth(500), Some('0'));
        assert_eq!(preview.effect, "n");
        assert_eq!(player.sink.plays, vec![(0, 0.0, false)]);
    }

    #[test]
    fn instrument_preview_overrides_the_note_and_supplies_wave_and_sweep() {
        let mut player = player();
        player.preview_instrument(48, 0, 7, &library());

        let (_, preview) = &player.sink.sets[0];
        assert!(preview.notes.starts_with("c3c2"));
        assert_eq!(preview.tone, "N");
        // Tone 7 supplies the vibrato (the instrument supplies the noise wave).
        assert!(preview.effect.contains('v'), "{}", preview.effect);
        assert_eq!(player.sink.plays, vec![(0, 0.0, false)]);
    }

    #[test]
    fn audition_with_a_missing_tone_or_instrument_is_a_silent_no_op() {
        let mut player = player();
        player.preview_note(36, 99, &library());
        player.preview_instrument(36, 99, 0, &library());
        assert!(player.sink.sets.is_empty());
        assert!(player.sink.plays.is_empty());
    }

    #[test]
    fn stop_stops_all_four_channels() {
        let mut player = player();
        player.stop();
        assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
        player.stop_preview();
        assert_eq!(player.sink.stops, vec![0, 1, 2, 3, 0]);
    }

    #[test]
    fn a_set_failure_disables_playback_and_audition_without_panicking() {
        let compiled = compile(&song()).expect("fixture compiles");
        let sink = RecordingSink {
            fail_set: true,
            ..RecordingSink::default()
        };
        let mut player = Player::new(sink);
        player.play_slots(&compiled, 0, 1, true);

        assert_eq!(player.failure(), Some("set failed"));
        assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
        assert!(player.sink.plays.is_empty());
        assert_eq!(player.position(), None);

        let recorded = player.sink.sets.len();
        player.preview_note(36, 0, &library());
        assert_eq!(player.sink.sets.len(), recorded);
        assert!(player.sink.plays.is_empty());
    }

    #[test]
    fn a_play_failure_stops_every_channel_and_keeps_the_error() {
        let compiled = compile(&song()).expect("fixture compiles");
        let sink = RecordingSink {
            fail_play: true,
            ..RecordingSink::default()
        };
        let mut player = Player::new(sink);
        player.play_slots(&compiled, 0, 1, true);

        assert_eq!(player.failure(), Some("play failed"));
        assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
        assert_eq!(player.position(), None);
    }
}
