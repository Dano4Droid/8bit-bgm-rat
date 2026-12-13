//! Shared widgets: a table, a single-line text field and a confirm dialog.
//!
//! Later tickets render lists, name fields and confirmations through these so every
//! page speaks the same keys and looks the same.

mod confirm;
mod table;
mod text_field;

pub use confirm::{Confirm, ConfirmOutcome, centered};
pub use table::{Column, Table, row_at};
pub use text_field::{NAME_MAX_CHARS, TextField, TextFieldOutcome};
