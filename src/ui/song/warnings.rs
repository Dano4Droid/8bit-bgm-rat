//! The read-only Warnings popup on the Song page, opened with `w`.
//!
//! Two sections: `Analysis` lists the live shared-analysis warnings for the
//! current song (pattern warnings plus the loop seam) and `Latest
//! generation` lists the retained generation-result warnings (`none` when a
//! warning-bearing generation recorded an empty list). Both empty shows only
//! `No warnings`. It reports, never fixes: opening it pushes no undo
//! snapshot and sets no dirty flag, and `Esc` or `w` closes it with editing
//! unblocked.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use super::super::app::App;
use super::super::operations::song_analysis;
use super::super::widgets::centered;

/// Open the popup on the Song page.
pub(super) fn open(app: &mut App) {
    app.warnings_open = true;
}

/// Handle a key while the popup is open; `true` when it consumed the key.
pub(super) fn key(app: &mut App, key: KeyEvent) -> bool {
    if matches!(
        key.code,
        KeyCode::Esc | KeyCode::Char('w') | KeyCode::Char('W')
    ) {
        app.warnings_open = false;
        return true;
    }
    // Read-only: every other key is swallowed while it is open.
    true
}

/// Draw the popup centered over the content area.
pub(super) fn draw(app: &App, frame: &mut Frame, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let title = "Warnings";
    let mut lines = popup_lines(app);
    lines.push(String::new());
    lines.push("Esc / w close".to_owned());
    let dim = Style::default().add_modifier(Modifier::DIM);
    let widest = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(title.chars().count());
    let width = (widest as u16).saturating_add(4).max(12).min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let dialog = centered(area, width, height);
    frame.render_widget(Clear, dialog);
    let paragraph: Vec<Line> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let style = if index == lines.len() - 1 {
                dim
            } else {
                Style::default()
            };
            Line::styled(line.clone(), style)
        })
        .collect();
    frame.render_widget(
        Paragraph::new(paragraph).block(Block::bordered().title(title)),
        dialog,
    );
}

/// The popup body: both sections, or only `No warnings` when both are empty.
fn popup_lines(app: &App) -> Vec<String> {
    let analysis = song_analysis::live_analysis(app.song.as_ref());
    let pattern_warnings: Vec<String> = analysis
        .as_ref()
        .map(|analysis| {
            analysis
                .patterns
                .iter()
                .flat_map(|pattern| pattern.warnings.iter())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let seam = analysis
        .as_ref()
        .and_then(|analysis| analysis.loop_seam.as_ref().map(song_analysis::seam_line));
    let analysis_entries = !pattern_warnings.is_empty() || seam.is_some();
    // A recorded generation section is a section even when its list is
    // empty: that empty list renders as `none` so a clean generation stays
    // distinguishable from never having generated.
    let generation_entries = app.latest_generation_warnings.is_some();
    let generation = app.latest_generation_warnings.as_ref();

    let mut lines = Vec::new();
    if !analysis_entries && !generation_entries {
        lines.push("No warnings".to_owned());
        return lines;
    }
    if analysis_entries {
        lines.push("Analysis".to_owned());
        lines.extend(pattern_warnings);
        if let Some(seam) = seam {
            lines.push(seam);
        }
        lines.push(String::new());
    }
    if generation.is_some() {
        lines.push("Latest generation".to_owned());
        match generation {
            Some(warnings) if warnings.is_empty() => lines.push("none".to_owned()),
            Some(warnings) => lines.extend(warnings.iter().cloned()),
            None => {}
        }
    }
    lines
}
