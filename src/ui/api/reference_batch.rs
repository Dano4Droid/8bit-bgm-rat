//! The generated-reference entry for `apply_ops`, kept in its own module so
//! the batch operation's guidance does not grow the shared tables.

use super::reference::OperationSpec;

/// Every operation the batch family adds to the reference.
pub const BATCH_OPERATIONS: &[OperationSpec] = &[OperationSpec {
    name: "apply_ops",
    description: "Run an ordered list of document-mutation operations as one atomic \
        batch. `ops` is a non-empty array of {\"op\": <name>, \"payload\": <object>} \
        entries (payload optional, defaults to {}). Allowed entries are document \
        mutations only: reads, playback/app-state operations, file/session operations, \
        undo, redo and nested apply_ops are rejected. Every entry is parsed and \
        class-checked before anything executes; a parse failure answers \
        validation_failed naming the 0-based entry as `op <i> (<name>): <reason>`. \
        The batch runs on an isolated copy of the song, so a failure at any entry \
        leaves the live app untouched and answers the failing operation's code with \
        `op <i> (<name>) failed: <message>`. A batch whose final song differs from \
        the pre-batch song commits with exactly one undo snapshot and one dirty mark \
        (a changed batch stops any running Song/Tracker transport); an all-no-op \
        batch takes no snapshot and changes nothing. Inner results keep their normal \
        shapes, including `changed: false`; applied counts executed entries.",
    request_example: r#"{"ops": [{"op": "rename_pattern", "payload": {"pattern_id": 1, "name": "Lead"}}, {"op": "set_play_range", "payload": {"play_start": 0, "play_end": 3}}]}"#,
    response_example: r#"{"applied": 2, "results": [{"pattern_id": 1, "previous_name": "Pattern 1", "name": "Lead", "changed": true, "summary": "Renamed pattern \"Lead\""}, {"play_start": 0, "play_end": 3, "changed": true, "summary": "Set play range 0-3"}], "summary": "Applied 2 operations"}"#,
}];
