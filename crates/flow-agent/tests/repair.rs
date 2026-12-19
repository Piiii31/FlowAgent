use flow_agent::repair::{repair_json, written_calls};
use flow_agent::{Price, Prices};
use flow_runner::Provider;
use serde_json::json;

#[test]
fn json_that_is_nearly_right_is_read() {
    assert_eq!(repair_json(r#"{"a": 1}"#), Some(json!({"a": 1})));
    assert_eq!(repair_json(""), Some(json!({})));
    assert_eq!(repair_json("  "), Some(json!({})));
    // A bracket and a string left open.
    assert_eq!(
        repair_json(r#"{"file_path": "a.txt""#),
        Some(json!({"file_path": "a.txt"}))
    );
    assert_eq!(
        repair_json(r#"{"file_path": "a.tx"#),
        Some(json!({"file_path": "a.tx"}))
    );
    // A comma too many.
    assert_eq!(
        repair_json(r#"{"a": [1, 2,], "b": 2,}"#),
        Some(json!({"a": [1, 2], "b": 2}))
    );
    // Words around it, and a fence.
    assert_eq!(repair_json("Here: {\"a\": 1} done"), Some(json!({"a": 1})));
    assert_eq!(
        repair_json("```json\n{\"a\": 1}\n```"),
        Some(json!({"a": 1}))
    );
    // A comma inside a string is left alone.
    assert_eq!(repair_json(r#"{"a": "x,}"#), Some(json!({"a": "x,}"})));
}

#[test]
fn text_that_is_not_json_is_not_made_up() {
    assert_eq!(repair_json("no json at all"), None);
}

#[test]
fn a_call_in_the_words_is_found_and_taken_out() {
    let known = ["Read", "Bash"];
    let (calls, rest) = written_calls(
        "I will read it.\n<tool_call>{\"name\": \"Read\", \"arguments\": {\"file_path\": \"a\"}}</tool_call>",
        &known,
    );
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (calls[0].name.as_str(), &calls[0].arguments),
        ("Read", &json!({"file_path": "a"}))
    );
    assert_eq!(rest, "I will read it.");
}

#[test]
fn several_calls_arguments_as_text_and_a_missing_end_tag_are_read() {
    let known = ["Read", "Bash"];
    let (calls, _) = written_calls(
        "<tool_call>{\"name\":\"Read\",\"arguments\":\"{\\\"file_path\\\":\\\"a\\\"}\"}</tool_call><tool_call>{\"name\":\"Bash\",\"arguments\":{\"command\":\"ls\"}}",
        &known,
    );
    let names: Vec<_> = calls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Read", "Bash"]);
    assert_eq!(calls[0].arguments, json!({"file_path": "a"}));
}

#[test]
fn mistral_style_calls_are_read() {
    let (calls, rest) = written_calls(
        r#"Sure. [TOOL_CALLS] [{"name": "Read", "arguments": {"file_path": "a"}}]"#,
        &["Read"],
    );
    assert_eq!(calls.len(), 1);
    assert_eq!(rest, "Sure.");
}

#[test]
fn a_tool_that_is_not_offered_is_not_called() {
    let (calls, _) = written_calls(
        r#"<tool_call>{"name": "rm_everything", "arguments": {}}</tool_call>"#,
        &["Read"],
    );
    assert!(calls.is_empty());
}

#[test]
fn a_call_that_is_the_whole_answer_is_read_without_any_tags() {
    // Llama models answer like this when their server did not read the call.
    let call = r#"{"name": "Write", "parameters": {"file_path": "a.txt", "content": "x"}}"#;
    for text in [
        call.to_string(),
        format!("<|python_tag|>{call}"),
        format!("```json\n{call}\n```"),
    ] {
        let (calls, rest) = written_calls(&text, &["Write"]);
        assert_eq!(calls.len(), 1, "{text}");
        assert_eq!(calls[0].name, "Write");
        assert_eq!(
            calls[0].arguments,
            json!({"file_path": "a.txt", "content": "x"})
        );
        assert_eq!(rest, "", "{text}");
    }
}

#[test]
fn json_that_is_only_part_of_an_answer_is_not_a_call() {
    for text in [
        r#"A call looks like {"name": "Write", "arguments": {}}."#,
        r#"{"name": "Ada", "arguments": {}}"#,
        r#"{"name": "Write", "age": 3}"#,
        r#"{"name": "Write", "arguments": {"file_path": "a.tx"#,
    ] {
        let (calls, rest) = written_calls(text, &["Write"]);
        assert!(calls.is_empty(), "{text}");
        assert_eq!(rest, text);
    }
}

#[test]
fn a_call_written_with_function_tags_is_read() {
    // Qwen3 Coder writes its calls like this, with or without the outer tags.
    let inside = "<function=Write>\n<parameter=file_path>\nnotes/a.txt\n</parameter>\n<parameter=content>\n{\"first\": 1}\n  second\n</parameter>\n</function>";
    for text in [
        format!("I will write it.\n<tool_call>\n{inside}\n</tool_call>"),
        format!("I will write it.\n{inside}"),
    ] {
        let (calls, rest) = written_calls(&text, &["Write"]);
        assert_eq!(calls.len(), 1, "{text}");
        assert_eq!(calls[0].name, "Write");
        assert_eq!(
            calls[0].arguments,
            json!({"file_path": "notes/a.txt", "content": "{\"first\": 1}\n  second"})
        );
        assert_eq!(rest, "I will write it.", "{text}");
    }
    // A tool that is not offered stays words.
    let (calls, rest) = written_calls("<function=Explode>\n</function>", &["Write"]);
    assert!(calls.is_empty());
    assert_eq!(rest, "<function=Explode>\n</function>");
}

#[test]
fn models_on_this_computer_are_free() {
    let prices = Prices::default();
    for provider in [Provider::Ollama, Provider::LmStudio, Provider::Local] {
        assert_eq!(prices.cost(provider, "anything", 5_000_000, 5_000_000), 0.0);
    }
}

#[test]
fn the_most_exact_name_in_the_table_sets_the_price() {
    let prices = Prices::default();
    assert_eq!(prices.of(Provider::OpenAi, "gpt-5").input, 1.25);
    assert_eq!(prices.of(Provider::OpenAi, "gpt-5-mini").input, 0.25);
    assert_eq!(
        prices.of(Provider::Anthropic, "claude-opus-5-5").output,
        20.0
    );
    assert_eq!(
        prices.of(Provider::OpenRouter, "openai/gpt-5-mini").input,
        0.25
    );
}

#[test]
fn a_paid_model_that_is_not_listed_is_counted_dear_so_a_limit_still_holds() {
    let prices = Prices::default();
    let unknown = prices.of(Provider::Groq, "some-new-model");
    assert!(unknown.input >= 5.0 && unknown.output >= 15.0);
}

#[test]
fn a_price_the_person_set_wins() {
    let mut prices = Prices::default();
    prices.own.insert(
        "openai:gpt-5".into(),
        Price {
            input: 1.0,
            output: 2.0,
        },
    );
    assert!((prices.cost(Provider::OpenAi, "gpt-5", 1_000_000, 1_000_000) - 3.0).abs() < 1e-9);
}
