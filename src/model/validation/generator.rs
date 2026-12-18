//! Generator-field range and reference checks shared by the song block and
//! `origin.params` snapshots.

use super::super::layout::Layout;
use super::super::library::Library;
use super::super::song::{BARS_MAX, BARS_MIN, GeneratorParams, SongGenerator};
use super::super::step::Meter;
use super::{
    ValidationError, check_layout, check_meter, check_references, check_speed,
    check_step_denominator,
};

/// The whole-song bar count rule shared by song validation and operations.
pub(crate) fn check_bars(context: &str, bars: u16) -> Result<(), ValidationError> {
    if (BARS_MIN..=BARS_MAX).contains(&bars) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "bars",
            value: i64::from(bars),
            allowed: "1..=256",
        })
    }
}

/// The range-checked generator fields, shared by the song block and `origin.params`.
pub(crate) struct GeneratorRanges<'a> {
    pub context: &'a str,
    pub speed: u16,
    pub meter: Meter,
    pub step: u8,
    pub bass_quantize: u8,
    pub bass_final_bar: u16,
    pub drums_final_bar: u16,
    pub melo_lowest_note: u8,
    pub melo_density: u8,
    pub transpose: i8,
    pub layout: Layout,
}

impl<'a> GeneratorRanges<'a> {
    /// The range fields of a song's generator block.
    pub(crate) fn from_generator(context: &'a str, generator: &SongGenerator) -> Self {
        Self {
            context,
            speed: generator.speed,
            meter: generator.meter,
            step: generator.step,
            bass_quantize: generator.bass_quantize,
            bass_final_bar: generator.bass_final_bar,
            drums_final_bar: generator.drums_final_bar,
            melo_lowest_note: generator.melo_lowest_note,
            melo_density: generator.melo_density,
            transpose: generator.transpose,
            layout: generator.layout,
        }
    }

    /// The range fields of a pattern's `origin.params` snapshot.
    pub(crate) fn from_params(context: &'a str, params: &GeneratorParams) -> Self {
        Self {
            context,
            speed: params.speed,
            meter: params.meter,
            step: params.step,
            bass_quantize: params.bass_quantize,
            bass_final_bar: params.bass_final_bar,
            drums_final_bar: params.drums_final_bar,
            melo_lowest_note: params.melo_lowest_note,
            melo_density: params.melo_density,
            transpose: params.transpose,
            layout: params.layout,
        }
    }
}

/// Shared range checks for the generator block and an `origin.params` snapshot.
pub(crate) fn check_generator_ranges(ranges: GeneratorRanges<'_>) -> Result<(), ValidationError> {
    let GeneratorRanges {
        context,
        speed,
        meter,
        step,
        bass_quantize,
        bass_final_bar,
        drums_final_bar,
        melo_lowest_note,
        melo_density,
        transpose,
        layout,
    } = ranges;
    check_speed(context, speed)?;
    check_meter(context, meter)?;
    check_step_denominator(context, step)?;
    check_bass_quantize(context, bass_quantize)?;
    check_final_bar(context, "bass_final_bar", bass_final_bar)?;
    check_final_bar(context, "drums_final_bar", drums_final_bar)?;
    check_lowest_note(context, melo_lowest_note)?;
    check_density(context, melo_density)?;
    check_transpose(context, transpose)?;
    check_layout(context, layout)
}

pub(crate) fn check_transpose(context: &str, transpose: i8) -> Result<(), ValidationError> {
    if (-5..=6).contains(&transpose) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "transpose",
            value: i64::from(transpose),
            allowed: "-5..=6",
        })
    }
}

pub(crate) fn check_bass_quantize(context: &str, bass_quantize: u8) -> Result<(), ValidationError> {
    check_choice(
        context,
        "bass_quantize",
        i64::from(bass_quantize),
        "12, 13, 14, 15",
        &[12, 13, 14, 15],
    )
}

fn check_final_bar(context: &str, field: &'static str, value: u16) -> Result<(), ValidationError> {
    if value <= BARS_MAX {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field,
            value: i64::from(value),
            allowed: "0..=256",
        })
    }
}

pub(crate) fn check_lowest_note(
    context: &str,
    melo_lowest_note: u8,
) -> Result<(), ValidationError> {
    if (28..=33).contains(&melo_lowest_note) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "melo_lowest_note",
            value: i64::from(melo_lowest_note),
            allowed: "28..=33",
        })
    }
}

pub(crate) fn check_density(context: &str, melo_density: u8) -> Result<(), ValidationError> {
    check_choice(
        context,
        "melo_density",
        i64::from(melo_density),
        "0, 2, 4",
        &[0, 2, 4],
    )
}

fn check_choice(
    context: &str,
    field: &'static str,
    value: i64,
    allowed: &'static str,
    choices: &[i64],
) -> Result<(), ValidationError> {
    if choices.contains(&value) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field,
            value,
            allowed,
        })
    }
}

/// The id fields shared by the generator block and an `origin.params` snapshot.
pub(crate) struct GeneratorRefs {
    pub preset: Option<u32>,
    pub chord: u32,
    pub bass: u32,
    pub drums: u32,
    pub melo_tone: u32,
    pub sub_tone: u32,
}

impl GeneratorRefs {
    /// The id fields of a song's generator block.
    pub(crate) fn from_generator(generator: &SongGenerator) -> Self {
        Self {
            preset: generator.preset,
            chord: generator.chord,
            bass: generator.bass,
            drums: generator.drums,
            melo_tone: generator.melo_tone,
            sub_tone: generator.sub_tone,
        }
    }

    /// The id fields of a pattern's `origin.params` snapshot.
    pub(crate) fn from_params(params: &GeneratorParams) -> Self {
        Self {
            preset: params.preset,
            chord: params.chord,
            bass: params.bass,
            drums: params.drums,
            melo_tone: params.melo_tone,
            sub_tone: params.sub_tone,
        }
    }
}

/// The library references one-bar regeneration validates before generation:
/// bass, drums, melody tone and sub tone. Preset and chord are not consulted
/// by one-bar regeneration.
pub(crate) fn check_regeneration_references(
    context: &str,
    library: &Library,
    params: &GeneratorParams,
) -> Result<(), ValidationError> {
    check_references(
        context,
        [
            ("bass", params.bass, library.bass(params.bass).is_some()),
            ("drums", params.drums, library.drums(params.drums).is_some()),
            (
                "melo_tone",
                params.melo_tone,
                library.tone(params.melo_tone).is_some(),
            ),
            (
                "sub_tone",
                params.sub_tone,
                library.tone(params.sub_tone).is_some(),
            ),
        ],
    )
}

/// Reference checks shared by the generator block and an `origin.params` snapshot.
pub(crate) fn check_generator_references(
    context: &str,
    library: &Library,
    refs: GeneratorRefs,
) -> Result<(), ValidationError> {
    let GeneratorRefs {
        preset,
        chord,
        bass,
        drums,
        melo_tone,
        sub_tone,
    } = refs;
    if let Some(preset) = preset {
        check_references(
            context,
            [(
                "preset",
                preset,
                library.presets.iter().any(|p| p.id == preset),
            )],
        )?;
    }
    check_references(
        context,
        [
            ("chord", chord, library.chord(chord).is_some()),
            ("bass", bass, library.bass(bass).is_some()),
            ("drums", drums, library.drums(drums).is_some()),
            ("melo_tone", melo_tone, library.tone(melo_tone).is_some()),
            ("sub_tone", sub_tone, library.tone(sub_tone).is_some()),
        ],
    )
}
