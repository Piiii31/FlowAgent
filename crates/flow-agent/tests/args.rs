//! What a model writes for a tool is often close but not right: a number in
//! quotes, a list as text, a name the tool does not have. These are put right
//! when that is unmistakable, and said in words when it is not.

use flow_agent::args::{check, coerce, note_unknown};
use serde_json::{json, Value};

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file_path": { "type": "string" },
            "limit": { "type": "integer" },
            "ratio": { "type": "number" },
            "all": { "type": "boolean" },
            "names": { "type": "array", "items": { "type": "string" } },
            "options": { "type": "object", "properties": { "depth": { "type": "integer" } } },
            "mode": { "type": "string", "enum": ["fast", "slow"] },
        },
        "required": ["file_path"],
    })
}

fn fixed(args: Value) -> Value {
    let mut args = args;
    coerce(&mut args, &schema());
    args
}

#[test]
fn numbers_and_booleans_written_as_text_are_read_as_what_they_are() {
    let args = fixed(json!({
        "file_path": "a.txt", "limit": "42", "ratio": " 3.5 ", "all": "True",
    }));
    assert_eq!(args["limit"], json!(42));
    assert_eq!(args["ratio"], json!(3.5));
    assert_eq!(args["all"], json!(true));
    assert_eq!(fixed(json!({ "all": "false" }))["all"], json!(false));
    // Two point zero is two, but two point five is not a whole number.
    assert_eq!(fixed(json!({ "limit": "2.0" }))["limit"], json!(2));
    assert_eq!(fixed(json!({ "limit": "2.5" }))["limit"], json!("2.5"));
}

#[test]
fn a_big_whole_number_keeps_every_digit() {
    let args = fixed(json!({ "limit": "9007199254740993" }));
    assert_eq!(args["limit"].as_i64(), Some(9_007_199_254_740_993));
}

#[test]
fn what_is_not_clearly_one_kind_is_left_alone() {
    // Text where text is wanted is never read as anything else.
    assert_eq!(
        fixed(json!({ "file_path": "42" }))["file_path"],
        json!("42")
    );
    assert_eq!(fixed(json!({ "mode": "true" }))["mode"], json!("true"));
    // Words are not a number or a yes.
    let args = fixed(json!({ "limit": "many", "all": "yes", "ratio": "NaN" }));
    assert_eq!(args["limit"], json!("many"));
    assert_eq!(args["all"], json!("yes"));
    assert_eq!(args["ratio"], json!("NaN"));
    // Names the tool does not have, and numbers that already are numbers, stay.
    let args = fixed(json!({ "path": "7", "limit": 5 }));
    assert_eq!(args, json!({ "path": "7", "limit": 5 }));
}

#[test]
fn a_list_or_object_written_as_text_is_read_and_a_lone_value_becomes_a_list() {
    let args = fixed(json!({
        "names": "[\"a\", \"b\"]",
        "options": "{\"depth\": \"3\"}",
    }));
    assert_eq!(args["names"], json!(["a", "b"]));
    // Inside it too: the depth was in quotes.
    assert_eq!(args["options"], json!({ "depth": 3 }));
    // A single word where a list is wanted is a list of one.
    assert_eq!(
        fixed(json!({ "names": "a.txt" }))["names"],
        json!(["a.txt"])
    );
    assert_eq!(fixed(json!({ "names": 7 }))["names"], json!([7]));
    // Text that looks like a list but is not one is not thrown away.
    assert_eq!(
        fixed(json!({ "names": "[oops" }))["names"],
        json!(["[oops"])
    );
}

#[test]
fn text_inside_a_list_is_put_right_by_the_kind_the_list_holds() {
    let schema = json!({
        "type": "object",
        "properties": { "lines": { "type": "array", "items": { "type": "integer" } } },
    });
    let mut args = json!({ "lines": ["1", "2", "x"] });
    coerce(&mut args, &schema);
    assert_eq!(args["lines"], json!([1, 2, "x"]));
}

#[test]
fn a_kind_that_may_be_text_is_not_changed() {
    let schema = json!({
        "type": "object",
        "properties": {
            "either": { "type": ["integer", "string"] },
            "maybe": { "type": ["integer", "null"] },
        },
    });
    let mut args = json!({ "either": "5", "maybe": "5" });
    coerce(&mut args, &schema);
    assert_eq!(args["either"], json!("5"));
    assert_eq!(args["maybe"], json!(5));
}

#[test]
fn anything_that_is_not_an_object_is_left_alone() {
    let mut args = Value::Null;
    coerce(&mut args, &schema());
    assert!(args.is_null());
    let mut args = json!(["x"]);
    coerce(&mut args, &schema());
    assert_eq!(args, json!(["x"]));
}

#[test]
fn a_missing_argument_is_refused_with_the_names_that_would_work() {
    let found = check("Read", &json!({ "limit": 5 }), &schema());
    let refusal = found.refusal.expect("file_path is needed");
    assert!(refusal.contains("Read is missing"), "{refusal}");
    assert!(refusal.contains("file_path"), "{refusal}");
    assert!(refusal.contains("NOT invoked"), "{refusal}");
    let (_, valid) = refusal
        .split_once("Valid parameters: ")
        .expect("names the ones that work");
    for name in ["file_path", "limit", "ratio"] {
        assert!(valid.contains(name), "{refusal}");
    }
}

#[test]
fn a_name_the_tool_does_not_have_is_named_and_the_call_goes_on() {
    let found = check("Read", &json!({ "file_path": "a", "path": "b" }), &schema());
    assert!(found.refusal.is_none());
    assert_eq!(found.unknown, ["path"]);
    let said = note_unknown("1\ttext".into(), "Read", &found.unknown, &found.valid);
    assert!(said.starts_with("1\ttext"), "{said}");
    assert!(said.contains("path is not a parameter of Read"), "{said}");
    assert!(
        said.contains("Valid parameters:") && said.contains("file_path"),
        "{said}"
    );
    // Nothing unknown, nothing added.
    assert_eq!(note_unknown("ok".into(), "Read", &[], ""), "ok");
}

#[test]
fn a_wrong_name_in_place_of_the_needed_one_is_told_with_the_refusal() {
    let found = check("Read", &json!({ "path": "a.txt" }), &schema());
    let refusal = found.refusal.unwrap();
    assert!(refusal.contains("path is not a parameter"), "{refusal}");
    // Weak models wrap everything in one field; say not to.
    let wrapped = check(
        "Read",
        &json!({ "arguments": { "file_path": "a" } }),
        &schema(),
    );
    assert!(wrapped.refusal.unwrap().contains("Do not wrap"), "wrapped");
}

#[test]
fn a_choice_is_named_with_the_values_it_may_have() {
    let schema = json!({
        "type": "object",
        "properties": { "mode": { "type": "string", "enum": ["fast", "slow"] } },
        "required": ["mode"],
    });
    let refusal = check("Run", &json!({}), &schema).refusal.unwrap();
    assert!(refusal.contains("mode (one of: fast, slow)"), "{refusal}");
}

#[test]
fn a_schema_that_is_open_is_not_judged() {
    for open in [
        json!({ "type": "object", "properties": { "a": {} }, "required": ["a"], "anyOf": [{}] }),
        json!({ "type": "object", "properties": { "a": {} }, "required": ["a"], "oneOf": [{}] }),
        json!({ "type": "object", "required": ["a"] }),
    ] {
        let found = check("Any", &json!({ "b": 1 }), &open);
        assert!(found.refusal.is_none(), "{open}");
        assert!(found.unknown.is_empty(), "{open}");
    }
}

#[test]
fn a_connector_that_closes_its_schema_has_its_unknown_names_refused() {
    let closed = json!({
        "type": "object",
        "properties": { "text": { "type": "string" } },
        "additionalProperties": false,
    });
    let found = check("mcp__echo__echo", &json!({ "txt": "hi" }), &closed);
    let refusal = found.refusal.expect("it would have ignored the name");
    assert!(
        refusal.contains("txt is not a parameter of mcp__echo__echo"),
        "{refusal}"
    );
    assert!(refusal.contains("NOT invoked"), "{refusal}");
    assert!(check("mcp__echo__echo", &json!({ "text": "hi" }), &closed)
        .refusal
        .is_none());
}
