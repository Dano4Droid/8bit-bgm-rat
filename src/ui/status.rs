//! The status line and its transient tail message.
//!
//! The tail clears on the next edit or after two seconds; refusals are ordinary messages
//! so they are never swallowed.

use std::time::{Duration, Instant};

use super::App;
use crate::audio::AudioState;
use crate::ui::operations::song_duration;

/// How long a transient message stays visible.
pub const MESSAGE_TTL: Duration = Duration::from_secs(2);

/// The status line's transient tail.
#[derive(Debug, Clone, Default)]
pub struct StatusLine {
    message: Option<(String, Instant)>,
}

impl StatusLine {
    /// Show `message` from `now`.
    pub fn set_at(&mut self, message: impl Into<String>, now: Instant) {
        self.message = Some((message.into(), now));
    }

    /// Drop the message; called on the next edit.
    pub fn clear(&mut self) {
        self.message = None;
    }

    /// The message visible at `now`, expiring after [`MESSAGE_TTL`].
    pub fn visible(&self, now: Instant) -> Option<&str> {
        self.message.as_ref().and_then(|(message, at)| {
            (now.duration_since(*at) < MESSAGE_TTL).then_some(message.as_str())
        })
    }

    /// Expire an old message; the event loop calls this every tick.
    pub fn tick(&mut self, now: Instant) {
        if self.visible(now).is_none() {
            self.message = None;
        }
    }
}

/// The full status line text for `app`.
pub fn line(app: &mut App) -> String {
    let mut parts = String::new();
    parts.push_str("8bit BGM rat");
    parts.push_str("  ");
    match app.filename() {
        Some(name) => {
            parts.push_str(name);
            parts.push_str(".bgmrat");
        }
        None => parts.push_str("untitled"),
    }
    if app.is_dirty() {
        parts.push('*');
    }
    let (bpm, slot, step) = app.transport_summary();
    parts.push_str(&format!("  BPM {bpm}  slot {slot}  step {step}"));
    if let Some(duration) = song_duration::measure_transport(app) {
        parts.push_str(&format!("  {}", song_duration::format_transport(&duration)));
    }
    parts.push_str("  ");
    let audio_state = app.audio_state();
    parts.push_str(&audio_text(&audio_state));
    if let Some(message) = app.status_message() {
        parts.push_str("  | ");
        parts.push_str(message);
    }
    parts
}

fn audio_text(state: &AudioState) -> String {
    match state {
        AudioState::Ready => "audio ready".to_owned(),
        AudioState::Unavailable => "audio unavailable".to_owned(),
        AudioState::Failed(message) => format!("audio error: {message}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::step::Meter;
    use crate::ui::operations::song_duration::SongDurationFacts;

    fn facts(estimated_seconds: f64) -> SongDurationFacts {
        SongDurationFacts {
            bpm: 120,
            speed: 240,
            meter: Meter { num: 4, den: 4 },
            step: 16,
            seconds_per_bar: 2.0,
            play_start: 0,
            play_end: 0,
            play_range_bars: 1,
            estimated_seconds,
            looping: true,
            has_timing_overrides: false,
        }
    }

    #[test]
    fn whole_seconds_format_without_fraction() {
        assert_eq!(song_duration::format_transport(&facts(20.0)), "~0:20");
        assert_eq!(song_duration::format_transport(&facts(0.0)), "~0:00");
    }

    #[test]
    fn fractional_seconds_round_to_the_nearest_whole_second_with_halves_up() {
        assert_eq!(
            song_duration::format_transport(&facts(19.5)),
            "~0:20",
            "exact half rounds up"
        );
        assert_eq!(
            song_duration::format_transport(&facts(19.49)),
            "~0:19",
            "below the half rounds down"
        );
        assert_eq!(
            song_duration::format_transport(&facts(1.25)),
            "~0:01",
            "quarter rounds down"
        );
        assert_eq!(
            song_duration::format_transport(&facts(1.75)),
            "~0:02",
            "three quarters rounds up"
        );
    }

    #[test]
    fn seconds_carry_and_minutes_exceed_fifty_nine_without_an_hour_field() {
        assert_eq!(song_duration::format_transport(&facts(65.0)), "~1:05");
        assert_eq!(
            song_duration::format_transport(&facts(3600.0)),
            "~60:00",
            "total minutes, no hour field"
        );
        assert_eq!(song_duration::format_transport(&facts(3661.25)), "~61:01");
    }

    #[test]
    fn transient_messages_expire_after_two_seconds() {
        let mut status = StatusLine::default();
        let start = Instant::now();
        status.set_at("Saved", start);
        assert_eq!(status.visible(start), Some("Saved"));
        assert_eq!(
            status.visible(start + Duration::from_millis(1999)),
            Some("Saved")
        );
        assert_eq!(status.visible(start + MESSAGE_TTL), None);
        status.tick(start + MESSAGE_TTL);
        assert_eq!(status.visible(start + MESSAGE_TTL), None);
    }

    #[test]
    fn an_edit_clears_the_tail() {
        let mut status = StatusLine::default();
        status.set_at("Copied", Instant::now());
        status.clear();
        assert_eq!(status.visible(Instant::now()), None);
    }
}
