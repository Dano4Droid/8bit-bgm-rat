//! The shared operation layer: typed requests, outputs and errors that the UI
//! handlers and the (ticket 03) HTTPS API both execute through [`execute`].
//!
//! Classification (see [`OperationClass`]) decides the rules: reads are
//! side-effect free, document mutations keep the existing per-operation
//! undo/dirty semantics and produce a summary, and file operations require
//! confirm flags instead of dialogs. UI-only view state stays in handlers.

mod execute;
mod file_ops;
mod types;
mod validate;

pub use execute::execute;
pub use types::{
    ConfirmFlags, ConfirmationKind, OperationClass, OperationError, OperationOutput,
    OperationRequest, require_confirmation,
};
pub use validate::{validate_file_name, validate_pattern_name};

#[cfg(test)]
mod tests;
