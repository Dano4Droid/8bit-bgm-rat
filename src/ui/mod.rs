//! The user interface: the shell, the piano strip, the tab pages and shared widgets.
//!
//! `ui::run` owns the event loop; `main` owns only terminal setup and restore. Every page
//! receives an [`App`] with injected audio and working-directory paths, so tests render
//! through `TestBackend` and click the same registry the real terminal uses.

pub mod api;
mod app;
mod audition;
mod chat;
mod configs;
mod derived;
mod dialog;
mod dialog_actions;
mod document;
mod drums_grid;
mod export;
mod files;
mod follow_ups;
mod format;
mod generator;
mod help;
mod help_blocks;
mod help_pager;
mod help_topics;
mod help_topics_dialogs_mouse;
mod help_topics_overlays;
mod help_topics_regeneration;
mod help_topics_sfx;
mod input;
pub(crate) mod library;
mod mouse;
mod mouse_input;
pub mod operations;
mod paste;
mod pattern_actions;
mod playback;
mod regeneration;
mod screen;
mod session;
pub(crate) mod sfx;
mod shell;
mod song;
mod status;
mod strip;
mod tracker;
mod undo;
mod warnings;

pub mod widgets;

#[cfg(test)]
mod test_support;

pub use app::{App, Control};
pub use screen::{Screen, Tab};
pub use session::run;
