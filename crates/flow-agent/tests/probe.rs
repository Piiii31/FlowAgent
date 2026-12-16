mod common;

use common::{calls, says, serve, Reply};
use flow_agent::probe::{list_models, test_model, ToolSkill};
use flow_runner::Provider;
use serde_json::json;

fn body(value: serde_json::Value) -> Reply {
    Reply::Status(200, value.to_string(), None)
}

#[test]
fn models_are_read_from_the_common_list_and_sorted() {
    let server = serve(vec![body(json!({
        "data": [{"id": "gpt-b"}, {"id": "gpt-a"}, {"id": "gpt-a"}]
    }))]);
    let names = list_models(Provider::OpenAi, &server.address, Some("sk-test")).unwrap();
    assert_eq!(names, ["gpt-a", "gpt-b"]);
}

#[test]
fn ollama_is_asked_its_own_way_when_the_common_list_is_empty() {
    let server = serve(vec![
        body(json!({"data": []})),
        body(json!({"models": [{"name": "qwen2.5:7b"}, {"name": "llama3.1:8b"}]})),
    ]);
    let names = list_models(Provider::Ollama, &server.address, None).unwrap();
    assert_eq!(names, ["llama3.1:8b", "qwen2.5:7b"]);
}

#[test]
fn a_refused_key_is_said_in_words() {
    let server = serve(vec![Reply::Status(401, "no".into(), None)]);
    let error = list_models(Provider::OpenAi, &server.address, Some("bad")).unwrap_err();
    assert!(error.contains("refused the key"), "{error}");
}

#[test]
fn a_local_server_that_is_off_is_said_in_words() {
    // A port nothing listens on: bind, note it, let go.
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let error = list_models(
        Provider::Ollama,
        &format!("http://127.0.0.1:{port}/v1"),
        None,
    )
    .unwrap_err();
    assert!(error.contains("Is it running?"), "{error}");
}

#[test]
fn a_model_that_asks_for_the_tool_properly_is_native() {
    let server = serve(vec![calls("add_numbers", json!({"a": 17, "b": 25}))]);
    let tested = test_model(Provider::Ollama, &server.address, None, "llama3.1:8b").unwrap();
    assert_eq!(tested.tools, ToolSkill::Native);
    // The tool was really offered.
    let asked = server.requests();
    assert_eq!(asked[0]["tools"][0]["function"]["name"], "add_numbers");
    assert_eq!(asked[0]["model"], "llama3.1:8b");
}

#[test]
fn a_model_that_writes_the_call_out_is_written() {
    let server = serve(vec![says(
        r#"<tool_call>{"name":"add_numbers","arguments":{"a":17,"b":25}}</tool_call>"#,
    )]);
    let tested = test_model(Provider::Local, &server.address, None, "tiny").unwrap();
    assert_eq!(tested.tools, ToolSkill::Written);
}

#[test]
fn a_model_that_only_talks_has_no_tools() {
    let server = serve(vec![says("It is 42.")]);
    let tested = test_model(Provider::Local, &server.address, None, "tiny").unwrap();
    assert_eq!(tested.tools, ToolSkill::None);
    assert_eq!(tested.said, "It is 42.");
}

#[test]
fn a_call_without_its_numbers_does_not_count() {
    let server = serve(vec![calls("add_numbers", json!({}))]);
    let tested = test_model(Provider::Local, &server.address, None, "tiny").unwrap();
    assert_eq!(tested.tools, ToolSkill::None);
}

#[test]
fn an_unknown_model_is_said_in_words() {
    let server = serve(vec![Reply::Status(404, "no such model".into(), None)]);
    let error = test_model(Provider::Ollama, &server.address, None, "nope").unwrap_err();
    assert!(error.contains("does not know that model"), "{error}");
}
