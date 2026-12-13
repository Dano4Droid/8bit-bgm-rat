//! The user interface: the shell, the piano strip, the tab pages and shared widgets.
//!
//! `ui::run` owns the event loop; `main` owns only terminal setup and restore. Every page
//! receives an [`App`] with injected audio and working-directory paths, so tests render
//! through `TestBackend` and click the same registry the real terminal uses.

mod app;
mod audition;
mod configs;
mod dialog;
mod document;
mod drums_grid;
mod export;
mod format;
mod generator;
mod help;
mod input;
pub(crate) mod library;
mod mouse;
mod pattern_actions;
mod playback;
mod screen;
mod session;
mod shell;
mod song;
mod songs;
mod status;
mod strip;
mod tracker;
mod undo;

pub mod widgets;

#[cfg(test)]
mod test_support;

#[allow(unused_imports)]
pub use app::{App, Control};
#[allow(unused_imports)]
pub use screen::{Screen, Tab};
#[allow(unused_imports)]
pub use session::run;
