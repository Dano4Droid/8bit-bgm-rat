//! The seven Library sub-pages: labels, editor rows and list items.

use crate::model::library::Library;

/// One Library sub-tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Presets,
    Chords,
    Bass,
    Drums,
    Rhythms,
    Tones,
    Instruments,
}

impl Page {
    /// Every sub-tab, in display order.
    pub const ALL: [Self; 7] = [
        Self::Presets,
        Self::Chords,
        Self::Bass,
        Self::Drums,
        Self::Rhythms,
        Self::Tones,
        Self::Instruments,
    ];

    /// The sub-tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Presets => "Presets",
            Self::Chords => "Chords",
            Self::Bass => "Bass",
            Self::Drums => "Drums",
            Self::Rhythms => "Rhythms",
            Self::Tones => "Tones",
            Self::Instruments => "Instruments",
        }
    }

    /// The editor's form rows, top to bottom.
    pub fn rows(self) -> &'static [&'static str] {
        match self {
            Self::Presets => &[
                "name",
                "speed",
                "chord",
                "bass",
                "bass quantize",
                "drums",
                "melody tone",
                "sub tone",
                "lowest note",
                "density",
                "use 16ths",
                "layout",
            ],
            Self::Chords => &["name", "bars", "entries"],
            Self::Bass | Self::Drums => &["name", "basic", "final"],
            Self::Rhythms => &["name", "grid"],
            Self::Tones => &[
                "name", "wave", "attack", "decay", "sustain", "release", "vibrato",
            ],
            Self::Instruments => &[
                "key",
                "abbr",
                "name",
                "wave",
                "note sweep",
                "decay",
                "sustain",
                "velocity",
            ],
        }
    }

    /// Whether row `row` is a shared name-editor row.
    pub fn is_name_row(self, row: usize) -> bool {
        match self {
            Self::Presets
            | Self::Chords
            | Self::Bass
            | Self::Drums
            | Self::Rhythms
            | Self::Tones => row == 0,
            Self::Instruments => row == 1 || row == 2,
        }
    }

    /// The row the name editor opens on.
    pub fn name_row(self) -> usize {
        match self {
            Self::Instruments => 2,
            _ => 0,
        }
    }

    /// Whether a grid cursor column applies to `row`.
    pub fn is_grid_row(self, row: usize) -> bool {
        match self {
            Self::Bass | Self::Drums => row == 1 || row == 2,
            Self::Rhythms => row == 1,
            _ => false,
        }
    }

    /// Whether this page's editor offers a pattern preview.
    pub fn has_preview(self) -> bool {
        matches!(self, Self::Bass | Self::Drums | Self::Rhythms)
    }

    /// The item ids of this page's library, in display order.
    pub fn ids(self, library: &Library) -> Vec<u32> {
        match self {
            Self::Presets => library.presets.iter().map(|item| item.id).collect(),
            Self::Chords => library.chords.iter().map(|item| item.id).collect(),
            Self::Bass => library.bass.iter().map(|item| item.id).collect(),
            Self::Drums => library.drums.iter().map(|item| item.id).collect(),
            Self::Rhythms => library.rhythms.iter().map(|item| item.id).collect(),
            Self::Tones => library.tones.iter().map(|item| item.id).collect(),
            Self::Instruments => library.instruments.iter().map(|item| item.id).collect(),
        }
    }

    /// The number of items on this page.
    pub fn len(self, library: &Library) -> usize {
        match self {
            Self::Presets => library.presets.len(),
            Self::Chords => library.chords.len(),
            Self::Bass => library.bass.len(),
            Self::Drums => library.drums.len(),
            Self::Rhythms => library.rhythms.len(),
            Self::Tones => library.tones.len(),
            Self::Instruments => library.instruments.len(),
        }
    }

    /// One list row's label.
    pub fn item_label(self, library: &Library, index: usize) -> String {
        match self {
            Self::Presets => library
                .presets
                .get(index)
                .map(|item| item.name.clone())
                .unwrap_or_default(),
            Self::Chords => library
                .chords
                .get(index)
                .map(|item| format!("{:<2} {}", item.id, item.name))
                .unwrap_or_default(),
            Self::Bass => library
                .bass
                .get(index)
                .map(|item| item.name.clone())
                .unwrap_or_default(),
            Self::Drums => library
                .drums
                .get(index)
                .map(|item| item.name.clone())
                .unwrap_or_default(),
            Self::Rhythms => library
                .rhythms
                .get(index)
                .map(|item| item.name.clone())
                .unwrap_or_default(),
            Self::Tones => library
                .tones
                .get(index)
                .map(|item| item.name.clone())
                .unwrap_or_default(),
            Self::Instruments => library
                .instruments
                .get(index)
                .map(|item| {
                    format!(
                        "{} {} {}",
                        crate::model::note::DrumKey::new(item.key)
                            .map_or_else(|| '-', |key| key.label()),
                        item.abbr,
                        item.name
                    )
                })
                .unwrap_or_default(),
        }
    }
}

/// One action-bar button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Add,
    Copy,
    Delete,
    Preview,
    Apply,
    Reset,
}

impl Action {
    /// The button label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Copy => "Copy",
            Self::Delete => "Delete",
            Self::Preview => "Preview",
            Self::Apply => "Apply",
            Self::Reset => "Reset",
        }
    }
}

/// The actions a page's action bar carries, in order.
pub fn actions(page: Page) -> Vec<Action> {
    let mut actions = vec![Action::Add, Action::Copy, Action::Delete];
    if page.has_preview() {
        actions.push(Action::Preview);
    }
    if page == Page::Presets {
        actions.push(Action::Apply);
    }
    actions.push(Action::Reset);
    actions
}
