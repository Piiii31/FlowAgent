use flow_app::registry::{parse, query_ok};
use serde_json::{json, Value};

fn listing(servers: Value) -> Value {
    json!({ "servers": servers, "metadata": { "count": 1 } })
}
fn entry(server: Value) -> Value {
    json!({ "server": server, "_meta": { "io.modelcontextprotocol.registry/official": { "status": "active" } } })
}

fn relay() -> Value {
    entry(json!({
        "name": "ai.smithery/faithk7-gmail-mcp",
        "description": "Manage Gmail messages.",
        "repository": { "url": "https://github.com/faithk7/gmail-mcp", "source": "github" },
        "version": "1.7.4",
        "remotes": [{
            "type": "streamable-http",
            "url": "https://server.smithery.ai/@faithk7/gmail-mcp/mcp",
            "headers": [{
                "description": "Bearer token for Smithery authentication",
                "isRequired": true, "isSecret": true,
                "value": "Bearer {smithery_api_key}", "name": "Authorization"
            }]
        }]
    }))
}

#[test]
fn a_hosted_server_becomes_settings_with_its_token_as_a_key_to_fill_in() {
    let found = parse(&listing(json!([relay()])), "gmail");
    assert_eq!(found.len(), 1);
    let one = &found[0];
    assert_eq!(one.id, "ai.smithery/faithk7-gmail-mcp");
    assert_eq!(one.title, "faithk7-gmail-mcp");
    assert!(one.hosted);
    assert_eq!(
        one.config,
        json!({
            "type": "http",
            "url": "https://server.smithery.ai/@faithk7/gmail-mcp/mcp",
            "headers": { "Authorization": "Bearer ${SMITHERY_API_KEY}" }
        })
    );
    assert_eq!(one.keys, ["SMITHERY_API_KEY"]);
    assert_eq!(
        one.key_help.as_deref(),
        Some("Bearer token for Smithery authentication")
    );
}

#[test]
fn who_publishes_it_is_shown_as_a_web_address_and_a_relay_is_not_the_companys_own() {
    let found = parse(&listing(json!([relay()])), "gmail");
    assert_eq!(found[0].publisher, "smithery.ai");
    assert!(!found[0].own, "a relay is not made by Gmail's company");

    let stripe = entry(json!({
        "name": "com.stripe/mcp", "description": "Stripe", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://mcp.stripe.com" }]
    }));
    let found = parse(&listing(json!([stripe])), "stripe payments");
    assert_eq!(found[0].publisher, "stripe.com");
    assert!(found[0].own);
    assert!(found[0].keys.is_empty());
    assert_eq!(
        found[0].config,
        json!({ "type": "http", "url": "https://mcp.stripe.com" })
    );

    let person = entry(json!({
        "name": "io.github.someone/tool", "description": "x", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://example.com/mcp" }]
    }));
    assert_eq!(
        parse(&listing(json!([person])), "tool")[0].publisher,
        "github.com/someone"
    );
}

#[test]
fn a_program_from_npm_or_pypi_is_started_with_npx_or_uvx_and_its_keys_are_read_from_the_environment(
) {
    let npm = entry(json!({
        "name": "io.github.acme/notes", "description": "Notes", "version": "2.0.0",
        "packages": [{
            "registryType": "npm", "identifier": "@acme/notes-mcp", "version": "2.0.0",
            "transport": { "type": "stdio" },
            "environmentVariables": [
                { "name": "NOTES_TOKEN", "description": "Your Notes token", "isRequired": true, "isSecret": true },
                { "name": "NOTES_REGION", "isRequired": false, "default": "eu" }
            ]
        }]
    }));
    let py = entry(json!({
        "name": "io.github.acme/pynotes", "description": "Notes", "version": "1.2",
        "packages": [{ "registryType": "pypi", "identifier": "pynotes", "version": "1.2", "transport": { "type": "stdio" } }]
    }));
    // The one that needs no key comes first.
    let found = parse(&listing(json!([npm, py])), "notes");
    let (py, npm) = (&found[0], &found[1]);
    assert_eq!(
        npm.config,
        json!({
            "command": "npx", "args": ["-y", "@acme/notes-mcp@2.0.0"],
            "env": { "NOTES_TOKEN": "${NOTES_TOKEN}" }
        })
    );
    assert!(!npm.hosted);
    assert_eq!(npm.keys, ["NOTES_TOKEN"]);
    assert_eq!(
        py.config,
        json!({ "command": "uvx", "args": ["pynotes==1.2"] })
    );
}

#[test]
fn what_cannot_be_set_up_without_guessing_is_left_out() {
    // Docker images, a web address with a hole in it, and an argument nobody gave a value.
    let docker = entry(
        json!({ "name": "io.github.a/d", "description": "d", "version": "1",
        "packages": [{ "registryType": "oci", "identifier": "a/d:1", "transport": { "type": "stdio" } }] }),
    );
    let hole = entry(
        json!({ "name": "io.github.a/h", "description": "h", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://{tenant}.example.com/mcp" }] }),
    );
    let arg = entry(
        json!({ "name": "io.github.a/g", "description": "g", "version": "1",
        "packages": [{ "registryType": "npm", "identifier": "g", "version": "1",
            "packageArguments": [{ "type": "positional", "isRequired": true, "valueHint": "path" }] }] }),
    );
    let withdrawn = json!({ "server": { "name": "io.github.a/w", "description": "w", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://w.example.com/mcp" }] },
        "_meta": { "io.modelcontextprotocol.registry/official": { "status": "deleted" } } });
    assert!(parse(&listing(json!([docker, hole, arg, withdrawn])), "x").is_empty());
}

#[test]
fn ones_that_need_no_key_and_ones_made_by_the_company_come_first() {
    let own = entry(
        json!({ "name": "com.stripe/mcp", "description": "s", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://mcp.stripe.com",
            "headers": [{ "name": "Authorization", "isSecret": true, "isRequired": true, "value": "" }] }] }),
    );
    let keyless = entry(
        json!({ "name": "io.github.a/open", "description": "o", "version": "1",
        "remotes": [{ "type": "streamable-http", "url": "https://open.example.com/mcp" }] }),
    );
    let found = parse(&listing(json!([relay(), keyless, own])), "stripe");
    let order: Vec<&str> = found.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(
        order,
        [
            "com.stripe/mcp",
            "io.github.a/open",
            "ai.smithery/faithk7-gmail-mcp"
        ]
    );
    // A secret header with no value is named after the header.
    assert_eq!(
        found[0].config["headers"]["Authorization"],
        "${AUTHORIZATION}"
    );
}

#[test]
fn what_is_typed_is_cleaned_before_it_leaves_the_computer() {
    assert_eq!(query_ok("  gmail  "), Some("gmail".to_string()));
    assert_eq!(query_ok(""), None);
    assert_eq!(query_ok("   "), None);
    assert_eq!(query_ok(&"a".repeat(200)).unwrap().len(), 60);
}

#[test]
fn something_that_is_not_a_listing_gives_nothing() {
    assert!(parse(&json!({ "oops": true }), "x").is_empty());
    assert!(parse(&Value::Null, "x").is_empty());
}
