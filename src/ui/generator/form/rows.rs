//! The generator form row catalog: every row and its label.

/// Which Generate action the overlay was opened for; it also picks the transpose target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GeneratorTarget {
    /// Opened from the Song page with `g`; transpose shifts the arrangement.
    Song,
    /// Opened with `Shift+G` or the pool's Generate action; transpose shifts the
    /// selected pattern.
    Pattern,
}

/// Every row of the overlay, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Row {
    Preset,
    Seed,
    Bars,
    ShareIdentical,
    Transpose,
    KeepNotes,
    Chord,
    PatternChord,
    PatternEntry,
    Tempo,
    Meter,
    StepNote,
    Bass,
    BassQuantize,
    BassFinalBar,
    Drums,
    DrumsFinalBar,
    MeloTone,
    SubTone,
    LowestNote,
    Density,
    Use16,
    Layout,
    GenerateSong,
    GeneratePattern,
    Rebuild,
}

impl GeneratorTarget {
    /// The whole-song field rows, in display order.
    const SONG_FIELDS: [Row; 21] = [
        Row::Preset,
        Row::Seed,
        Row::Bars,
        Row::ShareIdentical,
        Row::Transpose,
        Row::KeepNotes,
        Row::Chord,
        Row::Tempo,
        Row::Meter,
        Row::StepNote,
        Row::Bass,
        Row::BassQuantize,
        Row::BassFinalBar,
        Row::Drums,
        Row::DrumsFinalBar,
        Row::MeloTone,
        Row::SubTone,
        Row::LowestNote,
        Row::Density,
        Row::Use16,
        Row::Layout,
    ];

    /// The one-bar field rows, in display order.
    const PATTERN_FIELDS: [Row; 18] = [
        Row::Preset,
        Row::Seed,
        Row::Transpose,
        Row::KeepNotes,
        Row::PatternChord,
        Row::PatternEntry,
        Row::Tempo,
        Row::Meter,
        Row::StepNote,
        Row::Bass,
        Row::BassQuantize,
        Row::Drums,
        Row::MeloTone,
        Row::SubTone,
        Row::LowestNote,
        Row::Density,
        Row::Use16,
        Row::Layout,
    ];

    /// The field rows this target shows.
    pub fn fields(self) -> &'static [Row] {
        match self {
            Self::Song => &Self::SONG_FIELDS,
            Self::Pattern => &Self::PATTERN_FIELDS,
        }
    }

    /// The action rows this target offers.
    pub fn actions(self) -> &'static [Row] {
        match self {
            Self::Song => &[Row::GenerateSong],
            Self::Pattern => &[Row::GeneratePattern, Row::Rebuild],
        }
    }

    /// Every row this target shows, field rows then action rows.
    pub fn rows(self) -> Vec<Row> {
        self.fields()
            .iter()
            .copied()
            .chain(self.actions().iter().copied())
            .collect()
    }
}

impl Row {
    /// Whether activating the row runs an action instead of editing a value.
    pub fn is_action(self) -> bool {
        matches!(
            self,
            Self::GenerateSong | Self::GeneratePattern | Self::Rebuild
        )
    }

    /// The row's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Preset => "preset",
            Self::Seed => "seed",
            Self::Bars => "bars",
            Self::ShareIdentical => "share identical",
            Self::Transpose => "transpose",
            Self::KeepNotes => "keep notes",
            Self::Chord => "chord progression",
            Self::PatternChord => "pattern chord",
            Self::PatternEntry => "pattern entry",
            Self::Tempo => "tempo",
            Self::Meter => "meter",
            Self::StepNote => "step note",
            Self::Bass => "bass",
            Self::BassQuantize => "bass quantize",
            Self::BassFinalBar => "bass final bar",
            Self::Drums => "drums",
            Self::DrumsFinalBar => "drums final bar",
            Self::MeloTone => "melody tone",
            Self::SubTone => "sub tone",
            Self::LowestNote => "lowest note",
            Self::Density => "density",
            Self::Use16 => "use 16ths",
            Self::Layout => "default layout",
            Self::GenerateSong => "Generate song",
            Self::GeneratePattern => "Generate pattern",
            Self::Rebuild => "Rebuild accompaniment",
        }
    }
}
