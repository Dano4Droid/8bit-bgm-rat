//! Song and template validation: header, generator fields, patterns, arrangement and
//! transport ranges.

use std::collections::HashSet;

use super::super::chord::ChordSpan;
use super::super::ids::PatternId;
use super::super::song::{BARS_MAX, BARS_MIN, PATTERN_STEPS, SONG_FORMAT, Song};
use super::super::template::{TEMPLATE_FORMAT, Template};
use super::{
    GeneratorRanges, GeneratorRefs, ValidationError, check_base, check_generator_ranges,
    check_generator_references, check_header, check_layout, check_step, validate_library,
};

/// Validate a template document: header, then the library bundle.
pub fn validate_template(template: &Template) -> Result<(), ValidationError> {
    check_header(&template.format, TEMPLATE_FORMAT, template.version)?;
    validate_library(&template.libraries)
}

/// Validate a whole song document. Pure: nothing is mutated or written.
pub fn validate_song(song: &Song) -> Result<(), ValidationError> {
    check_header(&song.format, SONG_FORMAT, song.version)?;
    validate_library(&song.libraries)?;
    check_generator(song)?;
    let ids = check_patterns(song)?;
    check_arrangement(song, &ids)?;
    check_playback(song)
}

fn check_generator(song: &Song) -> Result<(), ValidationError> {
    let generator = &song.generator;
    let context = "generator";
    if !(BARS_MIN..=BARS_MAX).contains(&generator.bars) {
        return Err(ValidationError::OutOfRange {
            context: context.into(),
            field: "bars",
            value: i64::from(generator.bars),
            allowed: "1..=256",
        });
    }
    check_generator_ranges(GeneratorRanges::from_generator(context, generator))?;
    check_generator_references(
        context,
        &song.libraries,
        GeneratorRefs::from_generator(generator),
    )
}

fn check_patterns(song: &Song) -> Result<HashSet<PatternId>, ValidationError> {
    let mut ids = HashSet::new();
    for pattern in &song.patterns {
        if !ids.insert(pattern.id) {
            return Err(ValidationError::DuplicatePatternId { id: pattern.id });
        }
    }
    for pattern in &song.patterns {
        let context = format!("pattern {}", pattern.id);
        if pattern.steps.len() != PATTERN_STEPS {
            return Err(ValidationError::WrongStepCount {
                context,
                field: "steps",
                expected: PATTERN_STEPS,
                found: pattern.steps.len(),
            });
        }
        if let Some(layout) = pattern.layout {
            check_layout(&context, layout)?;
        }
        check_chord_spans(&context, &pattern.chord_spans)?;
        if let Some(origin) = &pattern.origin {
            let origin_context = format!("{context} origin.params");
            check_generator_ranges(GeneratorRanges::from_params(
                &origin_context,
                &origin.params,
            ))?;
            check_generator_references(
                &origin_context,
                &song.libraries,
                GeneratorRefs::from_params(&origin.params),
            )?;
        }
        for (index, step) in pattern.steps.iter().enumerate() {
            check_step(&song.libraries, &format!("{context} step {index}"), step)?;
        }
    }
    Ok(ids)
}

fn check_chord_spans(context: &str, spans: &[ChordSpan]) -> Result<(), ValidationError> {
    let Some(first) = spans.first() else {
        return Ok(());
    };
    if first.loc != 0 {
        return Err(ValidationError::ChordSpansStart {
            context: context.into(),
        });
    }
    let mut previous: Option<u8> = None;
    for span in spans {
        if span.loc >= 16 {
            return Err(ValidationError::ChordSpanLoc {
                context: context.into(),
                loc: span.loc,
            });
        }
        if previous.is_some_and(|previous| span.loc <= previous) {
            return Err(ValidationError::ChordSpansSorted {
                context: context.into(),
            });
        }
        previous = Some(span.loc);
        if !span.notes.has_required_or_tone() {
            return Err(ValidationError::MaskWithoutRequiredTone {
                context: context.into(),
                field: "chord_spans.notes",
            });
        }
        check_base(context, "chord_spans.base", &span.notes, span.base)?;
    }
    Ok(())
}

fn check_arrangement(song: &Song, ids: &HashSet<PatternId>) -> Result<(), ValidationError> {
    for id in &song.arrangement {
        if !ids.contains(id) {
            return Err(ValidationError::MissingPatternReference {
                context: "arrangement".into(),
                id: *id,
            });
        }
    }
    Ok(())
}

fn check_playback(song: &Song) -> Result<(), ValidationError> {
    let playback = &song.playback;
    let length = song.arrangement.len();
    if length == 0 {
        if playback.play_start != 0 || playback.play_end != 0 {
            return Err(ValidationError::OutOfRange {
                context: "playback".into(),
                field: "play_start",
                value: playback.play_start as i64,
                allowed: "0 and 0 while the arrangement is empty",
            });
        }
        return Ok(());
    }
    if playback.play_start > playback.play_end {
        return Err(ValidationError::OutOfRange {
            context: "playback".into(),
            field: "play_start",
            value: playback.play_start as i64,
            allowed: "0 <= play_start <= play_end < arrangement length",
        });
    }
    if playback.play_end >= length {
        return Err(ValidationError::OutOfRange {
            context: "playback".into(),
            field: "play_end",
            value: playback.play_end as i64,
            allowed: "0 <= play_start <= play_end < arrangement length",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
