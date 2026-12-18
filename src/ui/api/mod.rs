//! The app-owned localhost HTTPS operation API (ticket 03): a blocking TLS
//! server thread in front of the shared operation layer, with per-launch
//! certificate + bearer token and sequential execution on the UI thread.
//! Chat activation (later tickets) starts it lazily via `App::start_api`
//! and passes `ApiEndpoint::environment()` to the omp child.

mod app;
mod certificates;
mod cli;
mod dispatch;
mod fields;
mod parse;
mod parse_app;
mod parse_batch;
mod parse_generator;
mod parse_library;
mod parse_regeneration;
mod reference;
mod reference_app;
mod reference_batch;
mod reference_library;
mod request;
mod results;
mod results_analysis;
mod results_app;
mod results_library;
mod server;
mod wire;

pub use cli::{API_CLI_SOURCE, ENV_API_CLI};
pub use dispatch::ApiRejection;
pub use reference::{OPERATIONS, OperationSpec, operation_names, operation_reference};
pub use server::{ApiEndpoint, ApiError, ApiServer, ENV_API_CACERT, ENV_API_TOKEN, ENV_API_URL};

#[cfg(test)]
mod tests;
