//! Piano-strip construction and mouse registration for [`super::App`].

use ratatui::layout::Rect;

use super::super::mouse::MouseAction;
use super::super::shell::ShellLayout;
use super::super::strip::{self, StripInput, StripLayout};
use super::App;
use crate::model::step::Lane;

impl App {
    pub(super) fn build_strip(&mut self, shell: ShellLayout) -> StripLayout {
        let filename = self.filename.clone().unwrap_or_default();
        let song_name = match self.song.as_ref() {
            Some(song) if !song.metadata.title.is_empty() => song.metadata.title.clone(),
            _ => filename,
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
        let input = StripInput {
            area: shell.area,
            input_octave: self.input_octave,
            song_name: &song_name,
            melody_low,
            preset_low,
            instruments,
            step: self.step_view.as_ref(),
            cursor,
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
        let bar_y = shell.bar_row.map(|row| row.y);
        let sharp_y = shell.sharp_row.map(|row| row.y);
        let white_y = shell.white_row.map(|row| row.y);
        for y in [bar_y, sharp_y, white_y].into_iter().flatten() {
            self.mouse.push(
                Rect::new(shell.area.x, y, strip::ARROW_CELLS, 1),
                MouseAction::OctaveDown,
            );
            self.mouse.push(
                Rect::new(
                    shell.area.x + strip::STRIP_WIDTH - strip::ARROW_CELLS,
                    y,
                    strip::ARROW_CELLS,
                    1,
                ),
                MouseAction::OctaveUp,
            );
        }
        // Keys register after the arrows; sharps after whites so the topmost wins.
        for sharp in [false, true] {
            let row = if sharp { sharp_y } else { white_y };
            let Some(y) = row else {
                continue;
            };
            for key in strip_layout.keys.iter().filter(|key| key.sharp == sharp) {
                self.mouse.push(
                    Rect::new(key.x, y, key.width, 1),
                    MouseAction::StripKey(key.note),
                );
            }
        }
    }
}
