//! The Export tab: compile the open song and write `export/music.json`.
//!
//! A refused or failed export names the missing requirement and leaves any previous file
//! byte-identical, because the only write is the atomic replacement.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::App;
use super::format::draw_buttons;
use super::mouse::MouseAction;
use super::operations::{OperationRequest, execute};
use crate::model::song::Song;
use crate::tracker::compile::compile;

const BUTTON: &str = "Export music.json";

/// What the page shows about the open song.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub duration: Option<f64>,
    pub channels: usize,
    pub bars: usize,
    pub patterns: usize,
}

/// Compile the song for its arrangement summary, ignoring failures.
pub fn summary(song: Option<&Song>) -> Summary {
    let Some(song) = song else {
        return Summary {
            duration: None,
            channels: 0,
            bars: 0,
            patterns: 0,
        };
    };
    let compiled = compile(song).ok();
    Summary {
        duration: compiled.map(|compiled| compiled.total_ticks() as f64 / 120.0),
        channels: 4,
        bars: song.arrangement.len(),
        patterns: song.patterns.len(),
    }
}

/// Draw the Export page.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(6),
        Constraint::Length(1),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new("Export").style(Style::default().add_modifier(Modifier::BOLD)),
        chunks[0],
    );

    let summary = app.export_summary();
    let last = app.export_status.as_deref().unwrap_or("none yet");
    let duration = summary
        .duration
        .map_or_else(|| "-".to_owned(), format_duration);
    let lines = vec![
        Line::from("Output: export/music.json"),
        Line::from(format!("Duration: {duration}")),
        Line::from(format!("Channels: {}", summary.channels)),
        Line::from(format!("Bars: {}", summary.bars)),
        Line::from(format!("Patterns: {}", summary.patterns)),
        Line::from(format!("Last export: {last}")),
    ];
    frame.render_widget(Paragraph::new(lines), chunks[1]);

    let rects = draw_buttons(frame, chunks[2], &[BUTTON]);
    if let Some(rect) = rects.first() {
        app.mouse.push(*rect, MouseAction::Export);
    }
}

/// Handle an Export-page key; returns whether it was consumed.
pub fn key(app: &mut App, key: ratatui::crossterm::event::KeyEvent) -> bool {
    use ratatui::crossterm::event::KeyCode;
    if key.code == KeyCode::Enter {
        export(app);
        return true;
    }
    false
}

/// Compile and atomically write `export/music.json` through the export
/// operation, reporting through the status line and the page's last-export text.
pub fn export(app: &mut App) {
    match execute(app, OperationRequest::ExportSong) {
        Ok(_) => {
            app.export_status = Some("Exported".to_owned());
            app.set_status("Exported");
        }
        Err(error) => {
            let message = error.message();
            app.export_status = Some(message.clone());
            app.set_status(message);
        }
    }
}

fn format_duration(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor() as u64;
    let rest = seconds - minutes as f64 * 60.0;
    format!("{minutes}:{rest:04.1}")
}
