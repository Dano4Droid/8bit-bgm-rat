//! The screen registry: every renderable screen, its title and its dispatch.
//!
//! The shell iterates this table in tests so a screen that forgets the shared chrome
//! cannot pass. Tabs are the five mode screens plus Chat on Windows; Help is a
//! content-area overlay that the same table carries.

use ratatui::Frame;
use ratatui::layout::Rect;

use super::{
    App, chat, configs, export, files, generator, help, library, regeneration, sfx, song, tracker,
};

/// One of the mode tabs, in `[`/`]` order. `Chat` is Windows-only and
/// absent from [`Tab::ALL`] (hence from the tab row and cycling) elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Files,
    Configs,
    Song,
    Library,
    Export,
    Sfx,
    Chat,
}

impl Tab {
    /// All tabs in switching order: seven on Windows, six elsewhere.
    #[cfg(windows)]
    pub const ALL: [Self; 7] = [
        Self::Files,
        Self::Configs,
        Self::Song,
        Self::Library,
        Self::Export,
        Self::Sfx,
        Self::Chat,
    ];

    /// All tabs in switching order: seven on Windows, six elsewhere.
    #[cfg(not(windows))]
    pub const ALL: [Self; 6] = [
        Self::Files,
        Self::Configs,
        Self::Song,
        Self::Library,
        Self::Export,
        Self::Sfx,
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
    pub const fn label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Configs => "Configs",
            Self::Song => "Song",
            Self::Library => "Library",
            Self::Export => "Export",
            Self::Sfx => "SFX",
            Self::Chat => "Chat",
        }
    }

    /// The screen this tab shows.
    pub const fn screen(self) -> Screen {
        match self {
            Self::Files => Screen::Files,
            Self::Configs => Screen::Configs,
            Self::Song => Screen::Song,
            Self::Library => Screen::Library,
            Self::Export => Screen::Export,
            Self::Sfx => Screen::Sfx,
            Self::Chat => Screen::Chat,
        }
    }
}

/// A renderable screen: a tab page or the help overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Files,
    Configs,
    Song,
    Library,
    Export,
    Sfx,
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

/// A tab's registry entry, titled from the tab label so the tab row and the
/// registry cannot drift.
const fn tab_entry(tab: Tab, render: fn(&mut App, &mut Frame, Rect)) -> ScreenEntry {
    ScreenEntry {
        screen: tab.screen(),
        title: tab.label(),
        render,
    }
}

/// The shared ten entries, without the Windows-only Chat tab.
const COMMON_SCREENS: [ScreenEntry; 10] = [
    tab_entry(Tab::Files, files::draw),
    tab_entry(Tab::Configs, configs::draw),
    tab_entry(Tab::Song, song::draw),
    tab_entry(Tab::Library, library::draw),
    tab_entry(Tab::Export, export::draw),
    tab_entry(Tab::Sfx, sfx::draw),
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

/// The registry the shell dispatches and the tests iterate. Eleven entries
/// on Windows (Chat between SFX and Tracker); ten elsewhere.
#[cfg(windows)]
pub const SCREENS: [ScreenEntry; 11] = [
    COMMON_SCREENS[0],
    COMMON_SCREENS[1],
    COMMON_SCREENS[2],
    COMMON_SCREENS[3],
    COMMON_SCREENS[4],
    COMMON_SCREENS[5],
    tab_entry(Tab::Chat, chat::draw),
    COMMON_SCREENS[6],
    COMMON_SCREENS[7],
    COMMON_SCREENS[8],
    COMMON_SCREENS[9],
];

/// The non-Windows registry: no Chat entry, the tab is hidden entirely.
#[cfg(not(windows))]
pub const SCREENS: [ScreenEntry; 10] = COMMON_SCREENS;

impl Screen {
    /// The tab this screen belongs to; Help is an overlay over whatever tab is active.
    #[allow(dead_code)] // the whole-shell test walks the registry through this
    pub fn tab(self) -> Option<Tab> {
        match self {
            Self::Files => Some(Tab::Files),
            Self::Configs => Some(Tab::Configs),
            Self::Song => Some(Tab::Song),
            Self::Library => Some(Tab::Library),
            Self::Export => Some(Tab::Export),
            Self::Sfx => Some(Tab::Sfx),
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
