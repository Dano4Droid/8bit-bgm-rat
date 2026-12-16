//! The agent API CLI delivery contract: the canonical Python module
//! under `docs/api/` compiled into the binary, and the fourth
//! environment variable the chat runner injects (the endpoint's
//! [`super::ApiEndpoint::environment`] keeps its three pairs because
//! the run directory does not exist when the endpoint is built).

/// Environment variable carrying the materialized CLI script's
/// absolute path for one chat run; injected by the runner, never by
/// the endpoint.
pub const ENV_API_CLI: &str = "BGMRAT_API_CLI";

/// The canonical single-file Python CLI, byte-identical on every run.
/// The runner writes it to `<run dir>/bgmrat_api.py` per chat run.
pub const API_CLI_SOURCE: &str = include_str!("../../../docs/api/bgmrat_api.py");

/// Extract the operation names declared by the module's single-line
/// `READ_OPS = (...)` literal. The narrow text match is deliberate:
/// the literal's shape is fixed by the Python AST test, and this is
/// the other half of the drift guard (each extracted name must be a
/// real API operation; see the cli tests).
#[cfg(test)]
pub(crate) fn read_ops_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("READ_OPS = (") else {
            continue;
        };
        let body = rest.strip_suffix(")").unwrap_or(rest);
        let mut chars = body.chars();
        while let Some(ch) = chars.next() {
            if ch == '"' {
                let name: String = chars.by_ref().take_while(|c| *c != '"').collect();
                names.push(name);
            }
        }
    }
    names
}
