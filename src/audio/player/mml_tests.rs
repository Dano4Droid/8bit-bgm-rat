//! MML transport and SFX audition tests on the generic player.

use super::{Player, Sink};
use crate::audio::CHANNELS;
use crate::tracker::compiled::CompiledChannel;

#[derive(Default)]
struct MmlSink {
    mml_plays: Vec<(usize, String, f32, bool)>,
    positions: [Option<f32>; CHANNELS],
    stops: Vec<usize>,
    preview_plays: Vec<String>,
    preview_stops: usize,
    fail_channel: Option<usize>,
    fail_preview: bool,
}

impl Sink for MmlSink {
    type Sound = usize;

    fn sound(&mut self) -> usize {
        unreachable!("MML transport creates no Sound from this sink")
    }

    fn set(&mut self, _sound: &mut usize, _channel: &CompiledChannel) -> Result<(), String> {
        unreachable!("MML transport sets no compiled channel")
    }

    fn play(
        &mut self,
        _channel: usize,
        _sound: usize,
        _start_secs: f32,
        _looped: bool,
    ) -> Result<(), String> {
        unreachable!("MML transport uses play_mml")
    }

    fn play_mml(
        &mut self,
        channel: usize,
        code: &str,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String> {
        if self.fail_channel == Some(channel) {
            return Err("mml play failed".into());
        }
        self.mml_plays
            .push((channel, code.to_owned(), start_secs, looped));
        self.positions[channel] = Some(start_secs);
        Ok(())
    }

    fn stop(&mut self, channel: usize) {
        self.stops.push(channel);
        self.positions[channel] = None;
    }

    fn play_preview(&mut self, _sound: usize) -> Result<(), String> {
        unreachable!("MML audition uses play_mml_preview")
    }

    fn play_mml_preview(&mut self, code: &str) -> Result<(), String> {
        if self.fail_preview {
            return Err("mml preview failed".into());
        }
        self.preview_plays.push(code.to_owned());
        Ok(())
    }

    fn stop_preview(&mut self) {
        self.preview_stops += 1;
    }

    fn position(&self) -> Option<f32> {
        self.positions[0]
    }

    fn mml_position(&self, channel: usize) -> Option<f32> {
        self.positions[channel]
    }
}

fn make_player() -> Player<MmlSink> {
    Player::new(MmlSink::default())
}

fn voices() -> Vec<String> {
    vec!["T120 C16 D16".into(), "T120 E16 F16".into()]
}

#[test]
fn synced_mml_is_packed_from_channel_zero_with_start_total_loop_and_elapsed() {
    let mut player = make_player();
    player.play_mml_synced(&voices(), 0.5, 4.0, true);

    assert_eq!(player.sink.mml_plays.len(), 2);
    assert_eq!(player.sink.mml_plays[0].0, 0);
    assert_eq!(player.sink.mml_plays[1].0, 1);
    assert_eq!(player.sink.mml_plays[0].1, "T120 C16 D16");
    assert_eq!(player.sink.mml_plays[1].1, "T120 E16 F16");
    assert_eq!(player.sink.mml_plays[0].2, 0.5);
    assert!(player.sink.mml_plays.iter().all(|play| play.3), "looped");
    // Unused transport channels were stopped before starting.
    assert_eq!(player.sink.stops, vec![0, 1, 2, 3]);
    assert!(player.mml_active());
    assert_eq!(player.mml_elapsed(), Some(0.5));

    // The elapsed value includes the seek and wraps to 0 after the loop.
    player.sink.positions = [Some(3.5), Some(3.5), None, None];
    assert_eq!(player.mml_elapsed(), Some(3.5));
    player.sink.positions = [Some(0.0), Some(0.0), None, None];
    assert_eq!(player.mml_elapsed(), Some(0.0));

    player.sink.positions = [None; CHANNELS];
    assert!(!player.mml_active());
}

#[test]
fn synced_loop_toggle_replays_from_elapsed_and_never_resurrects_a_finished_pass() {
    let mut player = make_player();
    player.play_mml_synced(&voices(), 0.5, 4.0, true);
    player.sink.positions = [Some(1.5), Some(1.5), None, None];
    let before = player.sink.mml_plays.len();

    player.set_looped(false);
    assert_eq!(player.sink.mml_plays.len(), before + 2);
    let replay = &player.sink.mml_plays[before..];
    assert!(
        replay
            .iter()
            .all(|(channel, code, start, looped)| *channel < 2
                && code.starts_with("T120")
                && *start == 1.5
                && !*looped)
    );

    // Repeating the same flag changes nothing.
    let count = player.sink.mml_plays.len();
    player.set_looped(false);
    assert_eq!(player.sink.mml_plays.len(), count);

    // Turning loop back on before the pass end replays looped from here.
    player.sink.positions = [Some(2.0), Some(2.0), None, None];
    player.set_looped(true);
    assert_eq!(player.sink.mml_plays.len(), count + 2);
    assert!(player.sink.mml_plays[count..].iter().all(|play| play.3));

    // A finished one-shot ignores loop-on.
    let mut finished = make_player();
    finished.play_mml_synced(&voices(), 0.0, 4.0, false);
    finished.sink.positions = [None; CHANNELS];
    let count = finished.sink.mml_plays.len();
    finished.set_looped(true);
    assert_eq!(finished.sink.mml_plays.len(), count);
    assert!(!finished.mml_active());
}

#[test]
fn raw_mml_plays_from_zero_and_stays_active_while_any_channel_runs() {
    let mut player = make_player();
    player.play_mml_raw(&voices(), Some(3.0), false);
    assert!(
        player
            .sink
            .mml_plays
            .iter()
            .all(|play| play.2 == 0.0 && !play.3)
    );

    // Channel 0 ended but channel 1 still runs: active with the channel's elapsed.
    player.sink.positions = [None, Some(1.25), None, None];
    assert!(player.mml_active());
    assert_eq!(player.mml_elapsed(), Some(1.25));

    player.sink.positions = [None; CHANNELS];
    assert!(!player.mml_active());
}

#[test]
fn raw_loop_toggle_restarts_active_voices_from_zero_and_ignores_ended_playback() {
    let mut player = make_player();
    player.play_mml_raw(&voices(), Some(3.0), false);
    player.sink.positions = [Some(1.0), Some(1.0), None, None];
    let before = player.sink.mml_plays.len();

    player.set_looped(true);
    assert_eq!(player.sink.mml_plays.len(), before + 2);
    assert!(
        player.sink.mml_plays[before..]
            .iter()
            .all(|(_, _, start, looped)| *start == 0.0 && *looped)
    );
    assert_eq!(player.sink.positions[0], Some(0.0));

    // A finished raw one-shot is not restarted by a loop toggle.
    player.sink.positions = [None; CHANNELS];
    let count = player.sink.mml_plays.len();
    player.set_looped(false);
    assert_eq!(player.sink.mml_plays.len(), count);
}

#[test]
fn mml_failure_surfaces_stops_everything_and_never_panics() {
    let sink = MmlSink {
        fail_channel: Some(1),
        ..MmlSink::default()
    };
    let mut player = Player::new(sink);
    player.play_mml_synced(&voices(), 0.0, 4.0, false);
    assert_eq!(player.failure(), Some("mml play failed"));
    assert!(!player.mml_active());
    assert_eq!(player.sink.stops, vec![0, 1, 2, 3, 0, 1, 2, 3]);
    assert_eq!(player.sink.preview_stops, 1);
}

#[test]
fn sfx_audition_uses_the_reserved_channel_and_tone_bank_mml() {
    let mut player = make_player();
    player.audition_sfx_note(60, 3);
    assert_eq!(player.sink.preview_plays.len(), 1);
    let code = &player.sink.preview_plays[0];
    assert!(code.contains("@3"), "{code}");
    assert!(code.contains("V100") && code.contains("Q80"), "{code}");
    assert!(code.contains("O4 C"), "{code}");
    assert!(
        player.sink.mml_plays.is_empty(),
        "no transport channel used"
    );

    player.audition_sfx_note(132, 0);
    let code = &player.sink.preview_plays[1];
    assert!(code.contains("O9 B#"), "{code}");

    // An audition error disables only further auditions, leaving the transport alone.
    let mut broken = make_player();
    broken.sink.fail_preview = true;
    broken.play_mml_raw(&voices(), None, false);
    broken.audition_sfx_note(60, 0);
    assert!(
        broken.mml_active(),
        "transport untouched by audition failure"
    );
    assert_eq!(broken.failure(), None);
    assert_eq!(broken.sink.preview_stops, 1);
    broken.sink.fail_preview = false;
    broken.audition_sfx_note(60, 0);
    assert_eq!(broken.sink.preview_plays.len(), 0);
}
