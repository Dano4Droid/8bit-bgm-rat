//! The sixth tab: chat with a headless agent through the injected
//! [`ChatRunner`] seam (scripted fake in tests, real runner in ticket 11).
//!
//! Split by seam: `runner` is the trait and mapped-event vocabulary,
//! `state` the transcript/history/run model, `input` the run operations
//! and focus-precedence keys, `render` the page itself, `sidecar` the
//! per-song history file store, and `history` the binding/restore/clear
//! orchestration that keeps the conversation and its sidecar in step.

pub(crate) mod history;
mod input;
mod render;
pub(crate) mod runner;
pub(crate) mod sidecar;
pub(crate) mod state;
pub(crate) mod timestamp;

pub(crate) use history::{clear, clear_confirmed, rebind, rebind_fresh, rebind_keep_conversation};
pub(crate) use input::{activate, is_enabled, key, scroll_by, set_focus};
pub(crate) use render::draw;
pub(crate) use runner::{ChatRunner, UnavailableChatRunner};
pub(crate) use state::{ChatFocus, ChatState};
