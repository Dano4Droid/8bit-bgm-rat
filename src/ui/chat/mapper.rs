//! Pure NDJSON -> [`ChatEvent`] mapping for headless omp `--mode json`
//! output (fixture shapes from ticket 01, omp 19.7.0).
//!
//! The mapper is tolerant by contract: malformed lines, unknown event
//! types and missing optional fields are dropped, never errors. Live
//! text/thinking deltas are forwarded keyed by
//! `assistantMessageEvent.type` + `contentIndex` within the current
//! assistant message; an assistant `message_end` emits the reply (full
//! text from the message content, empty when only deltas carry it) plus
//! that frame's usage — the `message_start` placeholder usage/stop
//! reason are never read. Tool start/end become live activity only.
//! A nonterminal `agent_end` (`isTerminal: false`) is skipped; the
//! terminal frame completes the run (duration/turns are derived by the
//! UI from wall time and the count of emitted `MessageEnd` events).

use std::collections::HashMap;

use serde_json::Value;

use super::runner::ChatEvent;
use super::state::UsageTotals;

/// Maximum characters kept in one tool activity detail line.
const DETAIL_MAX_CHARS: usize = 120;

/// Stateful line mapper for one omp run's stdout stream.
pub(crate) struct OmpMapper {
    /// Accumulated delta text per (kind, contentIndex) of the current
    /// assistant message; `0` = text, `1` = thinking.
    buffers: HashMap<(u8, i64), String>,
}

impl Default for OmpMapper {
    fn default() -> Self {
        Self::new()
    }
}

impl OmpMapper {
    pub(crate) fn new() -> Self {
        Self {
            buffers: HashMap::new(),
        }
    }

    /// Map one stdout line; malformed or unknown lines yield no events.
    pub(crate) fn feed_line(&mut self, line: &str) -> Vec<ChatEvent> {
        let line = line.trim();
        if line.is_empty() {
            return Vec::new();
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let Some(kind) = value.get("type").and_then(Value::as_str) else {
            return Vec::new();
        };
        match kind {
            "message_start" => {
                // contentIndex resets per message; the start frame's
                // placeholder usage/stopReason are never consumed.
                self.buffers.clear();
                Vec::new()
            }
            "message_update" => self.map_update(&value),
            "message_end" => self.map_message_end(&value),
            "tool_execution_start" => {
                let name = text_field(&value, "toolName").unwrap_or_else(|| "tool".into());
                let detail = value.get("args").map(summarize_value).unwrap_or_default();
                vec![ChatEvent::ToolStart { name, detail }]
            }
            "tool_execution_end" => vec![self.map_tool_end(&value)],
            "agent_end" => {
                if value.get("isTerminal").and_then(Value::as_bool) == Some(false) {
                    return Vec::new();
                }
                vec![ChatEvent::AgentEnd]
            }
            _ => Vec::new(),
        }
    }

    fn map_update(&mut self, value: &Value) -> Vec<ChatEvent> {
        let Some(event) = value.get("assistantMessageEvent") else {
            return Vec::new();
        };
        let Some(kind) = event.get("type").and_then(Value::as_str) else {
            return Vec::new();
        };
        let index = event
            .get("contentIndex")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        match kind {
            "text_delta" | "thinking_delta" => {
                let Some(delta) = event.get("delta").and_then(Value::as_str) else {
                    return Vec::new();
                };
                let key = (kind_key(kind), index);
                self.buffers.entry(key).or_default().push_str(delta);
                if key.0 == 0 {
                    vec![ChatEvent::TextDelta(delta.to_owned())]
                } else {
                    vec![ChatEvent::ThinkingDelta(delta.to_owned())]
                }
            }
            "text_end" | "thinking_end" => {
                let Some(content) = event.get("content").and_then(Value::as_str) else {
                    return Vec::new();
                };
                let key = (kind_key(kind), index);
                // Reconcile: when no deltas arrived for this block, emit
                // the full content once so the live buffer still fills.
                let buffered = self.buffers.get(&key).cloned().unwrap_or_default();
                self.buffers.insert(key, content.to_owned());
                if !buffered.is_empty() || content.is_empty() {
                    return Vec::new();
                }
                if key.0 == 0 {
                    vec![ChatEvent::TextDelta(content.to_owned())]
                } else {
                    vec![ChatEvent::ThinkingDelta(content.to_owned())]
                }
            }
            _ => Vec::new(),
        }
    }

    fn map_message_end(&mut self, value: &Value) -> Vec<ChatEvent> {
        let Some(message) = value.get("message") else {
            return Vec::new();
        };
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            return Vec::new();
        }
        self.buffers.clear();
        if message.get("stopReason").and_then(Value::as_str) == Some("error") {
            // The error frame's usage still counts toward the run
            // totals (summed across assistant message_ends only).
            let mut events = Vec::new();
            if let Some(usage) = message.get("usage") {
                events.push(ChatEvent::Usage(parse_usage(usage)));
            }
            events.push(ChatEvent::Error(error_message(message)));
            return events;
        }
        let mut events = Vec::new();
        if let Some(usage) = message.get("usage") {
            events.push(ChatEvent::Usage(parse_usage(usage)));
        }
        events.push(ChatEvent::MessageEnd {
            text: content_text(message),
        });
        events
    }

    fn map_tool_end(&self, value: &Value) -> ChatEvent {
        let name = text_field(value, "toolName").unwrap_or_else(|| "tool".into());
        let result = value.get("result");
        let detail = result.map(summarize_result).unwrap_or_default();
        let is_error = value.get("isError").and_then(Value::as_bool) == Some(true)
            || result
                .and_then(|result| result.get("isError"))
                .and_then(Value::as_bool)
                == Some(true);
        ChatEvent::ToolEnd {
            name,
            detail,
            is_error,
        }
    }
}

fn kind_key(kind: &str) -> u8 {
    if kind.starts_with("thinking") { 1 } else { 0 }
}

fn text_field(value: &Value, field: &str) -> Option<String> {
    value.get(field).and_then(Value::as_str).map(str::to_owned)
}

/// Concatenated `text` blocks of an assistant message (its reply draft
/// before deltas are considered; empty when it only called tools).
fn content_text(message: &Value) -> String {
    let Some(blocks) = message.get("content").and_then(Value::as_array) else {
        return String::new();
    };
    let mut text = String::new();
    for block in blocks {
        if block.get("type").and_then(Value::as_str) == Some("text")
            && let Some(part) = block.get("text").and_then(Value::as_str)
        {
            text.push_str(part);
        }
    }
    text
}

/// The human message behind an error `stopReason`: a structured
/// `error.message`, a string `error`, or the message's own text.
fn error_message(message: &Value) -> String {
    if let Some(error) = message.get("error") {
        if let Some(text) = error.as_str()
            && !text.trim().is_empty()
        {
            return text.to_owned();
        }
        if let Some(text) = error.get("message").and_then(Value::as_str)
            && !text.trim().is_empty()
        {
            return text.to_owned();
        }
    }
    let text = content_text(message);
    if !text.trim().is_empty() {
        return format!("omp reported an error: {}", text.trim());
    }
    "omp reported an error".to_owned()
}

/// Usage of one assistant `message_end`; absent fields count as zero.
fn parse_usage(usage: &Value) -> UsageTotals {
    UsageTotals {
        input: count_field(usage, "input"),
        output: count_field(usage, "output"),
        total_tokens: count_field(usage, "totalTokens"),
        cost_total: usage
            .get("cost")
            .and_then(|cost| cost.get("total"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    }
}

fn count_field(value: &Value, field: &str) -> u64 {
    let raw = value.get(field);
    raw.and_then(Value::as_u64)
        .or_else(|| {
            raw.and_then(Value::as_f64)
                .map(|number| number.round() as u64)
        })
        .unwrap_or(0)
}

/// One-line detail for a tool call's arguments: the `command` of a bash
/// call verbatim, otherwise compact JSON, truncated.
fn summarize_value(value: &Value) -> String {
    if let Some(command) = value.get("command").and_then(Value::as_str) {
        return truncate_one_line(command, DETAIL_MAX_CHARS);
    }
    truncate_one_line(&value.to_string(), DETAIL_MAX_CHARS)
}

/// One-line detail for a tool result: its content texts joined, other
/// result shapes as compact JSON, truncated.
fn summarize_result(result: &Value) -> String {
    if let Some(blocks) = result.get("content").and_then(Value::as_array) {
        let mut text = String::new();
        for block in blocks {
            if let Some(part) = block.get("text").and_then(Value::as_str) {
                text.push_str(part);
            }
        }
        if !text.trim().is_empty() {
            return truncate_one_line(&text, DETAIL_MAX_CHARS);
        }
    }
    truncate_one_line(&result.to_string(), DETAIL_MAX_CHARS)
}

/// Collapse whitespace runs to single spaces and cap the length.
fn truncate_one_line(text: &str, max_chars: usize) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    let cut: String = collapsed.chars().take(max_chars).collect();
    cut.trim_end().to_owned()
}

#[cfg(test)]
#[path = "mapper/tests.rs"]
mod tests;
