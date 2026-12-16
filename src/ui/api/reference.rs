//! The generated operation reference: the authoritative, embeddable text a
//! chat run's system addendum carries (ticket 11). It is a pure function of
//! the implemented-operation table below — later tickets extend the table as
//! they migrate families, and the tests pin the table to dispatch.

/// One implemented operation in the reference table.
pub struct OperationSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub request_example: &'static str,
    pub response_example: &'static str,
}

/// Every operation the API dispatches today. This table and `dispatch`
/// must agree; `tests::reference` cross-checks both directions.
pub const OPERATIONS: &[OperationSpec] = &[
    OperationSpec {
        name: "list_songs",
        description: "List every song file in the workspace with its table metadata \
            (name, title, bpm, bars, patterns, modified_unix_seconds). Read-only.",
        request_example: "{}",
        response_example: r#"{"songs": [{"name": "anthem", "title": "Anthem", "bpm": 140, "bars": 16, "patterns": 4, "modified_unix_seconds": 1790000000}]}"#,
    },
    OperationSpec {
        name: "rename_pattern",
        description: "Rename one pool pattern by id. Takes one undo snapshot and marks \
            the song dirty, exactly like the Song page prompt; renaming to the current \
            name is a no-op (changed: false, no snapshot, no summary).",
        request_example: r#"{"pattern_id": 1, "name": "Lead"}"#,
        response_example: r#"{"pattern_id": 1, "previous_name": "Pattern 1", "name": "Lead", "changed": true, "summary": "Renamed pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "new_song",
        description: "Replace the open song with a fresh untitled song. Over a \
            dirty song the call needs \"discard\": true, otherwise it answers \
            confirmation_needed and changes nothing. The new song has no \
            saved-file binding (filename: null).",
        request_example: r#"{"discard": true}"#,
        response_example: r#"{"filename": null, "summary": "Created a new song"}"#,
    },
    OperationSpec {
        name: "open_song",
        description: "Open the named song file as the live document and bind \
            to it. Over a dirty song the call needs \"discard\": true, \
            otherwise confirmation_needed; a missing file answers not_found \
            and a corrupt one io_error, leaving the open document untouched. \
            Names with separators or traversal answer validation_failed.",
        request_example: r#"{"name": "anthem", "discard": true}"#,
        response_example: r#"{"name": "anthem", "filename": "anthem", "summary": "Opened song \"anthem\""}"#,
    },
    OperationSpec {
        name: "save_song",
        description: "Save the open song to its bound filename with the same \
            atomic write as the UI Save, clearing the dirty flag. An \
            untitled song answers validation_failed: give it a name with \
            save_song_as first.",
        request_example: "{}",
        response_example: r#"{"name": "anthem", "filename": "anthem", "summary": "Saved song \"anthem\""}"#,
    },
    OperationSpec {
        name: "save_song_as",
        description: "Save the open song under a new name and bind to it. \
            Onto an existing file other than the bound name the call needs \
            \"overwrite\": true, otherwise confirmation_needed and nothing \
            changes; the write is atomic (temp file plus rename).",
        request_example: r#"{"name": "anthem2", "overwrite": true}"#,
        response_example: r#"{"previous_name": "anthem", "name": "anthem2", "filename": "anthem2", "summary": "Saved song as \"anthem2\""}"#,
    },
    OperationSpec {
        name: "rename_song",
        description: "Rename the song file \"name\" to \"new_name\". Renaming \
            the open song moves its binding; the document and dirty flag are \
            untouched. Onto an existing target the call needs \
            \"overwrite\": true, otherwise confirmation_needed. Renaming to \
            the same name is a no-op (changed: false, no summary).",
        request_example: r#"{"name": "anthem", "new_name": "anthem2"}"#,
        response_example: r#"{"previous_name": "anthem", "name": "anthem2", "changed": true, "was_open": true, "summary": "Renamed song \"anthem\" to \"anthem2\""}"#,
    },
    OperationSpec {
        name: "delete_song",
        description: "Delete the named song file. Always needs \
            \"confirm\": true, otherwise confirmation_needed and nothing \
            changes. Deleting the open song clears its binding and leaves \
            the document open untitled and unsaved (was_open: true).",
        request_example: r#"{"name": "anthem", "confirm": true}"#,
        response_example: r#"{"name": "anthem", "was_open": false, "summary": "Deleted song \"anthem\""}"#,
    },
    OperationSpec {
        name: "delete_pattern",
        description: "Delete one pool pattern and its arrangement slots. When the \
            pattern is still referenced by the arrangement the call needs \
            \"confirm\": true, otherwise it answers confirmation_needed and \
            changes nothing.",
        request_example: r#"{"pattern_id": 1, "confirm": true}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "removed_slots": 2, "summary": "Deleted pattern \"Lead\" (2 arrangement slot(s))"}"#,
    },
];

/// The names of every operation the API dispatches, in reference order,
/// derived from the table so the two can never drift apart.
pub fn operation_names() -> Vec<&'static str> {
    OPERATIONS.iter().map(|spec| spec.name).collect()
}

const ERROR_TABLE: &str = "\
| HTTP | code | meaning |\n\
| 400 | validation_failed | malformed JSON or payload, bad request line |\n\
| 401 | unauthorized | missing or wrong bearer token |\n\
| 403 | forbidden | Host/Origin guard rejection |\n\
| 404 | unknown_operation | no such operation name |\n\
| 404 | not_found | path is not /op/<operation>, or the named resource does not exist |\n\
| 405 | method_not_allowed | only POST is accepted |\n\
| 409 | confirmation_needed | a destructive call lacked its confirm flag; nothing changed |\n\
| 413 | payload_too_large | body over the 1048576-byte (1 MiB) cap |\n\
| 431 | headers_too_large | header block over 16 KiB |\n\
| 500 | io_error | the workspace or dispatcher failed |\n";

/// Build the full operation reference text for one run addendum.
pub fn operation_reference() -> String {
    let mut out = String::new();
    out.push_str("# BGMrat operation API reference (generated)\n\n");
    out.push_str(
        "The app serves a localhost HTTPS API. Per launch it binds an ephemeral\n\
         127.0.0.1 port and generates a self-signed certificate plus a bearer token.\n\
         The facts arrive through environment variables:\n\n\
         - BGMRAT_API_URL — base URL, e.g. https://127.0.0.1:51234\n\
         - BGMRAT_API_TOKEN — the bearer token every request must present\n\
         - BGMRAT_API_CACERT — path to the launch's PEM certificate for curl --cacert\n\n\
         Rules: POST only, one request per connection (Connection: close), JSON object\n\
         bodies capped at 1048576 bytes (1 MiB), requests execute one at a time on the\n\
         app's UI thread. Present `Authorization: Bearer <token>` on every call; the\n\
         token is the real control (prefer --cacert; -k is only a loopback fallback).\n\
         Song files are gzip-compressed: never edit them directly, use this API.\n\n",
    );
    out.push_str(
        "Example call (bash/curl):\n\n\
         curl --cacert \"$BGMRAT_API_CACERT\" \\\n\
           -H \"Authorization: Bearer $BGMRAT_API_TOKEN\" \\\n\
           -H \"Content-Type: application/json\" \\\n\
           --data-binary '{\"pattern_id\": 1, \"name\": \"Lead\"}' \\\n\
           \"$BGMRAT_API_URL/op/rename_pattern\"\n\n",
    );
    out.push_str(
        "Envelope: success is HTTP 200 with {\"ok\": true, \"result\": {...}}; failure is\n\
         {\"ok\": false, \"error\": {\"code\": \"...\", \"message\": \"...\"}} with the HTTP\n\
         status from this table:\n\n",
    );
    out.push_str(ERROR_TABLE);
    out.push_str("\nOperations (POST /op/<operation>):\n");
    for spec in OPERATIONS {
        out.push_str(&format!(
            "\n## {}\n\n{}\n\nRequest JSON:\n\n{}\n\nResult JSON:\n\n{}\n",
            spec.name, spec.description, spec.request_example, spec.response_example
        ));
    }
    out
}
