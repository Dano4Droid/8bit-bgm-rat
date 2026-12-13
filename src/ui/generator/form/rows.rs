//! The generator form row catalog: every row, its kind and its label.

/// Which Generate action the overlay was opened for; it also picks the transpose target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GeneratorTarget {
    /// Opened from the Song page with `G`; transpose shifts the arrangement.
    Song,
    /// Opened from the Song page's Generate action; transpose shifts the selected pattern.
    Pattern,
}

/// How one row responds to keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowKind {
    Enumerated,
    Boolean,
    Typed,
    Action,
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
    Drums,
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
    pub const FIELDS: [Self; 21] = [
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
        Self::Drums,
        Self::MeloTone,
        Self::SubTone,
        Self::LowestNote,
        Self::Density,
        Self::Use16,
        Self::Layout,
    ];

    /// The action rows, in display order.
    pub const ACTIONS: [Self; 3] = [Self::GenerateSong, Self::GeneratePattern, Self::Rebuild];

    /// The row's key behaviour.
    pub fn kind(self) -> RowKind {
        match self {
            Self::Preset
            | Self::Transpose
            | Self::Chord
            | Self::PatternChord
            | Self::PatternEntry
            | Self::Tempo
            | Self::Meter
            | Self::StepNote
            | Self::Bass
            | Self::BassQuantize
            | Self::Drums
            | Self::MeloTone
            | Self::SubTone
            | Self::LowestNote
            | Self::Density
            | Self::Layout => RowKind::Enumerated,
            Self::ShareIdentical | Self::KeepNotes | Self::Use16 => RowKind::Boolean,
            Self::Seed | Self::Bars => RowKind::Typed,
            Self::GenerateSong | Self::GeneratePattern | Self::Rebuild => RowKind::Action,
        }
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
            Self::Drums => "drums",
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
