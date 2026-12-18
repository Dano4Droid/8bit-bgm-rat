//! The screen registry: every renderable screen, its title and its dispatch.
//!
//! The shell iterates this table in tests so a screen that forgets the shared chrome
//! cannot pass. Tabs are the five mode screens plus Chat on Windows; Help is a
//! content-area overlay that the same table carries.

use ratatui::Frame;
use ratatui::layout::Rect;

use super::{
    App, chat, configs, export, generator, help, library, regeneration, song, songs, tracker,
};

/// One of the mode tabs, in `[`/`]` order. `Chat` is Windows-only and
/// absent from [`Tab::ALL`] (hence from the tab row and cycling) elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Songs,
    Configs,
    Song,
    Library,
    Export,
    Chat,
}

impl Tab {
    /// All tabs in switching order: six on Windows, five elsewhere.
    #[cfg(windows)]
    pub const ALL: [Self; 6] = [
        Self::Songs,
        Self::Configs,
        Self::Song,
        Self::Library,
        Self::Export,
        Self::Chat,
    ];

    /// All tabs in switching order: six on Windows, five elsewhere.
    #[cfg(not(windows))]
    pub const ALL: [Self; 5] = [
        Self::Songs,
        Self::Configs,
        Self::Song,
        Self::Library,
        Self::Export,
    ];

    /// The next tab, wrapping.
    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// The previous tab, wrapping.
    pub fn previous(self) -> Self {
        let index = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0);
        Self::ALL[(index + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// The label shown in the tab row.
    pub fn label(self) -> &'static str {
        match self {
            Self::Songs => "Songs",
            Self::Configs => "Configs",
            Self::Song => "Song",
            Self::Library => "Library",
            Self::Export => "Export",
            Self::Chat => "Chat",
        }
    }

    /// The screen this tab shows.
    pub fn screen(self) -> Screen {
        match self {
            Self::Songs => Screen::Songs,
            Self::Configs => Screen::Configs,
            Self::Song => Screen::Song,
            Self::Library => Screen::Library,
            Self::Export => Screen::Export,
            Self::Chat => Screen::Chat,
        }
    }
}

/// A renderable screen: a tab page or the help overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Songs,
    Configs,
    Song,
    Library,
    Export,
    Chat,
    Tracker,
    Generator,
    Regeneration,
    Help,
}

/// One registry entry: the screen, its title and the function that renders it.
#[derive(Clone, Copy)]
pub struct ScreenEntry {
    pub screen: Screen,
    pub title: &'static str,
    pub render: fn(&mut App, &mut Frame, Rect),
}

/// The registry the shell dispatches and the tests iterate. Nine entries
/// on Windows (Chat included); eight elsewhere, where Chat is hidden.
#[cfg(windows)]
pub const SCREENS: [ScreenEntry; 10] = [
    ScreenEntry {
        screen: Screen::Songs,
        title: "Songs",
        render: songs::draw,
    },
    ScreenEntry {
        screen: Screen::Configs,
        title: "Configs",
        render: configs::draw,
    },
    ScreenEntry {
        screen: Screen::Song,
        title: "Song",
        render: song::draw,
    },
    ScreenEntry {
        screen: Screen::Library,
        title: "Library",
        render: library::draw,
    },
    ScreenEntry {
        screen: Screen::Export,
        title: "Export",
        render: export::draw,
    },
    ScreenEntry {
        screen: Screen::Chat,
        title: "Chat",
        render: chat::draw,
    },
    ScreenEntry {
        screen: Screen::Tracker,
        title: "Tracker",
        render: tracker::draw,
    },
    ScreenEntry {
        screen: Screen::Generator,
        title: "Generator",
        render: generator::draw,
    },
    ScreenEntry {
        screen: Screen::Regeneration,
        title: "Regeneration",
        render: regeneration::draw,
    },
    ScreenEntry {
        screen: Screen::Help,
        title: "Help",
        render: help::draw,
    },
];

/// The non-Windows registry: no Chat entry, the tab is hidden entirely.
#[cfg(not(windows))]
pub const SCREENS: [ScreenEntry; 9] = [
    ScreenEntry {
        screen: Screen::Songs,
        title: "Songs",
        render: songs::draw,
    },
    ScreenEntry {
        screen: Screen::Configs,
        title: "Configs",
        render: configs::draw,
    },
    ScreenEntry {
        screen: Screen::Song,
        title: "Song",
        render: song::draw,
    },
    ScreenEntry {
        screen: Screen::Library,
        title: "Library",
        render: library::draw,
    },
    ScreenEntry {
        screen: Screen::Export,
        title: "Export",
        render: export::draw,
    },
    ScreenEntry {
        screen: Screen::Tracker,
        title: "Tracker",
        render: tracker::draw,
    },
    ScreenEntry {
        screen: Screen::Generator,
        title: "Generator",
        render: generator::draw,
    },
    ScreenEntry {
        screen: Screen::Regeneration,
        title: "Regeneration",
        render: regeneration::draw,
    },
    ScreenEntry {
        screen: Screen::Help,
        title: "Help",
        render: help::draw,
    },
];

impl Screen {
    /// The tab this screen belongs to; Help is an overlay over whatever tab is active.
    #[allow(dead_code)] // the whole-shell test walks the registry through this
    pub fn tab(self) -> Option<Tab> {
        match self {
            Self::Songs => Some(Tab::Songs),
            Self::Configs => Some(Tab::Configs),
            Self::Song => Some(Tab::Song),
            Self::Library => Some(Tab::Library),
            Self::Export => Some(Tab::Export),
            Self::Chat => Some(Tab::Chat),
            Self::Tracker | Self::Generator | Self::Regeneration => Some(Tab::Song),
            Self::Help => None,
        }
    }

    /// The registered title.
    #[allow(dead_code)] // later overlays reuse the registry title
    pub fn title(self) -> &'static str {
        SCREENS
            .iter()
            .find(|entry| entry.screen == self)
            .map_or("", |entry| entry.title)
    }

    /// Render this screen into the content area through its registry entry.
    pub fn draw(self, app: &mut App, frame: &mut Frame, area: Rect) {
        if let Some(entry) = SCREENS.iter().find(|entry| entry.screen == self) {
            (entry.render)(app, frame, area);
        }
    }
}
