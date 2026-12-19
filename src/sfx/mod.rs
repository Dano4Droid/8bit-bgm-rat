//! UI-independent SFX domain and storage service.
//!
//! Owns SFX documents and their workspace storage without importing the
//! music model, tracker, generator, or music UI operation layer.

mod document;
mod error;
mod history;
mod service;
pub mod storage;

pub use document::{MAX_VOICES, MIN_VOICES, SfxDocument, validate_voice};
pub use error::SfxError;
pub use service::SfxService;

#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod tests;
