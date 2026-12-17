//! The sixth tab: chat with a headless agent through the injected
//! [`ChatRunner`] seam (scripted fake in tests, real `omp` runner in
//! production).
//!
//! Split by seam: `runner` is the trait and mapped-event vocabulary,
//! `omp` the real spawn/probe/resolution runner, `mapper` the pure
//! NDJSON mapping, `addendum` the per-run prompt assembly, `state`
//! the transcript/history/run model, `input` the run operations and
//! focus-precedence keys, `input_view` the draft's visual soft-wrap
//! rows and cursor mapping, `session_box` the header session box keys
//! and send candidate, `render` the page itself, `sidecar` the
//! per-song history file store, `session` the per-song omp session
//! id/disabled state, and `history` the binding/restore/clear
//! orchestration that keeps the conversation and its sidecar in step.

pub(crate) mod addendum;
pub(crate) mod history;
mod input;
pub(crate) mod input_view;
pub(crate) mod mapper;
pub(crate) mod omp;
mod render;
pub(crate) mod runner;
pub(crate) mod session;
pub(crate) mod session_box;
pub(crate) mod sidecar;
pub(crate) mod skill;
pub(crate) mod state;
pub(crate) mod timestamp;

pub(crate) use history::{
    carry_binding, clear, clear_confirmed, rebind, rebind_fresh, rebind_keep_conversation,
};
pub(crate) use input::{activate, is_enabled, key, scroll_by, set_focus};
pub(crate) use render::draw;
pub(crate) use runner::{ChatRunner, RunnerAvailability};
pub(crate) use session_box::toggle_disabled;
pub(crate) use state::{ChatFocus, ChatState};
