//! 8bit BGM rat: the song model, storage, generator, compiler, audio and TUI.
//!
//! This index only declares the crate's modules and the public entry points the binary
//! and the integration tests use. `main` owns terminal setup; everything else lives in
//! the modules below and receives its audio handle and working directory by injection.

pub mod audio;
pub mod generator;
pub mod model;
pub mod sfx;
pub mod storage;
pub mod tracker;
pub mod ui;
