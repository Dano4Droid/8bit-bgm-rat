//! Reference guards: deletion checks the open song only, and template application
//! validates the song's references against the template's library.

use crate::model::library::Library;
use crate::model::song::{GeneratorParams, Song};
use crate::model::step::Lane;

use super::rows::Page;

/// Every reference the guards name for one library item.
pub(super) fn blockers(song: Option<&Song>, page: Page, id: u32) -> Vec<String> {
    let Some(song) = song else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let library = &song.libraries;
    match page {
        Page::Rhythms => {}
        Page::Presets => {
            if song.generator.preset == Some(id) {
                found.push("generator.preset".to_owned());
            }
            for pattern in &song.patterns {
                if pattern
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origin.params.preset == Some(id))
                {
                    found.push(format!("pattern {} origin.params.preset", pattern.id));
                }
            }
        }
        Page::Chords => {
            if song.generator.chord == id {
                found.push("generator.chord".to_owned());
            }
            for pattern in &song.patterns {
                if pattern
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origin.params.chord == id)
                {
                    found.push(format!("pattern {} origin.params.chord", pattern.id));
                }
            }
            for preset in &library.presets {
                if preset.chord == id {
                    found.push(format!("preset {} chord", preset.id));
                }
            }
        }
        Page::Bass => {
            if song.generator.bass == id {
                found.push("generator.bass".to_owned());
            }
            for pattern in &song.patterns {
                if pattern
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origin.params.bass == id)
                {
                    found.push(format!("pattern {} origin.params.bass", pattern.id));
                }
            }
            for preset in &library.presets {
                if preset.bass == id {
                    found.push(format!("preset {} bass", preset.id));
                }
            }
        }
        Page::Drums => {
            if song.generator.drums == id {
                found.push("generator.drums".to_owned());
            }
            for pattern in &song.patterns {
                if pattern
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origin.params.drums == id)
                {
                    found.push(format!("pattern {} origin.params.drums", pattern.id));
                }
            }
            for preset in &library.presets {
                if preset.drums == id {
                    found.push(format!("preset {} drums", preset.id));
                }
            }
        }
        Page::Tones => {
            if song.generator.melo_tone == id {
                found.push("generator.melo_tone".to_owned());
            }
            if song.generator.sub_tone == id {
                found.push("generator.sub_tone".to_owned());
            }
            for pattern in &song.patterns {
                for (step, value) in pattern.steps.iter().enumerate() {
                    for lane in Lane::ALL {
                        if value.lane(lane).tone == Some(id) {
                            found.push(format!(
                                "pattern {} step {step} {} tone",
                                pattern.id,
                                lane.name()
                            ));
                        }
                    }
                }
                if let Some(origin) = &pattern.origin {
                    if origin.params.melo_tone == id {
                        found.push(format!("pattern {} origin.params.melo_tone", pattern.id));
                    }
                    if origin.params.sub_tone == id {
                        found.push(format!("pattern {} origin.params.sub_tone", pattern.id));
                    }
                }
            }
            for preset in &library.presets {
                if preset.melo_tone == id {
                    found.push(format!("preset {} melo_tone", preset.id));
                }
                if preset.sub_tone == id {
                    found.push(format!("preset {} sub_tone", preset.id));
                }
            }
        }
        Page::Instruments => {
            let Some(instrument) = library.instrument(id) else {
                return found;
            };
            found = instrument_key_refs(Some(song), instrument.key);
        }
    }
    found
}

/// Every open-song place that addresses an instrument by `key`.
pub(super) fn instrument_key_refs(song: Option<&Song>, key: u8) -> Vec<String> {
    let Some(song) = song else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for pattern in &song.libraries.drums {
        if pattern.keys().any(|candidate| candidate == key) {
            found.push(format!("drum pattern {}", pattern.id));
        }
    }
    for pattern in &song.patterns {
        for (step, value) in pattern.steps.iter().enumerate() {
            if value
                .drums
                .note
                .drum_key()
                .is_some_and(|drum| drum.get() == key)
            {
                found.push(format!("pattern {} step {step} drums", pattern.id));
            }
        }
    }
    found
}

/// Validate the open song against a template's library before replacing it.
pub(crate) fn apply_compatible(song: &Song, template: &Library) -> Result<(), String> {
    let mut missing: Vec<String> = Vec::new();
    check_generator(
        &mut missing,
        template,
        &GeneratorParams::from(&song.generator),
    );
    for pattern in &song.patterns {
        for value in &pattern.steps {
            for lane in Lane::ALL {
                if let Some(tone) = value.lane(lane).tone {
                    check_tone(&mut missing, template, tone);
                }
            }
            if let Some(key) = value.drums.note.drum_key() {
                check_key(&mut missing, template, key.get());
            }
        }
        if let Some(origin) = &pattern.origin {
            check_generator(&mut missing, template, &origin.params);
        }
    }
    for preset in &template.presets {
        if template.chord(preset.chord).is_none() {
            push_unique(
                &mut missing,
                format!("preset {} chord id {}", preset.id, preset.chord),
            );
        }
        if template.bass(preset.bass).is_none() {
            push_unique(
                &mut missing,
                format!("preset {} bass id {}", preset.id, preset.bass),
            );
        }
        if template.drums(preset.drums).is_none() {
            push_unique(
                &mut missing,
                format!("preset {} drums id {}", preset.id, preset.drums),
            );
        }
        for tone in [preset.melo_tone, preset.sub_tone] {
            if template.tone(tone).is_none() {
                push_unique(&mut missing, format!("preset {} tone id {tone}", preset.id));
            }
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("the template lacks {}", missing.join(", ")))
    }
}

fn push_unique(missing: &mut Vec<String>, message: String) {
    if !missing.contains(&message) {
        missing.push(message);
    }
}

fn check_tone(missing: &mut Vec<String>, template: &Library, id: u32) {
    if template.tone(id).is_none() {
        push_unique(missing, format!("tone id {id}"));
    }
}

fn check_key(missing: &mut Vec<String>, template: &Library, key: u8) {
    if template.instrument_by_key(key).is_none() {
        push_unique(missing, format!("drum key {key:X}"));
    }
}

fn check_generator(missing: &mut Vec<String>, template: &Library, params: &GeneratorParams) {
    if let Some(preset) = params.preset
        && template.preset(preset).is_none()
    {
        push_unique(missing, format!("preset id {preset}"));
    }
    if template.chord(params.chord).is_none() {
        push_unique(missing, format!("chord id {}", params.chord));
    }
    if template.bass(params.bass).is_none() {
        push_unique(missing, format!("bass id {}", params.bass));
    }
    if template.drums(params.drums).is_none() {
        push_unique(missing, format!("drums id {}", params.drums));
    }
    for tone in [params.melo_tone, params.sub_tone] {
        check_tone(missing, template, tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;

    #[test]
    fn a_builtin_template_applies_to_a_builtin_song() {
        let library = builtin_library().unwrap();
        let song = Song {
            format: crate::model::song::SONG_FORMAT.into(),
            version: crate::model::song::FORMAT_VERSION,
            libraries: library.clone(),
            metadata: Default::default(),
            generator: crate::model::song::SongGenerator {
                preset: Some(0),
                seed: 1,
                bars: 8,
                share_identical: true,
                speed: 216,
                meter: crate::model::step::Meter::COMMON,
                step: 16,
                chord: 0,
                bass: 4,
                bass_quantize: 14,
                bass_final_bar: 8,
                drums: 4,
                drums_final_bar: 4,
                melo_tone: 11,
                sub_tone: 11,
                melo_lowest_note: 28,
                melo_density: 2,
                melo_use16: true,
                transpose: 0,
                layout: crate::model::layout::Layout::SUB_DRUMS,
            },
            patterns: Vec::new(),
            arrangement: Vec::new(),
            playback: Default::default(),
        };
        apply_compatible(&song, &library).unwrap();
        let mut broken = library;
        broken.tones.retain(|tone| tone.id != 11);
        let error = apply_compatible(&song, &broken).unwrap_err();
        assert!(error.contains("tone id 11"), "{error}");
    }
}
