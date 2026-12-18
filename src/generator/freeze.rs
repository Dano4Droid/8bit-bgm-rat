//! Freeze selectors for one-bar regeneration.
//!
//! A freeze payload lists lane/timing names or 1-based integer tracker display
//! columns. Channels resolve against the source pattern's effective layout
//! (state before any layout override), then duplicates are rejected after
//! aliases resolve to the same lane or timing.

use serde_json::Value;
use thiserror::Error;

use crate::model::layout::Layout;
use crate::model::song::Pattern;
use crate::model::step::Lane;

/// One validated freeze entry before channel resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeToken {
    Lane(Lane),
    Timing,
    Channel(u8),
}

/// The resolved set of frozen lanes and/or timing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FreezeSet {
    pub melody: bool,
    pub bass: bool,
    pub sub: bool,
    pub drums: bool,
    pub reverb: bool,
    pub timing: bool,
}

impl FreezeSet {
    /// Whether `lane` is frozen.
    pub fn has_lane(&self, lane: Lane) -> bool {
        match lane {
            Lane::Melody => self.melody,
            Lane::Bass => self.bass,
            Lane::Sub => self.sub,
            Lane::Drums => self.drums,
            Lane::Reverb => self.reverb,
        }
    }
}

/// Why a freeze payload could not be parsed or resolved.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FreezeError {
    #[error("freeze must be an array or null")]
    NotArray,
    #[error("freeze entry must be a lane/timing name or an integer channel 1-4")]
    WrongType,
    #[error("freeze channel {0} is outside 1-4")]
    ChannelOutOfRange(i128),
    #[error("freeze token {0:?} is not a known lane or timing name")]
    UnknownToken(String),
    #[error("freeze selects {0} more than once")]
    Duplicate(&'static str),
}

/// Parse and resolve a raw `freeze` payload against the source pattern's
/// current effective layout: its own layout field, else the song generator's.
pub fn freeze_for_pattern(
    value: Option<&Value>,
    pattern: &Pattern,
    generator_layout: Layout,
) -> Result<FreezeSet, FreezeError> {
    freeze_from_value(value, pattern.layout.unwrap_or(generator_layout))
}

/// Parse a raw `freeze` JSON value: `null`/absent and `[]` freeze nothing.
pub fn freeze_from_value(
    value: Option<&Value>,
    source_layout: Layout,
) -> Result<FreezeSet, FreezeError> {
    match value {
        None | Some(Value::Null) => Ok(FreezeSet::default()),
        Some(value) => {
            let tokens = parse_freeze_value(value)?;
            resolve_freeze(&tokens, source_layout)
        }
    }
}

/// Parse a JSON array of freeze selectors into typed tokens without resolving
/// channels (channel resolution needs the source pattern layout).
pub fn parse_freeze_value(value: &Value) -> Result<Vec<FreezeToken>, FreezeError> {
    let Value::Array(items) = value else {
        return Err(FreezeError::NotArray);
    };
    items.iter().map(parse_freeze_token).collect()
}

/// Parse one JSON freeze selector.
pub fn parse_freeze_token(value: &Value) -> Result<FreezeToken, FreezeError> {
    match value {
        Value::String(text) => match text.as_str() {
            "melody" => Ok(FreezeToken::Lane(Lane::Melody)),
            "bass" => Ok(FreezeToken::Lane(Lane::Bass)),
            "sub" => Ok(FreezeToken::Lane(Lane::Sub)),
            "drums" => Ok(FreezeToken::Lane(Lane::Drums)),
            "reverb" => Ok(FreezeToken::Lane(Lane::Reverb)),
            "timing" => Ok(FreezeToken::Timing),
            other if other.parse::<i128>().is_ok() => Err(FreezeError::WrongType),
            other => Err(FreezeError::UnknownToken(other.to_owned())),
        },
        Value::Number(number) => {
            let value = number
                .as_i64()
                .map(i128::from)
                .or_else(|| number.as_u64().map(i128::from))
                .ok_or(FreezeError::WrongType)?;
            if (1..=4).contains(&value) {
                Ok(FreezeToken::Channel(value as u8))
            } else {
                Err(FreezeError::ChannelOutOfRange(value))
            }
        }
        _ => Err(FreezeError::WrongType),
    }
}

/// Resolve typed tokens to frozen lanes/timing using the source pattern's
/// tracker display columns. Duplicate selections (literal or through channel
/// aliases) are rejected.
pub fn resolve_freeze(
    tokens: &[FreezeToken],
    source_layout: Layout,
) -> Result<FreezeSet, FreezeError> {
    let display = source_layout.display_lanes();
    let mut set = FreezeSet::default();
    for token in tokens {
        match token {
            FreezeToken::Lane(lane) => select_lane(&mut set, *lane)?,
            FreezeToken::Timing => {
                if set.timing {
                    return Err(FreezeError::Duplicate("timing"));
                }
                set.timing = true;
            }
            FreezeToken::Channel(channel) => {
                let index = usize::from(*channel).checked_sub(1);
                let lane = index
                    .and_then(|index| display.get(index))
                    .copied()
                    .ok_or(FreezeError::ChannelOutOfRange(i128::from(*channel)))?;
                select_lane(&mut set, lane)?;
            }
        }
    }
    Ok(set)
}

fn select_lane(set: &mut FreezeSet, lane: Lane) -> Result<(), FreezeError> {
    let selected = match lane {
        Lane::Melody => &mut set.melody,
        Lane::Bass => &mut set.bass,
        Lane::Sub => &mut set.sub,
        Lane::Drums => &mut set.drums,
        Lane::Reverb => &mut set.reverb,
    };
    if *selected {
        return Err(FreezeError::Duplicate(lane.name()));
    }
    *selected = true;
    Ok(())
}
