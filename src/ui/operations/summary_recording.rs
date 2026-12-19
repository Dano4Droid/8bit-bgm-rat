//! Origin-tracked operation execution and chat history summaries.
//!
//! UI handlers call [`execute`] and the HTTPS API drain calls
//! [`execute_from_api`]; both dispatch through the same inner operation
//! layer. Only an API-originated document, file or export mutation that
//! succeeds while a chat run is active and bound to the open song
//! records one summary from [`OperationOutput::summary`] — never from
//! the model. Reads, app-state operations, manual UI edits, undo and
//! failed or refused calls record nothing.
//!
//! Active-changing file operations rebind (or move/remove/reset) the
//! chat sidecar synchronously inside the operation, so the wrapper
//! snapshots the pre-operation binding, history and session state
//! first and reconciles after success: the summary lands in the
//! pre-operation bound sidecar with that song's session fields
//! exactly as recording it before the operation would have left
//! them, without polluting history on failure.

use super::super::app::App;
use super::super::chat::session::SessionState;
use super::super::chat::state::HistoryEntry;
use super::execute::execute_inner;
use super::outputs::OperationOutput;
use super::outputs_file::FileOutput;
use super::requests::OperationRequest;
use super::types::{OperationClass, OperationError, OperationOrigin};

/// Execute an operation from a UI handler, a test, or any other manual
/// origin. Manual mutations never record chat history summaries, even
/// while an agent run is active.
pub fn execute(
    app: &mut App,
    request: OperationRequest,
) -> Result<OperationOutput, OperationError> {
    execute_tracked(app, request, OperationOrigin::Ui)
}

/// Execute an operation received through the HTTPS API drain. A
/// successful document, file or export mutation executed while a chat
/// run is bound to the open song appends its operation-layer summary to
/// the bound sidecar and the live transcript.
pub fn execute_from_api(
    app: &mut App,
    request: OperationRequest,
) -> Result<OperationOutput, OperationError> {
    if app.sfx.is_some() {
        // Single-document mode: every song/app operation (including a whole
        // batch) is rejected uniformly, mutating nothing.
        return Err(OperationError::NotFound {
            resource: "no song active (SFX mode)".to_owned(),
        });
    }
    execute_tracked(app, request, OperationOrigin::Api)
}

fn execute_tracked(
    app: &mut App,
    request: OperationRequest,
    origin: OperationOrigin,
) -> Result<OperationOutput, OperationError> {
    let snapshot = SummarySnapshot::capture(app, origin, &request);
    let result = execute_inner(app, request);
    // The centralized latest-generation-warnings recording point: every
    // successful warning-bearing result through either execution origin
    // replaces the section, so GUI handlers and API-drained execution
    // cannot diverge. Batch inner results record on the transaction and
    // replay onto the live app through the batch's follow-up pass.
    if let Ok(output) = &result {
        app.record_latest_generation(output);
    }
    record_summary(app, snapshot, &result);
    result
}

/// The pre-operation binding a summary must be reconciled against.
/// Captured only for API-originated mutations during an active run
/// bound to the open song; `None` means the call records nothing.
struct SummarySnapshot {
    bound_filename: String,
    history: Vec<HistoryEntry>,
    /// The bound conversation's session state before the operation:
    /// appended summaries to the previous song's sidecar write these
    /// fields verbatim, never the live binding's after the rebind.
    session: SessionState,
    /// The bound sidecar was malformed before the operation: its bytes
    /// are preserved until Clear chat and never overwritten by an append.
    preserve_sidecar: bool,
}

impl SummarySnapshot {
    fn capture(app: &App, origin: OperationOrigin, request: &OperationRequest) -> Option<Self> {
        if origin != OperationOrigin::Api {
            return None;
        }
        if !matches!(
            request.classification(),
            OperationClass::DocumentMutation | OperationClass::FileOperation
        ) {
            return None;
        }
        if !app.chat.run.is_running() {
            return None;
        }
        let bound_filename = app.chat.bound_filename.clone()?;
        if app.filename.as_deref() != Some(bound_filename.as_str()) {
            return None;
        }
        // Only the rebinding branches consume the snapshot history;
        // cloning it for every document mutation would be wasted work.
        let history = if matches!(
            request,
            OperationRequest::OpenSong { .. }
                | OperationRequest::NewSong { .. }
                | OperationRequest::SaveSongAs { .. }
        ) {
            app.chat.history.clone()
        } else {
            Vec::new()
        };
        Some(Self {
            bound_filename,
            history,
            session: app.chat.session.clone(),
            preserve_sidecar: app.chat.sidecar_error.is_some(),
        })
    }
}

/// Record the summary of one successful API mutation, honouring the
/// pre-operation sidecar for operations that already rebound, moved,
/// reset or removed it inside the operation layer.
fn record_summary(
    app: &mut App,
    snapshot: Option<SummarySnapshot>,
    result: &Result<OperationOutput, OperationError>,
) {
    let Some(snapshot) = snapshot else {
        return;
    };
    let Ok(output) = result else {
        return;
    };
    let Some(summary) = output.summary() else {
        return;
    };
    match output {
        // The pre-operation sidecar was removed with the song and the
        // binding cleared: recording the summary before the operation
        // and deleting the file would leave exactly this state.
        OperationOutput::File(FileOutput::SongDeleted { was_open: true, .. }) => {}
        // Save As onto another existing file reset the target's sidecar
        // and rebound fresh inside the operation; the summary belongs
        // to the old song, whose sidecar file was left untouched. A
        // carried brand-new Save As (carried: true) falls through to
        // the live recording below instead, into the carried target.
        OperationOutput::File(FileOutput::SongSavedAs {
            previous_name: Some(previous),
            name,
            carried: false,
        }) if !previous.eq_ignore_ascii_case(name)
            && previous.eq_ignore_ascii_case(&snapshot.bound_filename) =>
        {
            append_to_previous(app, snapshot, summary);
        }
        // Open/New rebound to another (or no) song inside the operation;
        // the summary belongs to the pre-operation bound sidecar, which
        // the rebind left untouched on disk. Reopening the bound song
        // itself falls through to the live recording below.
        OperationOutput::File(FileOutput::SongOpened { .. })
        | OperationOutput::File(FileOutput::SongCreated)
            if binding_moved_away(app, &snapshot) =>
        {
            append_to_previous(app, snapshot, summary);
        }
        // Everything else kept the binding (or, for rename-open, moved
        // the sidecar with its in-memory history intact): record live.
        _ => super::super::chat::history::record_operation_summary(app, summary),
    }
}

fn binding_moved_away(app: &App, snapshot: &SummarySnapshot) -> bool {
    match &app.chat.bound_filename {
        Some(current) => !current.eq_ignore_ascii_case(&snapshot.bound_filename),
        None => true,
    }
}

/// Append the summary to the pre-operation bound song's sidecar file
/// from the snapshot. A malformed pre-operation sidecar keeps its bytes.
fn append_to_previous(app: &mut App, snapshot: SummarySnapshot, summary: String) {
    let SummarySnapshot {
        bound_filename,
        history,
        session,
        preserve_sidecar,
    } = snapshot;
    super::super::chat::history::append_operation_to_sidecar(
        app,
        &bound_filename,
        history,
        summary,
        &session,
        preserve_sidecar,
    );
}
