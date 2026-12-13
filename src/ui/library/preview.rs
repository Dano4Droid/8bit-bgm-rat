//! Seam 21: the Library Drum/Bass/Rhythm pattern previews.
//!
//! Each preview compiles a temporary one-slot, one-bar pattern through the same
//! transport as the tracker. It never mutates the song, never marks it dirty and pushes
//! no undo snapshot.

use crate::generator::{Timing, generate_pattern};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::note::DrumKey;
use crate::model::rhythm::RhythmCell;
use crate::model::song::GeneratorParams;
use crate::model::song::{PATTERN_STEPS, Pattern, Playback};
use crate::model::step::{LaneStep, Step};
use crate::tracker::compile::compile;

use super::super::app::App;
use super::super::playback::PlaybackKind;
use super::LibraryState;
use super::rows::Page;

/// The running preview's identity and temporary pattern.
#[derive(Debug, Clone)]
pub struct PreviewState {
    pub page: Page,
    pub item: usize,
    pub row: usize,
    pub pattern: Pattern,
}

impl PreviewState {
    fn matches(&self, page: Page, item: usize, row: usize) -> bool {
        self.page == page && self.item == item && self.row == row
    }
}

/// Toggle the preview for the focused row.
pub(super) fn toggle(app: &mut App, state: &mut LibraryState) {
    let page = state.page;
    if app.playing == PlaybackKind::Preview
        && app
            .preview
            .as_ref()
            .is_some_and(|preview| preview.matches(page, state.item, state.row))
    {
        stop(app);
        return;
    }
    stop(app);
    let built = match page {
        Page::Drums => drums_preview(app, state),
        Page::Bass => bass_preview(app, state),
        Page::Rhythms => rhythm_preview(app, state),
        _ => return,
    };
    let pattern = match built {
        Ok(preview) => preview,
        Err(message) => {
            state.error = Some(message);
            return;
        }
    };
    match start(app, page, state, pattern) {
        Ok(()) => state.error = None,
        Err(message) => {
            state.error = Some(message);
            stop(app);
        }
    }
}

/// Stop a running preview, leaving a song arrangement alone.
pub(crate) fn stop(app: &mut App) {
    if app.playing == PlaybackKind::Preview {
        app.audio.stop();
        app.playing = PlaybackKind::Stopped;
        app.step_view = None;
    }
    app.preview = None;
}

/// Recompile the running preview after a cell write, so the next loop plays the edit.
pub(super) fn reload(app: &mut App, state: &LibraryState) {
    let page = state.page;
    if app.playing != PlaybackKind::Preview
        || !app
            .preview
            .as_ref()
            .is_some_and(|preview| preview.matches(page, state.item, state.row))
    {
        return;
    }
    let built = match page {
        Page::Drums => drums_preview(app, state),
        Page::Bass => bass_preview(app, state),
        Page::Rhythms => rhythm_preview(app, state),
        _ => return,
    };
    if let Ok(pattern) = built {
        let _ = start(app, page, state, pattern);
    }
}

/// The preview playhead step for the focused row, if that row is being previewed.
pub(super) fn playhead(app: &App, page: Page, item: usize, row: usize) -> Option<usize> {
    if app.playing != PlaybackKind::Preview {
        return None;
    }
    let preview = app.preview.as_ref()?;
    if !preview.matches(page, item, row) {
        return None;
    }
    app.step_view.as_ref().map(|view| view.step)
}

fn drums_preview(app: &App, state: &LibraryState) -> Result<Pattern, String> {
    let song = app.song.as_ref().ok_or("open a song to preview")?;
    let pattern = song
        .libraries
        .drums
        .get(state.item)
        .ok_or("no drum pattern selected")?;
    let row = if state.row == 2 {
        pattern.final_row
    } else {
        pattern.basic
    };
    let library = &song.libraries;
    let tone = if library.tone(15).is_some() {
        15
    } else {
        library
            .tones
            .first()
            .map(|tone| tone.id)
            .ok_or("the song library has no tones")?
    };
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    for (index, cell) in row.iter().enumerate() {
        steps[index].drums = match cell {
            Some(key) => DrumKey::new(*key)
                .map(LaneStep::drum)
                .ok_or_else(|| format!("drum key {key} is not one hex digit"))?,
            None => LaneStep::hold(),
        };
    }
    steps[0].drums.tone = Some(tone);
    steps[0].drums.volume = Some(5);
    steps[0].drums.gate = Some(15);
    Ok(Pattern {
        id: 0,
        name: "preview".to_owned(),
        chord_spans: Vec::new(),
        layout: Some(Layout::DRUMS),
        origin: None,
        steps,
    })
}

fn bass_preview(app: &App, state: &LibraryState) -> Result<Pattern, String> {
    let song = app.song.as_ref().ok_or("open a song to preview")?;
    let pattern = song
        .libraries
        .bass
        .get(state.item)
        .ok_or("no bass pattern selected")?;
    let row = if state.row == 2 {
        pattern.final_row
    } else {
        pattern.basic
    };
    let library = &song.libraries;
    let progression = library
        .chord(song.generator.chord)
        .ok_or_else(|| format!("chord progression {} is missing", song.generator.chord))?;
    let params = GeneratorParams::from(&song.generator);
    let tone = if library.tone(7).is_some() {
        7
    } else {
        library
            .tones
            .first()
            .map(|tone| tone.id)
            .ok_or("the song library has no tones")?
    };
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    for (index, cell) in row.iter().enumerate() {
        steps[index].bass = match cell {
            None => LaneStep::hold(),
            Some(0) => LaneStep {
                note: crate::model::note::LaneNote::Rest,
                ..LaneStep::hold()
            },
            Some(degree) => {
                let note =
                    crate::generator::preview_bass_note(progression, 0, *degree, &params, library)
                        .map_err(|error| error.to_string())?;
                match note {
                    Some(-1) | None => LaneStep::hold(),
                    Some(note) if note >= 0 => LaneStep::pitch(note as u8),
                    Some(_) => LaneStep::hold(),
                }
            }
        };
    }
    steps[0].bass.tone = Some(tone);
    steps[0].bass.volume = Some(7);
    steps[0].bass.gate = Some(song.generator.bass_quantize);
    Ok(Pattern {
        id: 0,
        name: "preview".to_owned(),
        chord_spans: Vec::new(),
        layout: Some(Layout::NONE),
        origin: None,
        steps,
    })
}

fn rhythm_preview(app: &App, state: &LibraryState) -> Result<Pattern, String> {
    let song = app.song.as_ref().ok_or("open a song to preview")?;
    let rhythm = song
        .libraries
        .rhythms
        .get(state.item)
        .ok_or("no rhythm selected")?;
    if rhythm.steps[0] == RhythmCell::Hold {
        return Err("the rhythm must start with an onset".to_owned());
    }
    if song.libraries.tones.is_empty() {
        return Err("the song library has no tones".to_owned());
    }
    let progression = song
        .libraries
        .chord(song.generator.chord)
        .ok_or_else(|| format!("chord progression {} is missing", song.generator.chord))?;
    let mut library: Library = song.libraries.clone();
    library.rhythms = vec![rhythm.clone()];
    let mut params = GeneratorParams::from(&song.generator);
    params.layout = Layout::NONE;
    let timing = Timing::from(&song.generator);
    let generated = generate_pattern(
        progression,
        0,
        &params,
        &library,
        Layout::NONE,
        song.generator.seed,
        timing,
        timing,
        "preview",
    )
    .map_err(|error| error.to_string())?;
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    for (index, step) in steps.iter_mut().enumerate() {
        step.melody = generated.steps[index].melody;
    }
    Ok(Pattern {
        id: 0,
        name: "preview".to_owned(),
        chord_spans: Vec::new(),
        layout: Some(Layout::NONE),
        origin: None,
        steps,
    })
}

fn start(app: &mut App, page: Page, state: &LibraryState, pattern: Pattern) -> Result<(), String> {
    if app.is_playing() {
        app.audio.stop();
        app.playing = PlaybackKind::Stopped;
    }
    let mut song = app.song.as_ref().ok_or("open a song to preview")?.clone();
    song.patterns = vec![pattern.clone()];
    song.arrangement = vec![pattern.id];
    song.playback = Playback {
        looping: true,
        play_start: 0,
        play_end: 0,
    };
    let compiled = compile(&song).map_err(|error| error.to_string())?;
    app.audio.play(&compiled, 0, 0, 0, 0, true);
    app.playing = PlaybackKind::Preview;
    app.step_view = None;
    app.preview = Some(PreviewState {
        page,
        item: state.item,
        row: state.row,
        pattern,
    });
    Ok(())
}
