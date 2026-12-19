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

/// Separator between the fixed status fields and the transient tail message.
const MESSAGE_SEPARATOR: &str = "  | ";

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

/// Fit the full status line into `width` columns, keeping the transient
/// message after the ` | ` separator visible when one is present.
pub fn fit_line(line: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= width {
        return line.to_owned();
    }
    let Some(split) = line.rfind(MESSAGE_SEPARATOR) else {
        return chars.into_iter().take(width).collect();
    };
    let prefix: Vec<char> = line[..split].chars().collect();
    let message: Vec<char> = line[split + MESSAGE_SEPARATOR.len()..].chars().collect();
    if message.len() + 4 <= width {
        let take = width - 4 - message.len();
        let kept: String = prefix.iter().take(take).collect();
        let message: String = message.into_iter().collect();
        return format!("{kept}… | {message}");
    }
    if message.len() + 2 <= width {
        let message: String = message.into_iter().collect();
        return format!("… {message}");
    }
    message.into_iter().take(width).collect()
}

/// The full status line text for `app`.
pub fn line(app: &App) -> String {
    if let Some(sfx) = app.sfx.as_ref() {
        return sfx_line(app, sfx);
    }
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
        parts.push_str(&format!(
            "  {}",
            song_duration::format_transport(duration.estimated_seconds)
        ));
    }
    parts.push_str("  ");
    let audio_state = app.audio_state();
    parts.push_str(&audio_text(&audio_state));
    if let Some(message) = app.status_message() {
        parts.push_str(MESSAGE_SEPARATOR);
        parts.push_str(message);
    }
    parts
}

fn sfx_line(app: &App, sfx: &crate::sfx::SfxService) -> String {
    let mut parts = String::new();
    parts.push_str("8bit BGM rat  ");
    match sfx.filename() {
        Some(name) => parts.push_str(&format!("{name}.bgmrat-sfx")),
        None => parts.push_str("untitled"),
    }
    if sfx.is_dirty() {
        parts.push('*');
    }
    let count = sfx.voice_count();
    let selected = super::sfx::selected_voice(app);
    let state = if sfx.validate().is_ok() {
        "valid"
    } else {
        "invalid"
    };
    let synced = sfx.grid_synced();
    let playback_row = app.sfx_playback_row();
    let row = playback_row.unwrap_or(app.sfx_ui.grid_row);
    let playing = if app.sfx_playback_active() {
        "playing"
    } else {
        "stopped"
    };
    parts.push_str(&format!(
        "  SFX {}/{count} {state}  {playing}",
        selected + 1
    ));
    let bpm = sfx.status_tempo_label(selected, row);
    parts.push_str(&format!("  BPM {bpm}"));
    if synced {
        parts.push_str(&format!("  row {row}/{}", sfx.grid_timed_rows()));
    } else {
        parts.push_str("  stale");
    }
    parts.push_str("  ");
    parts.push_str(&audio_text(&app.audio_state()));
    if let Some(message) = app.status_message() {
        parts.push_str(MESSAGE_SEPARATOR);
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

    #[test]
    fn whole_seconds_format_without_fraction() {
        assert_eq!(song_duration::format_transport(20.0), "~0:20");
        assert_eq!(song_duration::format_transport(0.0), "~0:00");
    }

    #[test]
    fn fractional_seconds_round_to_the_nearest_whole_second_with_halves_up() {
        assert_eq!(
            song_duration::format_transport(19.5),
            "~0:20",
            "exact half rounds up"
        );
        assert_eq!(
            song_duration::format_transport(19.49),
            "~0:19",
            "below the half rounds down"
        );
        assert_eq!(
            song_duration::format_transport(1.25),
            "~0:01",
            "quarter rounds down"
        );
        assert_eq!(
            song_duration::format_transport(1.75),
            "~0:02",
            "three quarters rounds up"
        );
    }

    #[test]
    fn seconds_carry_and_minutes_exceed_fifty_nine_without_an_hour_field() {
        assert_eq!(song_duration::format_transport(65.0), "~1:05");
        assert_eq!(
            song_duration::format_transport(3600.0),
            "~60:00",
            "total minutes, no hour field"
        );
        assert_eq!(song_duration::format_transport(3661.25), "~61:01");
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

    #[test]
    fn fit_line_keeps_a_tail_message_visible_by_eliding_the_prefix() {
        let line = "8bit BGM rat  untitled*  SFX 1/1 valid  stopped  BPM 120  row 0/0  audio ready  | Close SFX to return to music";
        assert_eq!(fit_line(line, 200), line);
        let fitted = fit_line(line, 80);
        assert_eq!(fitted.chars().count(), 80, "{fitted}");
        assert!(
            fitted.ends_with(" | Close SFX to return to music"),
            "{fitted}"
        );
        assert!(fitted.starts_with("8bit BGM rat"), "{fitted}");
        assert!(fitted.contains('…'), "{fitted}");

        let exact = fit_line("short  | Saved", 14);
        assert_eq!(exact, "short  | Saved");
        assert_eq!(fit_line("short  | Saved", 12), "sho… | Saved");
        assert_eq!(fit_line("short  | Saved", 9), "… | Saved");
    }

    #[test]
    fn fit_line_shows_a_long_message_from_its_start() {
        let message = "voice 1: MML:12: Expected note but found 'z'";
        let line = format!("8bit BGM rat  untitled  | {message}");
        let fitted = fit_line(&line, 24);
        assert_eq!(fitted.chars().count(), 24);
        assert!(message.starts_with(&fitted), "{fitted}");
    }
}
