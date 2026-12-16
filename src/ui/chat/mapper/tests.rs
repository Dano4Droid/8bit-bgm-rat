//! Mapper fixture tests: the real omp 19.7.0 NDJSON capture mapped
//! end-to-end, plus synthetic malformed/nonterminal/error shapes.

use super::*;
use crate::ui::chat::runner::ChatEvent;

const FIXTURE: &str = include_str!("../../../../tests/fixtures/omp-chat/run-tool-ndjson.jsonl");

fn map_fixture() -> Vec<ChatEvent> {
    let mut mapper = OmpMapper::new();
    let mut events = Vec::new();
    for line in FIXTURE.lines() {
        events.extend(mapper.feed_line(line));
    }
    events
}

#[test]
fn fixture_deltas_reproduce_text_thinking_and_tool_activity() {
    let events = map_fixture();
    let text: String = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::TextDelta(delta) => Some(delta.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        text,
        "`pwd` reports `C:\\Users\\dana_\\AppData\\Local\\Temp\\bgmrat-omp-spike`.\n\nListing: three files — `input.txt` (17 bytes, non-empty), `run1.ndjson` and `run1.stderr` (both empty), no subdirectories.\n\nDone."
    );
    let thinking: String = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::ThinkingDelta(delta) => Some(delta.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(thinking, "Report briefly, say done. No code changes.\n\n");

    assert!(events.iter().any(|event| matches!(
        event,
        ChatEvent::ToolStart { name, detail }
            if name == "bash" && detail == "pwd && ls -la"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        ChatEvent::ToolEnd { name, is_error: false, detail }
            if name == "bash" && detail.contains("bgmrat-omp-spike")
    )));
    // Exactly one terminal completion, and it is last.
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, ChatEvent::AgentEnd))
            .count(),
        1
    );
    assert!(matches!(events.last(), Some(ChatEvent::AgentEnd)));
}

#[test]
fn fixture_usage_sums_only_across_assistant_message_ends() {
    let events = map_fixture();
    let usages: Vec<&UsageTotals> = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::Usage(usage) => Some(usage),
            _ => None,
        })
        .collect();
    // Two assistant message_ends; the user/toolResult ends and the
    // zero placeholder usages on message_start contribute nothing.
    assert_eq!(usages.len(), 2, "{usages:?}");
    let mut total = UsageTotals::default();
    for usage in usages {
        total.add(*usage);
    }
    assert_eq!(total.input, 11_890);
    assert_eq!(total.output, 120);
    assert_eq!(total.total_tokens, 23_530);
    assert!((total.cost_total - 0.00189006).abs() < 1e-9, "{total:?}");

    // Replies: the tool-call message ends empty, the final carries text.
    let replies: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::MessageEnd { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0], "");
    assert!(replies[1].ends_with("Done."));
}

#[test]
fn malformed_unknown_and_nonterminal_lines_are_dropped() {
    let mut mapper = OmpMapper::new();
    for line in [
        "",
        "not json at all",
        "{}",
        "[]",
        "\"text\"",
        "{\"type\":\"something_new\",\"x\":1}",
        "{\"type\":\"tool_execution_update\",\"toolName\":\"bash\"}",
        "{\"type\":\"agent_end\",\"isTerminal\":false,\"yielded\":false}",
    ] {
        assert!(mapper.feed_line(line).is_empty(), "{line}");
    }
    let events = mapper.feed_line("{\"type\":\"agent_end\",\"isTerminal\":true}");
    assert_eq!(events, vec![ChatEvent::AgentEnd]);
}

#[test]
fn error_stop_reason_surfaces_as_error_event() {
    let mut mapper = OmpMapper::new();
    let line = "{\"type\":\"message_end\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"partial\"}],\"stopReason\":\"error\",\"error\":{\"message\":\"provider exploded\"},\"usage\":{\"input\":5,\"output\":1,\"totalTokens\":6,\"cost\":{\"total\":0.5}}}}";
    assert_eq!(
        mapper.feed_line(line),
        vec![
            ChatEvent::Usage(UsageTotals {
                input: 5,
                output: 1,
                total_tokens: 6,
                cost_total: 0.5,
            }),
            ChatEvent::Error("provider exploded".to_owned()),
        ]
    );
}

#[test]
fn text_end_without_deltas_emits_the_full_block_once() {
    let mut mapper = OmpMapper::new();
    let events = mapper.feed_line(
        "{\"type\":\"message_update\",\"assistantMessageEvent\":{\"type\":\"text_end\",\"contentIndex\":0,\"content\":\"whole reply\"}}",
    );
    assert_eq!(events, vec![ChatEvent::TextDelta("whole reply".into())]);
    // A following delta-bearing block does not re-emit its end content.
    let events = mapper.feed_line(
        "{\"type\":\"message_update\",\"assistantMessageEvent\":{\"type\":\"text_delta\",\"contentIndex\":1,\"delta\":\"next\"}}",
    );
    assert_eq!(events, vec![ChatEvent::TextDelta("next".into())]);
    let events = mapper.feed_line(
        "{\"type\":\"message_update\",\"assistantMessageEvent\":{\"type\":\"text_end\",\"contentIndex\":1,\"content\":\"next\"}}",
    );
    assert!(events.is_empty());
}
