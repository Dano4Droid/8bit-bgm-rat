//! Per-song chat history sidecar: the on-disk store behind the Chat tab.
//!
//! One optional plain UTF-8 JSON file per song, beside the song file with
//! the same stem and the `.bgmrat-chat` extension. Schema version 1:
//!
//! ```json
//! {"version": 1, "omp_session_id": "<uuid>", "session_disabled": false,
//!  "entries": [
//!   {"kind": "prompt", "text": "...", "timestamp": "2026-12-16T00:00:00Z"},
//!   {"kind": "operation", "summary": "...", "timestamp": "...Z"},
//!   {"kind": "reply", "text": "...", "timestamp": "...Z"}
//! ]}
//! ```
//!
//! The two session fields are optional for backward compatibility: a
//! missing `omp_session_id` loads as a fresh UUID in memory and a
//! missing `session_disabled` means enabled, while a present invalid
//! id or a non-boolean disabled flag makes the whole sidecar malformed.
//!
//! The app is the sole writer (this module's `save`/`remove`/`move_sidecar`
//! are its only call sites); an agent run only reads the file. Writes go
//! through the storage layer's atomic temp+rename path, so a crash never
//! truncates history. A missing file is a fresh conversation; anything
//! that does not match the schema is malformed — reported to the user
//! and never overwritten by a load. Unknown extra fields are ignored so
//! the format can grow within version 1; the version, entry kinds,
//! payloads and timestamps are enforced exactly.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::session::{SessionState, is_canonical_uuid};
use super::state::{HistoryEntry, HistoryKind};
use super::timestamp::parse_timestamp;
use crate::storage::atomic;

/// Extension of the per-song chat history sidecar (song stem plus this).
const SIDECAR_EXTENSION: &str = "bgmrat-chat";
/// The only sidecar schema version this build reads and writes.
const SCHEMA_VERSION: u64 = 1;

/// A sidecar write/move failure, with the filesystem context the tab and
/// status line show. Loads distinguish outcomes via [`LoadOutcome`]
/// instead, so nothing here can be mistaken for a malformed file.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SidecarError {
    #[error("{message}")]
    Io { message: String },
}

impl SidecarError {
    fn io(message: String) -> Self {
        Self::Io { message }
    }
}

/// The result of a sidecar mutation.
pub(crate) type SidecarResult<T> = Result<T, SidecarError>;

/// The sidecar path for the song named `name` in `directory`.
pub(crate) fn sidecar_path(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{name}.{SIDECAR_EXTENSION}"))
}

/// Whether a sidecar file (valid or malformed) exists for `name`. An
/// unanswerable stat counts as present: Clear chat must confirm (and
/// surface any removal failure) rather than silently skip the reset.
pub(crate) fn exists(directory: &Path, name: &str) -> bool {
    match fs::metadata(sidecar_path(directory, name)) {
        Ok(_) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        // Unanswerable stat counts as present (see doc comment).
        Err(_) => true,
    }
}

/// A valid sidecar's contents: its history plus its committed session
/// state (fresh/enabled defaults already applied for missing fields).
#[derive(Debug)]
pub(crate) struct LoadedSidecar {
    pub entries: Vec<HistoryEntry>,
    pub session: SessionState,
}

/// What a load found: no file, a valid history, or a malformed file whose
/// bytes must be preserved until the user clears the chat.
#[derive(Debug)]
pub(crate) enum LoadOutcome {
    Missing,
    Loaded(LoadedSidecar),
    Malformed(String),
}

/// Load the sidecar for `name`. Never writes: a malformed file comes back
/// as `Malformed` with its bytes untouched.
pub(crate) fn load(directory: &Path, name: &str) -> LoadOutcome {
    let path = sidecar_path(directory, name);
    match fs::read_to_string(&path) {
        Ok(text) => match parse(&text) {
            Ok(loaded) => LoadOutcome::Loaded(loaded),
            Err(message) => LoadOutcome::Malformed(message),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => LoadOutcome::Missing,
        Err(error) => LoadOutcome::Malformed(format!(
            "cannot read chat history {}: {error}",
            path.display()
        )),
    }
}

/// Save the whole history for `name` atomically (temp file + rename),
/// serializing the given committed session state alongside the entries.
pub(crate) fn save(
    directory: &Path,
    name: &str,
    entries: &[HistoryEntry],
    session: &SessionState,
) -> SidecarResult<()> {
    let path = sidecar_path(directory, name);
    let text = serde_json::to_string_pretty(&to_json(entries, session))
        .map_err(|error| SidecarError::io(format!("cannot serialize chat history: {error}")))?;
    atomic::write(&path, text.as_bytes()).map_err(|error| {
        SidecarError::io(format!(
            "cannot save chat history {}: {error}",
            path.display()
        ))
    })
}

/// Remove the sidecar for `name` (Clear chat, delete, Save As reset).
/// A missing file is already reset, so `Ok`.
pub(crate) fn remove(directory: &Path, name: &str) -> SidecarResult<()> {
    let path = sidecar_path(directory, name);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(SidecarError::io(format!(
            "cannot remove chat history {}: {error}",
            path.display()
        ))),
    }
}

/// Move the sidecar of `from` onto `to` (song rename). A stale sidecar at
/// the target never survives: when the source has one it replaces the
/// target's, otherwise the target's is removed so it cannot resurrect as
/// the renamed song's history. A case-only rename names the same file on
/// the case-insensitive workspace filesystem, so moving is a no-op there.
pub(crate) fn move_sidecar(directory: &Path, from: &str, to: &str) -> SidecarResult<()> {
    if from.to_lowercase() == to.to_lowercase() {
        return Ok(());
    }
    let source = sidecar_path(directory, from);
    let target = sidecar_path(directory, to);
    match path_exists(&source) {
        Ok(true) => {
            if path_exists(&target)? {
                remove(directory, to)?;
            }
            fs::rename(&source, &target).map_err(|error| {
                SidecarError::io(format!(
                    "cannot move chat history {} to {}: {error}",
                    source.display(),
                    target.display()
                ))
            })
        }
        Ok(false) => remove(directory, to),
        Err(error) => Err(error),
    }
}

fn path_exists(path: &Path) -> SidecarResult<bool> {
    match fs::metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(SidecarError::io(format!(
            "cannot inspect chat history {}: {error}",
            path.display()
        ))),
    }
}

/// The payload field an entry kind carries: `text` for prompts and
/// replies, `summary` for operations.
fn payload_key(kind: HistoryKind) -> &'static str {
    match kind {
        HistoryKind::Operation => "summary",
        HistoryKind::Prompt | HistoryKind::Reply => "text",
    }
}

fn to_json(entries: &[HistoryEntry], session: &SessionState) -> Value {
    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "kind": entry.kind.name(),
                payload_key(entry.kind): entry.text,
                "timestamp": entry.timestamp,
            })
        })
        .collect();
    json!({
        "version": SCHEMA_VERSION,
        "omp_session_id": session.id,
        "session_disabled": session.disabled,
        "entries": entries,
    })
}

/// Validate the optional session fields. Missing means defaults (fresh
/// UUID in memory, enabled); a present invalid id or non-boolean flag
/// makes the whole sidecar malformed.
fn parse_session(object: &serde_json::Map<String, Value>) -> Result<SessionState, String> {
    let id = match object.get("omp_session_id") {
        None => super::session::generate_id(),
        Some(value) => match value.as_str() {
            Some(text) if is_canonical_uuid(text) => text.to_owned(),
            _ => {
                return Err(
                    "sidecar \"omp_session_id\" must be a canonical lowercase UUID".to_owned(),
                );
            }
        },
    };
    let disabled = match object.get("session_disabled") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "sidecar \"session_disabled\" must be a boolean".to_owned())?,
    };
    Ok(SessionState { id, disabled })
}

/// Parse and validate one sidecar document. The version, entry kinds,
/// payloads and timestamps must match schema version 1 exactly; unknown
/// extra fields are ignored so the format can grow within the version.
fn parse(text: &str) -> Result<LoadedSidecar, String> {
    let root: Value =
        serde_json::from_str(text).map_err(|error| format!("not valid JSON: {error}"))?;
    let object = root
        .as_object()
        .ok_or_else(|| "sidecar root must be a JSON object".to_owned())?;
    let version = object
        .get("version")
        .ok_or_else(|| "sidecar is missing \"version\"".to_owned())?;
    if !version.is_u64() || version.as_u64() != Some(SCHEMA_VERSION) {
        return Err(format!(
            "unsupported sidecar version {version} (expected {SCHEMA_VERSION})"
        ));
    }
    let session = parse_session(object)?;
    let entries = object
        .get("entries")
        .ok_or_else(|| "sidecar is missing \"entries\"".to_owned())?
        .as_array()
        .ok_or_else(|| "sidecar \"entries\" must be an array".to_owned())?;
    let entries = entries
        .iter()
        .map(parse_entry)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(LoadedSidecar { entries, session })
}

fn parse_entry(value: &Value) -> Result<HistoryEntry, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "history entry must be a JSON object".to_owned())?;
    let kind = match object.get("kind").and_then(Value::as_str) {
        Some("prompt") => HistoryKind::Prompt,
        Some("operation") => HistoryKind::Operation,
        Some("reply") => HistoryKind::Reply,
        _ => return Err("history entry has a missing or unknown \"kind\"".to_owned()),
    };
    let payload_key = payload_key(kind);
    let text = object
        .get(payload_key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| format!("history entry is missing a non-empty \"{payload_key}\""))?
        .to_owned();
    let timestamp = object
        .get("timestamp")
        .and_then(Value::as_str)
        .filter(|text| parse_timestamp(text).is_some())
        .ok_or_else(|| "history entry has a missing or invalid \"timestamp\"".to_owned())?
        .to_owned();
    Ok(HistoryEntry {
        kind,
        text,
        timestamp,
    })
}

#[cfg(test)]
mod tests;
