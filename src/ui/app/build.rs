//! Piano-strip construction and mouse registration for [`super::App`].

use ratatui::layout::Rect;

use super::super::mouse::MouseAction;
use super::super::shell::ShellLayout;
use super::super::strip::{self, StripInput, StripLayout};
use super::App;
use crate::model::step::Lane;

impl App {
    pub(super) fn build_strip(&mut self, shell: ShellLayout) -> StripLayout {
        let song_name = match self.song.as_ref() {
            Some(song) if !song.metadata.title.is_empty() => song.metadata.title.as_str(),
            _ => self.filename.as_deref().unwrap_or(""),
        };
        let melody_low = self
            .song
            .as_ref()
            .map(|song| song.generator.melo_lowest_note);
        let preset_low = if self.song.is_none() {
            self.builtin
                .presets
                .first()
                .map(|preset| preset.melo_lowest_note)
        } else {
            None
        };
        let instruments: &[crate::model::instrument::Instrument] = match &self.song {
            Some(song) => song.libraries.instruments.as_slice(),
            None => self.builtin.instruments.as_slice(),
        };
        let cursor = self.cursor_note();
        let sfx_octave = self.sfx.is_some().then_some(self.sfx_ui.entry_octave);
        let input = StripInput {
            area: shell.area,
            input_octave: if sfx_octave.is_some() {
                self.sfx_ui.entry_octave.clamp(0, 4) as u8
            } else {
                self.input_octave
            },
            song_name,
            melody_low,
            preset_low,
            instruments,
            step: self.step_view.as_ref(),
            cursor,
            sfx_octave,
        };
        strip::layout(input, &mut self.markers)
    }

    /// The tracker cursor's pitched note for the strip echo, if it sits on one.
    pub(super) fn cursor_note(&self) -> Option<(Lane, Option<u8>)> {
        let tracker = self.tracker.as_ref()?;
        let song = self.song.as_ref()?;
        let pattern = song.pattern(tracker.pattern_id)?;
        let lane = tracker.cursor_lane()?;
        let step = pattern.steps.get(tracker.cursor_step)?;
        let note = step.lane(lane).note.pitch();
        Some((lane, note))
    }

    pub(super) fn register_strip_mouse(&mut self, strip_layout: &StripLayout, shell: ShellLayout) {
        // One entry per cell, resolved by the same pure hit-test seam 4 pins; the bar row
        // only answers through its arrows.
        let mut key_actions: Option<(u16, [Option<MouseAction>; strip::STRIP_WIDTH as usize])> =
            None;
        let mut bar_actions: Option<(u16, [Option<MouseAction>; strip::STRIP_WIDTH as usize])> =
            None;
        for row in [shell.bar_row, shell.sharp_row, shell.white_row]
            .into_iter()
            .flatten()
        {
            let key_row = shell.bar_row.is_none_or(|bar| bar.y != row.y);
            let cache = if key_row {
                &mut key_actions
            } else {
                &mut bar_actions
            };
            if !matches!(cache, Some((cached_x, _)) if *cached_x == row.x) {
                *cache = Some((row.x, row_actions(strip_layout, row.x, key_row)));
            }
            let Some((_, actions)) = cache.as_ref() else {
                continue;
            };
            for (cell, action) in actions.iter().enumerate() {
                if let Some(action) = action {
                    self.mouse
                        .push(Rect::new(row.x + cell as u16, row.y, 1, 1), *action);
                }
            }
        }
    }
}

fn row_actions(
    strip_layout: &StripLayout,
    x: u16,
    key_row: bool,
) -> [Option<MouseAction>; strip::STRIP_WIDTH as usize] {
    let mut actions = [None; strip::STRIP_WIDTH as usize];
    for (cell, action) in actions.iter_mut().enumerate() {
        *action = match strip_layout.hit(x + cell as u16, key_row) {
            strip::StripHit::Note(note) => Some(MouseAction::StripKey(note)),
            strip::StripHit::OctaveDown => Some(MouseAction::OctaveDown),
            strip::StripHit::OctaveUp => Some(MouseAction::OctaveUp),
            strip::StripHit::None => None,
        };
    }
    actions
}
