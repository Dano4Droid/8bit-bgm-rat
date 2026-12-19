//! The shared operation layer: typed requests, outputs and errors that the UI
//! handlers and the HTTPS API both execute through [`execute`].
//!
//! Classification (see [`OperationClass`]) decides the rules: reads are
//! side-effect free, document mutations keep the existing per-operation
//! undo/dirty semantics and produce a summary, and file operations require
//! confirm flags instead of dialogs. UI-only view state stays in handlers.

mod app_state_ops;
mod arrangement_ops;
mod batch;
pub(crate) mod chord_ops;
mod generator_ops;
mod generator_validation;
// `context_ops` and `timing_ops` are crate-visible because the tracker
// session editors (params popup, chord-span editor) call their `*_session`
// applies directly after taking the session snapshot; every other family
// module stays private behind `execute`.
pub(crate) mod context_ops;
mod doc_ops;
mod duration_ops;
mod execute;
mod export_ops;
mod file_ops;
pub(crate) use file_ops::{install_song_document, load_song_document};
mod library_cell_ops;
mod library_create;
pub(crate) mod library_edit_ops;
pub(crate) mod library_ops;
mod outputs;
mod outputs_app;
mod outputs_file;
pub(crate) mod preset_ops;
pub(crate) mod regeneration;
mod request_meta;
mod requests;
mod save_as_ops;
pub(crate) mod song_analysis;
pub(crate) mod song_duration;
mod step_ops;
mod summaries;
mod summary_recording;
pub(crate) mod support;
mod template_ops;
pub(crate) mod timing_ops;
mod types;
mod undo_ops;
mod validate;

pub use outputs::OperationOutput;
pub use outputs_app::AppOutput;
pub use outputs_file::FileOutput;
pub use requests::OperationRequest;
pub use summary_recording::{execute, execute_from_api};
pub use types::{
    ConfirmFlags, ConfirmationKind, GeneratorUpdateFields, InstrumentFields, LibraryKind,
    OperationClass, OperationError, OverrideField, PresetFields, RegenLane, RegenOverrides,
    ToneFields, require_confirmation,
};
pub use validate::{validate_file_name, validate_pattern_name};

#[cfg(test)]
mod tests;
