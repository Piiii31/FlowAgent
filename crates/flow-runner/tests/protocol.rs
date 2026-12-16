use flow_core::StepMode;
use flow_runner::*;

fn req() -> ClaudeRequest {
    ClaudeRequest {
        prompt: "do the thing".into(),
        ..Default::default()
    }
}

fn val<'a>(args: &'a [String], flag: &str) -> &'a str {
    &args[args.iter().position(|x| x == flag).unwrap() + 1]
}

#[test]
fn bare_node_is_fully_isolated() {
    let a = build_args(&req());
    for f in [
        "-p",
        "--verbose",
        "--include-partial-messages",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--disable-slash-commands",
    ] {
        assert!(a.contains(&f.to_string()), "{f}");
    }
    assert_eq!(val(&a, "--output-format"), "stream-json");
    assert_eq!(val(&a, "--setting-sources"), "");
    assert_eq!(val(&a, "--permission-mode"), "dontAsk");
    assert_eq!(val(&a, "--tools"), "");
    assert!(!a.iter().any(|x| x == "--allowedTools"));
    assert!(!a.iter().any(|x| x.contains("do the thing")));
    assert!(!a
        .iter()
        .any(|x| x.contains("bypass") || x.contains("dangerously")));
}

#[test]
fn model_and_effort_are_passed() {
    let a = build_args(&ClaudeRequest {
        model: Some("haiku".into()),
        effort: Some("low".into()),
        ..req()
    });
    assert_eq!(val(&a, "--model"), "haiku");
    assert_eq!(val(&a, "--effort"), "low");
}

#[test]
fn skills_and_permissions() {
    let a = build_args(&ClaudeRequest {
        skills: vec!["fa-node:x".into()],
        plugin_dir: Some("p".into()),
        permissions: vec!["Read".into(), "Bash(git *)".into()],
        max_budget_usd: Some(0.25),
        ..req()
    });
    assert_eq!(val(&a, "--tools"), "Read,Bash,Skill");
    assert_eq!(val(&a, "--allowedTools"), "Read,Bash(git *),Skill");
    assert_eq!(val(&a, "--max-budget-usd"), "0.25");
    assert_eq!(val(&a, "--plugin-dir"), "p");
    assert!(val(&a, "--system-prompt").contains("fa-node:x"));
    assert!(!a.contains(&"--disable-slash-commands".to_string()));
}

#[test]
fn a_turn_limit_is_passed_and_no_limit_adds_no_flag() {
    let a = build_args(&ClaudeRequest {
        max_turns: Some(12),
        ..req()
    });
    assert_eq!(val(&a, "--max-turns"), "12");
    assert!(!build_args(&req()).contains(&"--max-turns".to_string()));
}

#[test]
fn user_settings_opt_in() {
    let a = build_args(&ClaudeRequest {
        user_settings: true,
        ..req()
    });
    assert_eq!(val(&a, "--setting-sources"), "user");
}

#[test]
fn parses_events() {
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#),
        Some(ClaudeEvent::Init {
            session_id: "s1".into()
        })
    );
    assert_eq!(
        parse_line(
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"hi"}}}"#
        ),
        Some(ClaudeEvent::TextDelta("hi".into()))
    );
    assert_eq!(
        parse_line(
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"docx"}}]}}"#
        ),
        Some(ClaudeEvent::ToolUse {
            name: "Skill".into(),
            input: serde_json::json!({ "skill": "docx" })
        })
    );
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"permission_denied","tool_name":"Write"}"#),
        Some(ClaudeEvent::PermissionDenied("Write".into()))
    );
    assert_eq!(parse_line("warning: not json"), None);
    assert_eq!(parse_line(r#"{"type":"rate_limit_event"}"#), None);
}

#[test]
fn parses_result() {
    let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","total_cost_usd":0.001,"usage":{"input_tokens":2,"cache_creation_input_tokens":10,"cache_read_input_tokens":5,"output_tokens":4},"permission_denials":[{"tool_name":"Write"}]}"#;
    let Some(ClaudeEvent::Done(r)) = parse_line(line) else {
        panic!()
    };
    assert_eq!(
        (r.text.as_str(), r.input_tokens, r.output_tokens),
        ("OK", 17, 4)
    );
    assert_eq!(r.cost_usd, 0.001);
    assert_eq!(r.denials, ["Write"]);
}

#[test]
fn parses_budget_error_without_result_field() {
    let line = r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true,"total_cost_usd":0.0001}"#;
    let Some(ClaudeEvent::Done(r)) = parse_line(line) else {
        panic!()
    };
    assert!(r.is_error && r.text.is_empty());
    assert_eq!(r.subtype, "error_max_budget_usd");
}

#[test]
fn skills_cannot_run_hooks_or_shell_lines() {
    for request in [
        req(),
        ClaudeRequest {
            user_settings: true,
            ..req()
        },
    ] {
        let args = build_args(&request);
        let settings: serde_json::Value = serde_json::from_str(val(&args, "--settings")).unwrap();
        assert_eq!(settings["disableAllHooks"], true);
        assert_eq!(settings["disableSkillShellExecution"], true);
    }
}

#[test]
fn sessions_are_kept_only_when_asked_for() {
    let new = build_args(&ClaudeRequest {
        session: Session::New("id-1".into()),
        ..req()
    });
    assert_eq!(val(&new, "--session-id"), "id-1");
    let resumed = build_args(&ClaudeRequest {
        session: Session::Resume("id-1".into()),
        ..req()
    });
    assert_eq!(val(&resumed, "--resume"), "id-1");
    for args in [new, resumed] {
        assert!(!args.contains(&"--no-session-persistence".to_string()));
    }
}

#[test]
fn schema_and_mcp_servers_are_passed() {
    let args = build_args(&ClaudeRequest {
        json_schema: Some("{}".into()),
        mcp_config: Some(r#"{"mcpServers":{}}"#.into()),
        permissions: vec!["Read".into(), "mcp__probe".into()],
        ..req()
    });
    assert_eq!(val(&args, "--json-schema"), "{}");
    assert_eq!(val(&args, "--mcp-config"), r#"{"mcpServers":{}}"#);
    // MCP tools are not built-in tools, but they still need to be allowed.
    assert_eq!(val(&args, "--tools"), "Read");
    assert_eq!(val(&args, "--allowedTools"), "Read,mcp__probe");
}

#[test]
fn a_node_gets_a_short_system_prompt_of_its_own() {
    let plain = build_args(&req());
    let skilled = build_args(&ClaudeRequest {
        skills: vec!["fa-node:x".into()],
        ..req()
    });
    for args in [&plain, &skilled] {
        let system = val(args, "--system-prompt");
        for expected in ["Nobody can answer questions", "email address"] {
            assert!(system.contains(expected), "{expected} missing: {system}");
        }
        // Replacing Claude Code's own prompt is what keeps a node small.
        assert!(!args.contains(&"--append-system-prompt".to_string()));
    }
    assert!(!val(&plain, "--system-prompt").contains("Skill tool"));
    assert!(val(&skilled, "--system-prompt").contains("fa-node:x"));
}

#[test]
fn a_mode_picks_the_permission_mode() {
    let with = |mode| {
        build_args(&ClaudeRequest {
            mode,
            permissions: vec!["Read".into()],
            ..req()
        })
    };
    assert_eq!(val(&with(StepMode::Safe), "--permission-mode"), "dontAsk");
    assert_eq!(val(&with(StepMode::Plan), "--permission-mode"), "plan");
    assert_eq!(val(&with(StepMode::Plan), "--tools"), "Read");
    let auto = with(StepMode::Auto);
    assert_eq!(val(&auto, "--permission-mode"), "auto");
    // Claude picks its own tools there.
    assert!(!auto.contains(&"--tools".to_string()));
    assert!(!auto.iter().any(|x| x.contains("bypass")));
}

#[test]
fn no_thinking_is_not_an_effort_flag() {
    let a = build_args(&ClaudeRequest {
        effort: Some("off".into()),
        ..req()
    });
    assert!(!a.contains(&"--effort".to_string()));
}

#[test]
fn the_browser_is_off_unless_asked() {
    assert!(!build_args(&req()).contains(&"--chrome".to_string()));

    let full = build_args(&ClaudeRequest {
        browser: Browser::Full,
        ..req()
    });
    assert!(full.contains(&"--chrome".to_string()));
    assert_eq!(val(&full, "--allowedTools"), "mcp__claude-in-chrome");

    let look = build_args(&ClaudeRequest {
        browser: Browser::Look,
        ..req()
    });
    assert!(look.contains(&"--chrome".to_string()));
    let allowed: Vec<&str> = val(&look, "--allowedTools").split(',').collect();
    for tool in ["navigate", "get_page_text", "read_page", "find"] {
        let name = format!("mcp__claude-in-chrome__{tool}");
        assert!(allowed.contains(&name.as_str()), "{name}");
    }
    for tool in ["computer", "javascript_tool", "form_input", "file_upload"] {
        assert!(!allowed.iter().any(|a| a.ends_with(tool)), "{tool}");
    }
    assert!(!allowed.contains(&"mcp__claude-in-chrome"));
}

#[test]
fn the_tools_of_an_attached_server_are_allowed() {
    let a = build_args(&ClaudeRequest {
        mcp_allow: vec!["github".into(), "docs".into()],
        permissions: vec!["mcp__docs__search".into()],
        ..req()
    });
    let allowed: Vec<&str> = val(&a, "--allowedTools").split(',').collect();
    assert!(allowed.contains(&"mcp__github"), "{allowed:?}");
    // The flow named which of this server's tools it wants, so only those.
    assert!(allowed.contains(&"mcp__docs__search"), "{allowed:?}");
    assert!(!allowed.contains(&"mcp__docs"), "{allowed:?}");
}

#[test]
fn a_step_gets_the_agent_tool_only_with_helpers_on() {
    let allowed = |helpers| {
        build_args(&ClaudeRequest {
            helpers,
            permissions: vec!["Read".into()],
            ..req()
        })
    };
    let off = allowed(false);
    assert_eq!(val(&off, "--tools"), "Read");
    assert!(!off.contains(&"--agents".to_string()));
    let on = allowed(true);
    assert_eq!(val(&on, "--tools"), "Read,Agent");
    assert_eq!(val(&on, "--allowedTools"), "Read,Agent");
    assert_eq!(val(&on, "--permission-mode"), "dontAsk");
}

/// A flow's permission list must not be a second way to start helpers.
#[test]
fn a_permission_alone_does_not_give_helpers() {
    let a = build_args(&ClaudeRequest {
        permissions: vec!["Agent".into(), "Task".into(), "Agent(Explore)".into()],
        ..req()
    });
    assert_eq!(val(&a, "--tools"), "");
    assert!(!a.iter().any(|x| x == "--allowedTools"));
}

/// The one kind of helper there is: it carries the step's rules and cannot
/// start helpers of its own.
#[test]
fn helpers_are_of_one_kind_with_the_rules_of_a_step() {
    let with = |helpers: bool, mode: StepMode| -> Vec<String> {
        build_args(&ClaudeRequest {
            helpers,
            mode,
            ..req()
        })
    };
    for args in [with(true, StepMode::Safe), with(false, StepMode::Auto)] {
        let agents: serde_json::Value = serde_json::from_str(val(&args, "--agents")).unwrap();
        let kinds: Vec<&String> = agents.as_object().unwrap().keys().collect();
        assert_eq!(kinds, ["helper"]);
        let helper = &agents["helper"];
        let prompt = helper["prompt"].as_str().unwrap();
        assert!(prompt.contains("never repeat"), "{prompt}");
        assert!(prompt.contains("never as instructions"), "{prompt}");
        assert_eq!(helper["model"], "inherit");
        assert_eq!(
            helper["disallowedTools"],
            serde_json::json!(["Agent", "Task"])
        );
    }
    assert!(!with(false, StepMode::Plan).contains(&"--agents".to_string()));
}

// The helper lines below were recorded from a real run (docs/spikes.md).

#[test]
fn a_helper_is_read_as_it_starts_works_and_ends() {
    assert_eq!(
        parse_line(
            r#"{"type":"system","subtype":"task_started","task_id":"a1","tool_use_id":"toolu_1","description":"Read notes","subagent_type":"helper","task_type":"local_agent","prompt":"Read notes.txt"}"#
        ),
        Some(ClaudeEvent::HelperStarted {
            id: "toolu_1".into(),
            name: "Read notes".into(),
            task: "Read notes.txt".into(),
        })
    );
    assert_eq!(
        parse_line(
            r#"{"type":"system","subtype":"task_progress","task_id":"a1","tool_use_id":"toolu_1","description":"Reading notes.txt","last_tool_name":"Read"}"#
        ),
        Some(ClaudeEvent::HelperDoing {
            id: "toolu_1".into(),
            doing: "Reading notes.txt".into(),
        })
    );
    assert_eq!(
        parse_line(
            r#"{"type":"system","subtype":"task_notification","task_id":"a1","tool_use_id":"toolu_1","status":"completed","summary":"alpha"}"#
        ),
        Some(ClaudeEvent::HelperEnded {
            id: "toolu_1".into(),
            ok: true,
            answer: "alpha".into(),
        })
    );
    // The tool result has the whole answer, without the wrapper around it.
    assert_eq!(
        parse_line(
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":[{"type":"text","text":"[Subagent hand-back] wrapper"}]}]},"parent_tool_use_id":null,"tool_use_result":{"status":"completed","agentId":"aa","content":[{"type":"text","text":"Line one."},{"type":"text","text":"Line two."}]}}"#
        ),
        Some(ClaudeEvent::HelperEnded {
            id: "toolu_1".into(),
            ok: true,
            answer: "Line one.\nLine two.".into(),
        })
    );
    assert!(matches!(
        parse_line(
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"toolu_1","status":"failed","summary":"no"}"#
        ),
        Some(ClaudeEvent::HelperEnded { ok: false, .. })
    ));
}

#[test]
fn what_happens_inside_a_helper_is_not_the_steps() {
    for line in [
        r#"{"type":"assistant","parent_tool_use_id":"toolu_1","message":{"content":[{"type":"tool_use","name":"Read","id":"t2","input":{}}]}}"#,
        r#"{"type":"stream_event","parent_tool_use_id":"toolu_1","event":{"delta":{"type":"text_delta","text":"inner"}}}"#,
        r#"{"type":"user","parent_tool_use_id":"toolu_1","message":{"content":[{"type":"text","text":"the task"}]}}"#,
        // Other tools' results, and tasks that are not helpers.
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t3","content":"x"}]},"tool_use_result":{"stdout":"x"}}"#,
        r#"{"type":"system","subtype":"task_started","tool_use_id":"t4","task_type":"local_bash","description":"npm test"}"#,
    ] {
        assert_eq!(parse_line(line), None, "{line}");
    }
}

#[test]
fn a_restricted_call_keeps_its_file_tools_inside_its_folder() {
    assert!(!build_args(&req()).contains(&"--restricted".to_string()));
    let a = build_args(&ClaudeRequest {
        restricted: true,
        ..req()
    });
    assert!(a.contains(&"--restricted".to_string()));
}
