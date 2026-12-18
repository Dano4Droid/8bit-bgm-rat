//! Shared generation input preparation for regeneration operations: merge
//! partial overrides over the source pattern's baseline settings and rows,
//! resolve freeze selectors against the source effective layout, and run the
//! one-bar override/freeze engine.

use crate::generator::{
    FreezeSet, FreezeToken, RegenerationInput, Timing, next_seed, regenerate_bar, resolve_freeze,
};
use crate::model::ids::PatternId;
use crate::model::library::Library;
use crate::model::song::{GeneratorParams, Pattern, RowChoice};
use crate::model::validation::{
    ValidationError, check_bass_quantize, check_density, check_layout, check_lowest_note,
};

use super::super::app::App;
use super::support::{open_song, pattern, validation_failed};
use super::types::{OperationError, RegenOverrides};

const BASIC_ROWS: (RowChoice, RowChoice) = (RowChoice::Basic, RowChoice::Basic);

/// One prepared regeneration candidate, pure until the caller commits it.
pub(crate) struct RegenerationCandidate {
    pub pattern: Pattern,
    pub seed: u64,
}

/// Build the regenerated pattern for `pattern_id` without mutating the app.
///
/// Overrides layer over the pattern's origin params/rows, or the current
/// generator values and `basic`/`basic` rows when it has no origin. Freeze
/// selectors resolve against the source pattern's effective layout before any
/// layout override applies. Merged params and override references validate
/// before generation, so a failure leaves the app untouched.
#[allow(clippy::too_many_arguments)]
pub(crate) fn regenerate_candidate(
    app: &App,
    pattern_id: PatternId,
    keep_seed: bool,
    explicit_seed: Option<u64>,
    overrides: Option<RegenOverrides>,
    freeze_tokens: &[FreezeToken],
) -> Result<RegenerationCandidate, OperationError> {
    let song = open_song(app)?;
    let source = pattern(song, pattern_id)?.clone();
    validate_overrides(overrides.as_ref(), &song.libraries)?;

    let (params_context, base_params, base_rows) = match &source.origin {
        Some(origin) => (
            "origin.params",
            origin.params.clone(),
            (origin.bass_row, origin.drums_row),
        ),
        None => (
            "generator",
            GeneratorParams::from(&song.generator),
            BASIC_ROWS,
        ),
    };
    let mut params = base_params;
    let mut rows = base_rows;
    let layout_override = overrides.as_ref().and_then(|value| value.layout);
    if let Some(value) = overrides {
        if let Some(bass) = value.bass {
            params.bass = bass;
        }
        if let Some(drums) = value.drums {
            params.drums = drums;
        }
        if let Some(bass_quantize) = value.bass_quantize {
            params.bass_quantize = bass_quantize;
        }
        if let Some(melo_tone) = value.melo_tone {
            params.melo_tone = melo_tone;
        }
        if let Some(sub_tone) = value.sub_tone {
            params.sub_tone = sub_tone;
        }
        if let Some(melo_lowest_note) = value.melo_lowest_note {
            params.melo_lowest_note = melo_lowest_note;
        }
        if let Some(melo_density) = value.melo_density {
            params.melo_density = melo_density;
        }
        if let Some(melo_use16) = value.melo_use16 {
            params.melo_use16 = melo_use16;
        }
        if let Some(transpose) = value.transpose {
            params.transpose = transpose;
        }
        if let Some(layout) = value.layout {
            params.layout = layout;
        }
        if let Some(bass_row) = value.bass_row {
            rows.0 = bass_row;
        }
        if let Some(drums_row) = value.drums_row {
            rows.1 = drums_row;
        }
    }
    if let Some(preset) = params.preset
        && song.libraries.preset(preset).is_none()
    {
        return Err(validation_failed(format!(
            "generator preset {preset} does not exist in the library"
        )));
    }

    let source_layout = source.layout.unwrap_or(song.generator.layout);
    let freeze: FreezeSet = resolve_freeze(freeze_tokens, source_layout)
        .map_err(|error| validation_failed(error.to_string()))?;
    let Some(chord) = song.libraries.chord(song.generator.chord).cloned() else {
        return Err(validation_failed("the chord progression is missing"));
    };
    let seed = explicit_seed.unwrap_or_else(|| next_seed(&source, keep_seed, song.generator.seed));
    let fresh = regenerate_bar(&RegenerationInput {
        pattern: &source,
        params: &params,
        rows: Some(rows),
        layout: layout_override,
        library: &song.libraries,
        song_chord: &chord,
        seed,
        defaults: Timing::from(&song.generator),
        freeze,
        params_context,
    })
    .map_err(|error| validation_failed(error.to_string()))?;
    Ok(RegenerationCandidate {
        pattern: fresh,
        seed,
    })
}

/// Validate the range and layout rules shared by the parser and the
/// operation layer for caller-supplied override fields.
pub(crate) fn validate_override_values(overrides: &RegenOverrides) -> Result<(), ValidationError> {
    if let Some(value) = overrides.bass_quantize {
        check_bass_quantize("overrides", value)?;
    }
    if let Some(value) = overrides.melo_lowest_note {
        check_lowest_note("overrides", value)?;
    }
    if let Some(value) = overrides.melo_density {
        check_density("overrides", value)?;
    }
    if let Some(value) = overrides.transpose
        && !(-5..=6).contains(&value)
    {
        return Err(ValidationError::OutOfRange {
            context: "overrides".to_owned(),
            field: "transpose",
            value: i64::from(value),
            allowed: "-5..=6",
        });
    }
    if let Some(layout) = overrides.layout {
        check_layout("overrides.layout", layout)?;
    }
    Ok(())
}

/// Validate caller-supplied override values and library references before
/// merging, naming `overrides.<field>` (or `overrides.layout`). Inherited
/// baseline fields are validated by the generator under the baseline context.
fn validate_overrides(
    overrides: Option<&RegenOverrides>,
    library: &Library,
) -> Result<(), OperationError> {
    let Some(overrides) = overrides else {
        return Ok(());
    };
    validate_override_values(overrides).map_err(|error| validation_failed(error.to_string()))?;
    if let Some(id) = overrides.bass
        && library.bass(id).is_none()
    {
        return Err(validation_failed(format!(
            "overrides.bass references missing bass id {id}"
        )));
    }
    if let Some(id) = overrides.drums
        && library.drums(id).is_none()
    {
        return Err(validation_failed(format!(
            "overrides.drums references missing drums id {id}"
        )));
    }
    if let Some(id) = overrides.melo_tone
        && library.tone(id).is_none()
    {
        return Err(validation_failed(format!(
            "overrides.melo_tone references missing melo_tone id {id}"
        )));
    }
    if let Some(id) = overrides.sub_tone
        && library.tone(id).is_none()
    {
        return Err(validation_failed(format!(
            "overrides.sub_tone references missing sub_tone id {id}"
        )));
    }
    Ok(())
}
