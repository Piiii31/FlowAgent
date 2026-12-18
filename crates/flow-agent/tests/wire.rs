use flow_agent::wire::{read_stream, Call, Usage, WireError};
use std::io::Cursor;

fn stream(lines: &[&str]) -> Cursor<Vec<u8>> {
    Cursor::new(lines.join("\n\n").into_bytes())
}

#[test]
fn words_arrive_in_pieces_and_usage_comes_last() {
    let mut said = String::new();
    let turn = read_stream(
        stream(&[
            r#"data: {"choices":[{"delta":{"role":"assistant","content":"Hel"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"lo"}}]}"#,
            r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#,
            r#"data: {"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":3}}"#,
            "data: [DONE]",
        ]),
        |piece| {
            said.push_str(piece);
            true
        },
    )
    .unwrap();
    assert_eq!(turn.text, "Hello");
    assert_eq!(said, "Hello");
    assert_eq!(turn.finish.as_deref(), Some("stop"));
    assert_eq!(
        turn.usage,
        Some(Usage {
            prompt: 12,
            completion: 3
        })
    );
    assert!(turn.calls.is_empty());
}

#[test]
fn a_call_split_over_chunks_is_put_together() {
    let turn = read_stream(
        stream(&[
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":"Read","arguments":""}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"file_pa"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"a.txt\"}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
            "data: [DONE]",
        ]),
        |_| true,
    )
    .unwrap();
    assert_eq!(
        turn.calls,
        vec![Call {
            id: "call_1".into(),
            name: "Read".into(),
            arguments: r#"{"file_path":"a.txt"}"#.into()
        }]
    );
}

#[test]
fn two_calls_stay_two_even_when_a_server_numbers_both_zero() {
    let turn = read_stream(
        stream(&[
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"Glob","arguments":"{}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"b","function":{"name":"Grep","arguments":"{}"}}]}}]}"#,
            "data: [DONE]",
        ]),
        |_| true,
    )
    .unwrap();
    let names: Vec<_> = turn.calls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Glob", "Grep"]);
}

#[test]
fn calls_without_numbers_follow_the_ids() {
    let turn = read_stream(
        stream(&[
            r#"data: {"choices":[{"delta":{"tool_calls":[{"id":"a","function":{"name":"Read","arguments":"{\"x\":"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"function":{"arguments":"1}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"id":"b","function":{"name":"Read","arguments":"{}"}}]}}]}"#,
        ]),
        |_| true,
    )
    .unwrap();
    assert_eq!(turn.calls.len(), 2);
    assert_eq!(turn.calls[0].arguments, r#"{"x":1}"#);
}

#[test]
fn arguments_given_as_an_object_are_kept_as_text() {
    let turn = read_stream(
        stream(&[r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"Read","arguments":{"file_path":"a"}}}]}}]}"#]),
        |_| true,
    )
    .unwrap();
    assert_eq!(turn.calls[0].arguments, r#"{"file_path":"a"}"#);
}

#[test]
fn an_error_in_the_stream_is_reported() {
    let err = read_stream(
        stream(&[r#"data: {"error":{"message":"model not found"}}"#]),
        |_| true,
    )
    .unwrap_err();
    assert!(matches!(err, WireError::Api(text) if text == "model not found"));
}

#[test]
fn the_caller_can_stop_a_stream() {
    let err = read_stream(
        stream(&[r#"data: {"choices":[{"delta":{"content":"a"}}]}"#]),
        |_| false,
    )
    .unwrap_err();
    assert!(matches!(err, WireError::Stopped));
}

#[test]
fn lines_that_are_not_data_and_broken_chunks_are_skipped() {
    let turn = read_stream(
        stream(&[
            ": keep-alive",
            "event: ping",
            "data: {not json",
            r#"data:{"choices":[{"delta":{"content":"ok"}}]}"#,
        ]),
        |_| true,
    )
    .unwrap();
    assert_eq!(turn.text, "ok");
}

#[test]
fn an_error_keeps_what_the_provider_behind_the_server_said() {
    let err = read_stream(
        stream(&[
            r#"data: {"error":{"message":"Provider returned error","code":429,"metadata":{"raw":"free-models-per-day limit reached"}}}"#,
        ]),
        |_| true,
    )
    .unwrap_err();
    let WireError::Api(text) = err else {
        panic!("not an api error");
    };
    assert!(text.contains("Provider returned error"), "{text}");
    assert!(text.contains("free-models-per-day"), "{text}");
}

#[test]
fn an_error_sent_as_plain_json_instead_of_a_stream_is_reported() {
    let err = read_stream(
        stream(&[r#"{"error":{"message":"No auth credentials found","code":401}}"#]),
        |_| true,
    )
    .unwrap_err();
    assert!(matches!(err, WireError::Api(text) if text == "No auth credentials found"));
}

#[test]
fn an_answer_with_nothing_readable_in_it_is_an_error_not_an_empty_success() {
    let err = read_stream(stream(&[": OPENROUTER PROCESSING", "data: [DONE]"]), |_| {
        true
    })
    .unwrap_err();
    assert!(matches!(err, WireError::Read(_)), "{err:?}");
}
