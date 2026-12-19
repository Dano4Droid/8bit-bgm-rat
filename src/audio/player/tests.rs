use super::*;
use crate::model::layout::Layout;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::Song;
use crate::model::step::LaneStep;
use crate::tracker::compile::compile;

const SONG: &str = include_str!("../../../tests/fixtures/compile_song.json");

fn song() -> Song {
    serde_json::from_str(SONG).expect("fixture song parses")
}

fn library() -> Library {
    song().libraries
}

#[derive(Default)]
#[allow(clippy::type_complexity)]
struct RecordingSink {
    sets: Vec<(usize, CompiledChannel)>,
    plays: Vec<(usize, f32, bool)>,
    played_sounds: Vec<usize>,
    stops: Vec<usize>,
    preview_plays: Vec<usize>,
    mml_preview_plays: Vec<String>,
    preview_stops: usize,
    position: Option<f32>,
    mml_positions: [Option<f32>; CHANNELS],
    mml_plays: Vec<(usize, String, f32, bool)>,
    next_sound: usize,
    fail_set: bool,
    fail_play: bool,
    fail_preview_play: bool,
    fail_mml_channel: Option<usize>,
    fail_mml_preview: bool,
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
        sound: usize,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String> {
        if self.fail_play {
            return Err("play failed".into());
        }
        self.plays.push((channel, start_secs, looped));
        self.played_sounds.push(sound);
        Ok(())
    }

    fn play_mml(
        &mut self,
        channel: usize,
        code: &str,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String> {
        if self.fail_mml_channel == Some(channel) {
            return Err("mml play failed".into());
        }
        self.mml_plays
            .push((channel, code.to_owned(), start_secs, looped));
        self.mml_positions[channel] = Some(start_secs);
        Ok(())
    }

    fn stop(&mut self, channel: usize) {
        self.stops.push(channel);
        self.mml_positions[channel] = None;
    }

    fn play_preview(&mut self, sound: usize) -> Result<(), String> {
        if self.fail_preview_play {
            return Err("preview play failed".into());
        }
        self.preview_plays.push(sound);
        Ok(())
    }

    fn play_mml_preview(&mut self, code: &str) -> Result<(), String> {
        if self.fail_mml_preview {
            return Err("mml preview failed".into());
        }
        self.mml_preview_plays.push(code.to_owned());
        Ok(())
    }

    fn stop_preview(&mut self) {
        self.preview_stops += 1;
    }

    fn position(&self) -> Option<f32> {
        self.position
    }

    fn mml_position(&self, channel: usize) -> Option<f32> {
        self.mml_positions[channel]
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
fn turning_loop_off_replays_the_transport_from_the_current_position() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.play_slots(&compiled, 0, 1, true);
    player.sink.position = Some(0.25);

    player.set_looped(false);

    // The same four transport sounds replay from the current position, now
    // one-shot; the audition channel is untouched.
    assert_eq!(player.sink.played_sounds, vec![0, 1, 2, 3, 0, 1, 2, 3]);
    assert_eq!(player.sink.plays.len(), 2 * CHANNELS);
    assert!(
        player
            .sink
            .plays
            .iter()
            .skip(CHANNELS)
            .all(|(_, start, looped)| *start == 0.25 && !*looped)
    );
    assert_eq!(player.sink.preview_stops, 0);
    assert!(player.position().is_some());

    // Repeating the same flag replays nothing.
    player.set_looped(false);
    assert_eq!(player.sink.plays.len(), 2 * CHANNELS);

    // Turning loop back on replays the slice looped again from here.
    player.set_looped(true);
    assert_eq!(player.sink.plays.len(), 3 * CHANNELS);
    assert!(
        player
            .sink
            .plays
            .iter()
            .skip(2 * CHANNELS)
            .all(|(_, start, looped)| *start == 0.25 && *looped)
    );
}

#[test]
fn turning_loop_when_nothing_is_playing_replays_nothing() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.set_looped(false);
    assert!(player.sink.plays.is_empty());

    player.play_slots(&compiled, 0, 1, true);
    // The backend reports no position (the slice already ended): no replay.
    player.set_looped(false);
    assert_eq!(player.sink.plays.len(), CHANNELS);

    player.sink.position = Some(0.25);
    player.stop();
    player.set_looped(false);
    assert_eq!(player.sink.plays.len(), CHANNELS);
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
fn note_preview_sets_the_source_one_note_state_on_the_audition_channel() {
    let mut player = player();
    player.preview_note(36, 0, &library());

    assert_eq!(player.sink.sets.len(), 1);
    let (_, preview) = &player.sink.sets[0];
    assert_eq!(preview.notes.matches("c3").count(), 480);
    assert_eq!(preview.notes.matches('r').count(), 480);
    assert_eq!(preview.notes.len(), 480 * 2 + 480);
    assert_eq!(preview.tone, "T");
    assert_eq!(preview.volume.chars().next(), Some('7'));
    assert_eq!(preview.volume.chars().nth(500), Some('0'));
    assert_eq!(preview.effect, "n");
    // The audition plays through the dedicated preview path: no transport play.
    assert!(player.sink.plays.is_empty());
    assert_eq!(player.sink.preview_plays, vec![0]);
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
    assert!(player.sink.plays.is_empty());
    assert_eq!(player.sink.preview_plays.len(), 1);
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
    assert_eq!(player.sink.preview_stops, 0);
    player.stop_preview();
    assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
    assert_eq!(player.sink.preview_stops, 1);
}

#[test]
fn stop_preview_stops_the_audition_channel_even_while_the_transport_plays() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.play_slots(&compiled, 0, 1, true);
    player.sink.position = Some(0.0);
    assert!(player.position().is_some());

    player.stop_preview();
    assert_eq!(player.sink.preview_stops, 1);
    assert!(player.sink.stops.is_empty());
    assert!(
        player.position().is_some(),
        "playhead untouched by audition stop"
    );
}

#[test]
fn a_transport_toggle_never_cuts_a_sounding_audition() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.preview_note(36, 0, &library());
    assert_eq!(player.sink.preview_plays.len(), 1);

    player.play_slots(&compiled, 0, 1, true);
    assert_eq!(player.sink.preview_stops, 0);
    player.stop();
    assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
    assert_eq!(player.sink.preview_stops, 0);
}

#[test]
fn an_audition_set_failure_disables_auditions_without_touching_the_transport() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.play_slots(&compiled, 0, 1, true);
    player.sink.position = Some(0.0);
    assert!(player.position().is_some());

    player.sink.fail_set = true;
    player.preview_note(36, 0, &library());
    assert_eq!(player.failure(), None);
    assert_eq!(player.sink.preview_stops, 1);
    assert!(player.sink.stops.is_empty());
    assert!(player.sink.preview_plays.is_empty());
    assert!(
        player.position().is_some(),
        "playhead untouched by audition failure"
    );

    // Further auditions stay disabled for the session, even once set works again.
    player.sink.fail_set = false;
    let sets = player.sink.sets.len();
    player.preview_note(36, 0, &library());
    assert_eq!(player.sink.sets.len(), sets);
    assert!(player.sink.preview_plays.is_empty());
}

#[test]
fn an_audition_play_failure_disables_auditions_without_touching_the_transport() {
    let compiled = compile(&song()).expect("fixture compiles");
    let mut player = player();
    player.play_slots(&compiled, 0, 1, true);
    player.sink.position = Some(0.0);
    assert!(player.position().is_some());

    player.sink.fail_preview_play = true;
    player.preview_instrument(48, 0, 7, &library());
    assert_eq!(player.failure(), None);
    assert_eq!(player.sink.preview_stops, 1);
    assert!(player.sink.stops.is_empty());
    assert!(player.sink.preview_plays.is_empty());
    assert!(
        player.position().is_some(),
        "playhead untouched by audition failure"
    );

    player.sink.fail_preview_play = false;
    player.preview_note(36, 0, &library());
    assert!(player.sink.preview_plays.is_empty());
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
    assert_eq!(player.sink.preview_stops, 1);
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
    assert_eq!(player.sink.preview_stops, 1);
    assert_eq!(player.position(), None);
}
