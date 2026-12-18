//! The in-memory document model: song and library structs, template, ids, layouts,
//! note/lane enums, validation, defaults conversion and the settings file.
//!
//! Everything here is pure data plus pure functions. File I/O belongs to `storage`;
//! the generator, compiler and UI consume these types. Built-in libraries come from
//! [`defaults::builtin_library`], which converts the embedded `assets/defaults/` JSON.

pub mod bass;
pub mod chord;
pub mod chord_symbol;
pub mod defaults;
pub mod drum;
pub mod ids;
pub mod instrument;
pub mod layout;
pub mod library;
pub(crate) mod melody;
pub mod note;
pub mod preset;
pub mod rhythm;
pub mod settings;
pub mod song;
pub mod step;
pub mod template;
pub mod tone;
pub mod validation;
