//! The generator form row catalog: every row and its label.

/// Which Generate action the overlay was opened for; it also picks the transpose target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GeneratorTarget {
    /// Opened from the Song page with `G`; transpose shifts the arrangement.
    Song,
    /// Opened from the Song page's Generate action; transpose shifts the selected pattern.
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

impl Row {
    /// The field rows, in the order the spec lists them.
    pub const FIELDS: [Self; 23] = [
        Self::Preset,
        Self::Seed,
        Self::Bars,
        Self::ShareIdentical,
        Self::Transpose,
        Self::KeepNotes,
        Self::Chord,
        Self::PatternChord,
        Self::PatternEntry,
        Self::Tempo,
        Self::Meter,
        Self::StepNote,
        Self::Bass,
        Self::BassQuantize,
        Self::BassFinalBar,
        Self::Drums,
        Self::DrumsFinalBar,
        Self::MeloTone,
        Self::SubTone,
        Self::LowestNote,
        Self::Density,
        Self::Use16,
        Self::Layout,
    ];

    /// The action rows, in display order.
    pub const ACTIONS: [Self; 3] = [Self::GenerateSong, Self::GeneratePattern, Self::Rebuild];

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
