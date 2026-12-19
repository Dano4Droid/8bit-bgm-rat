//! Exact Pyxel MML duration arithmetic for parity with `Sound::total_seconds`.

use super::command::{AUDIO_CLOCK_RATE, DEFAULT_TEMPO, MmlCommand, bpm_to_clocks_per_tick};

#[derive(Clone, Copy, Default)]
struct DurationTransform {
    input_tempo_ticks: u128,
    fixed_clocks: u128,
    final_tempo: Option<u32>,
}

impl DurationTransform {
    fn then(self, next: Self) -> Option<Self> {
        let (input_tempo_ticks, next_fixed_clocks) = if let Some(tempo) = self.final_tempo {
            (
                self.input_tempo_ticks,
                next.input_tempo_ticks.checked_mul(u128::from(tempo))?,
            )
        } else {
            (
                self.input_tempo_ticks.checked_add(next.input_tempo_ticks)?,
                0,
            )
        };
        let fixed_clocks = self
            .fixed_clocks
            .checked_add(next_fixed_clocks)?
            .checked_add(next.fixed_clocks)?;
        Some(Self {
            input_tempo_ticks,
            fixed_clocks,
            final_tempo: next.final_tempo.or(self.final_tempo),
        })
    }

    fn repeated(self, play_count: u32) -> Option<Self> {
        if play_count == 0 {
            return None;
        }
        let play_count = u128::from(play_count);
        if let Some(tempo) = self.final_tempo {
            let repeated_clocks = self
                .input_tempo_ticks
                .checked_mul(u128::from(tempo))?
                .checked_add(self.fixed_clocks)?
                .checked_mul(play_count - 1)?;
            Some(Self {
                fixed_clocks: self.fixed_clocks.checked_add(repeated_clocks)?,
                ..self
            })
        } else {
            Some(Self {
                input_tempo_ticks: self.input_tempo_ticks.checked_mul(play_count)?,
                fixed_clocks: self.fixed_clocks.checked_mul(play_count)?,
                final_tempo: None,
            })
        }
    }
}

fn duration_transform(commands: &[MmlCommand]) -> Option<DurationTransform> {
    duration_transform_cached(commands, &mut Vec::new())
}

fn duration_transform_cached(
    commands: &[MmlCommand],
    cache: &mut Vec<(usize, DurationTransform)>,
) -> Option<DurationTransform> {
    let mut transforms = vec![DurationTransform::default()];
    for command in commands {
        let next = match command {
            MmlCommand::Tempo {
                clocks_per_tick, ..
            } => DurationTransform {
                final_tempo: Some(*clocks_per_tick),
                ..DurationTransform::default()
            },
            MmlCommand::Note { duration_ticks, .. } | MmlCommand::Rest { duration_ticks } => {
                DurationTransform {
                    input_tempo_ticks: u128::from(*duration_ticks),
                    ..DurationTransform::default()
                }
            }
            MmlCommand::SustainedNote { duration_ticks, .. } => DurationTransform {
                input_tempo_ticks: (*duration_ticks)?,
                ..DurationTransform::default()
            },
            MmlCommand::Sequence {
                commands,
                play_count,
            } => {
                let identity = commands.as_ptr() as usize;
                let transform =
                    if let Some((_, cached)) = cache.iter().find(|(key, _)| *key == identity) {
                        *cached
                    } else {
                        let computed = duration_transform_cached(commands, cache)?;
                        cache.push((identity, computed));
                        computed
                    };
                transform.repeated(*play_count)?
            }
            MmlCommand::RepeatStart => {
                transforms.push(DurationTransform::default());
                continue;
            }
            MmlCommand::RepeatEnd { play_count } => {
                if transforms.len() == 1 {
                    return None;
                }
                let repeated = transforms.pop()?;
                repeated.repeated(*play_count)?
            }
            _ => DurationTransform::default(),
        };
        let transform = transforms.last_mut()?;
        *transform = transform.then(next)?;
    }
    if transforms.len() != 1 {
        return None;
    }
    transforms.pop()
}

pub(crate) fn total_duration_clocks(commands: &[MmlCommand]) -> Option<u128> {
    let transform = duration_transform(commands)?;
    transform
        .input_tempo_ticks
        .checked_mul(u128::from(bpm_to_clocks_per_tick(DEFAULT_TEMPO)))?
        .checked_add(transform.fixed_clocks)
}

/// Total duration in seconds matching `Sound::total_seconds`, or `None` when
/// any repeat is infinite or the duration overflows.
pub(crate) fn total_duration_sec(commands: &[MmlCommand]) -> Option<f32> {
    let total_clocks = total_duration_clocks(commands)?;
    let duration_sec = total_clocks as f64 / f64::from(AUDIO_CLOCK_RATE);
    (duration_sec <= f64::from(f32::MAX)).then_some(duration_sec as f32)
}
